//! Things of the table shown large over the darkened window, side by side, to be looked at or
//! chosen among: the wheels of a choice among orders (`wheels.rs`), what a seat holds face
//! down, turned up for its own eyes (`tallies.rs`). This module knows neither: whoever has
//! something to show says so in [`Open`] (its words, how many things, the paint the one
//! pointed at is lit in, and how it is left), lays the things themselves on a [`Stage`]
//! (`board.rs`, which knows the pieces: a [`Model`] for each, on a render layer of their own),
//! and hears what the player did ([`Picked`], [`Left`]).
//!
//! The window is darkened, the things stand in a row over it with their words (two rows, the
//! first the longer, where there are more than [`ROW_MOST`]), and the pointer over one lifts it
//! a little and lights the ground under it. A camera of this
//! module's draws the stage into a see-through picture, lit as the table is, and the interface
//! shows that picture over the scrim. One spread is open at a time.
//!
//! A tray (`Spread::tray`: the action tray's choices, `action_tray.rs`) is the same row, smaller,
//! along the window's bottom over the table, which is not darkened: only the things take the
//! pointer, so the table is looked around and clicked beside them as ever. The one pointed at
//! glows in the paint (`aura.rs`, round each thing that says how far: [`Glow`]) and is drawn a
//! little larger.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::appearance::Appearance;
use crate::aura::Aura;
use crate::browser::colors;
use crate::environment::{Chosen, Environments};
use crate::fonts::UiFonts;
use crate::sounds::Cue;
use crate::words_card::{Say, Saying, Words};

pub struct SpreadPlugin;

impl Plugin for SpreadPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Open>()
            .init_resource::<Pointed>()
            .add_message::<Picked>()
            .add_message::<Left>()
            .add_systems(Startup, spawn_overlay)
            .add_systems(crate::loading::Rehearse, rehearse)
            .add_systems(
                Update,
                (rebuild, (film, place, point, lean)).chain().in_set(Draw),
            )
            .add_systems(Update, explain.in_set(Say));
    }
}

/// Where the spread is drawn each frame: whoever opens one does so before this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Draw;

/// Where a spread the turn waits for is opened (the wheels of a choice): before any that is
/// only looked at, which gives way to it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Waited;

/// The render layer a spread's things are drawn on, which only this module's camera sees.
pub const LAYER: usize = 8;

/// The most things shown.
pub const MOST: usize = 12;

/// The most things in one row over the darkened window: more are laid in two, each thing
/// larger (six tablets in a row are too small to read).
pub const ROW_MOST: usize = 4;

/// A thing's share of the picture, against its own width: the room round it.
const SPREAD: f32 = 1.24;

/// How far from straight above the things are looked at, towards the player.
pub const TILT: f32 = 0.38;

/// The side of a thing's share of the picture, in pixels, and the most the picture is wide.
const TILE: u32 = 768;
const PICTURE_MOST: u32 = 4096;

/// How much larger the thing pointed at is drawn, and how fast it gets there (a second).
const LIFTED: f32 = 1.06;
const LIFT_RATE: f32 = 12.0;

/// The most of the window's width the things take together, and of its height each: in one
/// row, and in each of two.
const WIDE: f32 = 0.9;
const HIGH: f32 = 0.52;
const HIGH_IN_TWO: f32 = 0.4;

/// The window darkened behind them.
const SCRIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.86);

/// A tray's: how much larger the thing pointed at is drawn, the most of the width between the
/// sides it keeps from (`TRAY_ASIDE`) the things take together and of the window's height each,
/// and how far over the window's bottom they float.
const TRAY_LIFTED: f32 = 1.14;
const TRAY_WIDE: f32 = 1.0;
const TRAY_HIGH: f32 = 0.17;
const TRAY_ABOVE: f32 = 40.0;
/// How far over the window's bottom the room a spread keeps clear of begins.
const BOTTOM: f32 = 10.0;

/// How far a tray keeps from each side of the window: in the middle, clear of the game's panel
/// on the left, and as far from the right.
const TRAY_ASIDE: f32 = crate::game_panel::WIDTH + 2.0 * crate::game_panel::MARGIN;

/// What is spread over the window now, if anything.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Open(pub Option<Spread>);

impl Open {
    /// Whether something is spread: the overlay shows.
    pub fn shown(&self) -> bool {
        self.0.as_ref().is_some_and(|s| !s.items.is_empty())
    }

    /// Whether the player may take away what is spread without choosing any of it.
    pub fn may_leave(&self) -> bool {
        self.shown()
            && self
                .0
                .as_ref()
                .is_some_and(|s| s.any_click_ends || s.leave.is_some())
    }

    /// Whether what is spread darkens the window (anything but a tray): what lies under it
    /// to be chosen gives way to it.
    pub fn darkens(&self) -> bool {
        self.shown() && self.0.as_ref().is_some_and(|s| !s.tray)
    }
}

/// A spread: whose it is (a name of the module's own, which [`Picked`] and [`Left`] say
/// again), the words over it, the things in their order, the paint the one pointed at is lit
/// in, the words of a button under them that takes them away (none without), and whether any
/// click anywhere takes them away.
#[derive(Debug, Clone, PartialEq)]
pub struct Spread {
    pub who: &'static str,
    pub title: String,
    pub items: Vec<Item>,
    pub paint: Color,
    pub leave: Option<String>,
    pub any_click_ends: bool,
    /// Whether it is a tray: along the window's bottom over the table, not darkened, and
    /// the one pointed at glowing.
    pub tray: bool,
}

/// One thing of a spread: the words under it (none where empty), what the card of words says
/// of it while the pointer is over it (nothing where empty), and whether its words are already
/// on it (a tablet's title), when they are not written under it again but the card says them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub label: String,
    pub hint: String,
    pub on_it: bool,
    /// The paint the ground under it is lit in while it is pointed at: the spread's without.
    pub paint: Option<Color>,
}

/// The player clicked a thing of a spread: whose, which, and where on the picture of the things
/// (`at`: across and down it, 0 to 1 from its top left corner; none where the pointer is not
/// the window's), which [`ray`] turns into where on the stage the click looked.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Picked {
    pub who: &'static str,
    pub item: usize,
    pub at: Option<Vec2>,
}

/// The player took a spread away (its button, or a click where any click does): whose.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Left(pub &'static str);

/// Where a spread's things are laid to be drawn, which `board.rs` spawns under the board:
/// how many, in how many rows ([`rows`]), how far out from its middle the largest reaches
/// across, and how many times wider than deep each one's share is (1 for round things; more
/// for a slab, which then fills more of the window).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    pub count: usize,
    pub rows: usize,
    pub radius: f32,
    pub wide: f32,
}

impl Stage {
    /// How many things the longest row has.
    pub fn columns(&self) -> usize {
        columns(self.count, self.rows)
    }

    /// Where thing `i` stands on the stage, about its middle: side by side in its row, each
    /// with its share of room, the rows one over another as the camera sees them, the first
    /// at the top, a shorter last row in the middle under the others.
    pub fn at(&self, i: usize) -> Vec3 {
        let count = self.count.clamp(1, MOST);
        let rows = self.rows.max(1);
        let columns = columns(count, rows);
        let (row, column) = (i / columns, i % columns);
        let in_row = if row + 1 < rows {
            columns
        } else {
            count - columns * (rows - 1)
        };
        let side = 2.0 * self.radius * SPREAD;
        let x = (column as f32 - (in_row as f32 - 1.0) / 2.0) * side;
        // Up the picture: square to the camera's eye, so the rows are as far apart in the
        // picture as each share is high.
        let up = Vec3::new(0.0, TILT.sin(), -TILT.cos());
        let over = ((rows as f32 - 1.0) / 2.0 - row as f32) * side / self.wide.max(1.0);
        Vec3::X * x + up * over
    }
}

/// How many rows `count` things are laid in: one in a tray, which floats along the window's
/// bottom; else one up to [`ROW_MOST`], and two beyond.
pub fn rows(count: usize, tray: bool) -> usize {
    if tray || count.min(MOST) <= ROW_MOST {
        1
    } else {
        2
    }
}

/// How many things the longest of `rows` rows of `count` has: the first rows, each full.
fn columns(count: usize, rows: usize) -> usize {
    count.clamp(1, MOST).div_ceil(rows.max(1))
}

/// The camera that draws a stage into the picture shown over the window.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lens;

/// The ray a point of the picture of the things is drawn along, in the world: `at` across and
/// down the picture (as [`Picked`] says it), through the camera that draws it.
pub fn ray(lens: &GlobalTransform, projection: &Projection, at: Vec2) -> Option<Ray3d> {
    let Projection::Orthographic(o) = projection else {
        return None;
    };
    let x = o.area.min.x + at.x * o.area.width();
    let y = o.area.max.y - at.y * o.area.height();
    Some(Ray3d::new(
        lens.transform_point(Vec3::new(x, y, 0.0)),
        lens.forward(),
    ))
}

/// A thing on the stage, by its place among those shown: the node its pieces are under.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model(pub usize);

/// How far a thing's glow stands off its pieces in a tray, in their models' metres
/// (`aura::Aura::width`), where it is laid with one.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Glow(pub f32);

/// The side of one thing's share of a picture `columns` of them wide, in pixels: no more than
/// reads well, and less where many would make the picture too wide.
pub fn tile(columns: usize) -> u32 {
    (PICTURE_MOST / columns.clamp(1, MOST) as u32).min(TILE)
}

/// The whole overlay: the darkened window and what stands on it.
#[derive(Component)]
pub struct Overlay;

/// A thing's button, by its place among those shown.
#[derive(Component)]
struct ItemButton(usize);

/// The square a thing is shown in, sized to the window.
#[derive(Component)]
struct Tile;

/// The ground under a thing, lit while it is pointed at.
#[derive(Component)]
struct Ground {
    item: usize,
    paint: Color,
}

/// The picture of the things, over their buttons.
#[derive(Component)]
struct Picture;

/// The button that takes the spread away.
#[derive(Component)]
struct Leave;

/// The thing the pointer is over.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Pointed(Option<usize>);

fn spawn_overlay(mut commands: Commands) {
    commands.spawn((
        Name::new("Spread"),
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
        observe(on_click),
    ));
}

/// Builds the overlay again when what is spread changes.
fn rebuild(
    mut commands: Commands,
    open: Res<Open>,
    fonts: Option<Res<UiFonts>>,
    overlay: Single<(Entity, &mut Node), With<Overlay>>,
    mut pointed: ResMut<Pointed>,
) {
    if !open.is_changed() {
        return;
    }
    let (root, mut node) = overlay.into_inner();
    commands.entity(root).despawn_related::<Children>();
    pointed.set_if_neq(Pointed(None));
    let (Some(fonts), Some(spread)) = (fonts, open.0.as_ref().filter(|s| !s.items.is_empty()))
    else {
        node.display = Display::None;
        return;
    };
    node.display = Display::Flex;
    // A tray floats along the bottom beside the game's panel, over the table it lets be
    // clicked; any other spread is in the middle of the darkened window, which takes the pointer.
    let tray = spread.tray;
    node.justify_content = if tray {
        JustifyContent::FlexEnd
    } else {
        JustifyContent::Center
    };
    commands.entity(root).insert(if tray {
        (BackgroundColor(Color::NONE), Pickable::IGNORE)
    } else {
        (BackgroundColor(SCRIM), Pickable::default())
    });
    let paint = spread.paint;
    commands.entity(root).with_children(|all| {
        if !spread.title.is_empty() {
            all.spawn((
                Text::new(spread.title.clone()),
                fonts.semibold(22.0),
                TextColor(colors::TEXT),
                Pickable::IGNORE,
            ));
        }
        all.spawn((
            Name::new("Spread's row"),
            Node {
                position_type: PositionType::Relative,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            let items: Vec<&Item> = spread.items.iter().take(MOST).collect();
            let rows = rows(items.len(), tray);
            let columns = columns(items.len(), rows);
            // In two rows, a thing's words lie over the foot of its share, so the rows stand
            // as close as the picture has them.
            let words_over = rows > 1;
            row.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|lines| {
                for (r, line) in items.chunks(columns).enumerate() {
                    lines
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Row,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|tiles| {
                            for (j, item) in line.iter().enumerate() {
                                let i = r * columns + j;
                                tiles
                                    .spawn((
                                        Name::new(format!("Spread's thing {i}: {}", item.label)),
                                        ItemButton(i),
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
                                        if tray {
                                            tile.spawn((Tile, Node::default(), Pickable::IGNORE));
                                            return;
                                        }
                                        tile.spawn((
                                            Tile,
                                            Node {
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                ..default()
                                            },
                                            Pickable::IGNORE,
                                            children![(
                                                Ground {
                                                    item: i,
                                                    paint: item.paint.unwrap_or(paint),
                                                },
                                                Node {
                                                    width: percent(100.0 / SPREAD),
                                                    height: percent(100.0 / SPREAD * TILT.cos()),
                                                    border_radius: BorderRadius::all(percent(50)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::NONE),
                                                BoxShadow::new(
                                                    Color::NONE,
                                                    px(0),
                                                    px(0),
                                                    px(2),
                                                    px(28)
                                                ),
                                                Pickable::IGNORE,
                                            )],
                                        ));
                                        if !item.label.is_empty() && !item.on_it {
                                            let mut words = tile.spawn((
                                                Text::new(item.label.clone()),
                                                fonts.semibold(20.0),
                                                TextColor(colors::TEXT),
                                                Pickable::IGNORE,
                                            ));
                                            if words_over {
                                                words.insert(Node {
                                                    position_type: PositionType::Absolute,
                                                    bottom: px(4),
                                                    ..default()
                                                });
                                            }
                                        }
                                    });
                            }
                        });
                }
            });
            row.spawn((
                Name::new("Spread's picture"),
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
        if let Some(words) = &spread.leave {
            all.spawn((
                Name::new("Spread's leave"),
                Leave,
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
                observe(on_leave),
                children![(
                    Text::new(words.clone()),
                    fonts.regular(14.0),
                    TextColor(colors::MUTED),
                    Pickable::IGNORE,
                )],
            ));
        }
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
        let (columns, rows) = (of.columns() as u32, of.rows.max(1) as u32);
        let wide = of.wide.max(1.0);
        let tile = tile(of.columns());
        let high = (tile as f32 / wide).round().max(1.0) as u32;
        let mut image = Image::new_target_texture(
            columns * tile,
            rows * high,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let image = images.add(image);
        let side = 2.0 * of.radius * SPREAD;
        let shows = Vec2::new(side * columns as f32, side / wide * rows as f32);
        let from = of.radius * 40.0;
        let camera = commands
            .spawn((camera(image.clone(), shows, from), Lens, ChildOf(stage)))
            .id();
        let env = (environments.as_ref().zip(chosen.as_ref())).and_then(|(all, c)| all.chosen(c));
        if let Some(env) = env {
            let layer = RenderLayers::layer(LAYER);
            let sun = crate::scene::light_overlay(&mut commands, camera, env, &server, layer);
            commands.entity(sun).insert(ChildOf(stage));
        }
        for (mut picture, mut seen) in &mut pictures {
            picture.image = image.clone();
            *seen = Visibility::Inherited;
        }
    }
}

/// A camera that draws the stage's layer into this picture, as much of it as `shows`, from so far off.
fn camera(image: Handle<Image>, shows: Vec2, far: f32) -> impl Bundle {
    // From over the player's side of them, so the far rim is a little higher.
    let from = Vec3::new(0.0, TILT.cos(), TILT.sin()) * far;
    (
        Name::new("Camera of the spread"),
        Camera3d::default(),
        Camera {
            // Drawn before the window's cameras, whose interface shows it.
            order: -4,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        RenderTarget::Image(ImageRenderTarget {
            handle: image,
            scale_factor: 1.0,
        }),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: shows.x,
                height: shows.y,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
        crate::scene::Apart,
        RenderLayers::layer(LAYER),
    )
}

/// Looks at what `board.rs` lays out on this layer behind the loading screen (`loading.rs`), as a stage is
/// looked at: a shader is compiled for a kind of view, and this one is not the table's.
fn rehearse(
    mut commands: Commands,
    stage: crate::loading::Stage,
    mut images: ResMut<Assets<Image>>,
    (environments, chosen): (Option<Res<Environments>>, Option<Res<Chosen>>),
    server: Res<AssetServer>,
) {
    if !stage.look().is_some_and(Appearance::spreads) {
        return;
    }
    let mut image = Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    let seen = camera(images.add(image), Vec2::splat(0.01), 1.0);
    let camera = commands.spawn((seen, crate::loading::Rehearsal)).id();
    let env = (environments.as_ref().zip(chosen.as_ref())).and_then(|(all, c)| all.chosen(c));
    if let Some(env) = env {
        let layer = RenderLayers::layer(LAYER);
        let sun = crate::scene::light_overlay(&mut commands, camera, env, &server, layer);
        commands.entity(sun).insert(crate::loading::Rehearsal);
    }
}

/// The room an overlay keeps clear round what it spreads, in logical pixels: a tray keeps clear
/// of the game's panel, over the window's bottom; any other spread, in a window, of the game's
/// panel on the left (unless it stands `aside`: `game_panel::Aside`), of what the room says
/// covers either side (`camera::Room`: a status board on the right) and of the bottom (the panel
/// of actions, which would show the same choices again, gives way to it: `darkens`). Over a
/// panel of its own (a headset's), none.
pub fn padding(tray: bool, in_window: bool, room: crate::camera::Room, aside: bool) -> UiRect {
    let line = BOTTOM + TRAY_ABOVE;
    let card = if aside { 0.0 } else { TRAY_ASIDE };
    match (tray, in_window) {
        (true, _) => UiRect {
            left: px(TRAY_ASIDE),
            right: px(TRAY_ASIDE),
            bottom: px(line),
            ..default()
        },
        (false, true) => UiRect {
            left: px(card.max(room.left + crate::game_panel::MARGIN)),
            right: px(room.right + crate::game_panel::MARGIN),
            top: px(crate::game_panel::MARGIN),
            bottom: px(line),
        },
        (false, false) => UiRect::ZERO,
    }
}

/// Sizes the things to the window: side by side across most of the room the overlay leaves
/// them (`padding`), no taller than leaves room for the words over and under them.
/// The tiles' nodes, apart from the pictures' and the overlay's.
type TileNodes = (With<Tile>, Without<Picture>, Without<Overlay>);

fn place(
    open: Res<Open>,
    (room, aside): (
        Option<Res<crate::camera::Room>>,
        Option<Res<crate::game_panel::Aside>>,
    ),
    stages: Query<&Stage>,
    overlay: Single<(&ComputedNode, &mut Node, Has<UiTargetCamera>), With<Overlay>>,
    mut tiles: Query<&mut Node, TileNodes>,
    mut pictures: Query<&mut Node, (With<Picture>, Without<Overlay>)>,
) {
    let count = open.0.as_ref().map_or(0, |s| s.items.len().min(MOST));
    let tray = open.0.as_ref().is_some_and(|s| s.tray);
    let rows = rows(count, tray);
    let columns = columns(count, rows);
    let (overlay, mut node, elsewhere) = overlay.into_inner();
    let room = room.map_or_else(Default::default, |r| *r);
    let aside = aside.is_some_and(|a| a.0);
    let padding = padding(tray, !elsewhere, room, aside);
    if node.padding != padding {
        node.padding = padding;
    }
    let mut room = overlay.size() * overlay.inverse_scale_factor();
    if tray {
        room.x -= 2.0 * TRAY_ASIDE;
    } else {
        room.x -= padding_px(padding.left) + padding_px(padding.right);
        room.y -= padding_px(padding.top) + padding_px(padding.bottom);
    }
    if count == 0 || room.x <= 0.0 {
        return;
    }
    let aspect = stages.iter().next().map_or(1.0, |s| s.wide.max(1.0));
    let side = share(room, count, tray, aspect);
    let (wide, high) = (px(side), px((side / aspect).round()));
    for mut tile in &mut tiles {
        if tile.width != wide {
            tile.width = wide;
            tile.height = high;
        }
    }
    let (all, tall) = (
        px(side * columns as f32),
        px((side / aspect).round() * rows as f32),
    );
    for mut picture in &mut pictures {
        if picture.width != all || picture.height != tall {
            picture.width = all;
            picture.height = tall;
        }
    }
}

/// How wide each thing's share of the window is, in logical pixels, of `count` things in this
/// much room, each share `aspect` times as wide as it is high: their rows across most of the
/// room's width, no taller together than leaves room for the words over and under them.
fn share(room: Vec2, count: usize, tray: bool, aspect: f32) -> f32 {
    let rows = rows(count, tray);
    let (wide, high) = match (tray, rows) {
        (true, _) => (TRAY_WIDE, TRAY_HIGH),
        (false, 1) => (WIDE, HIGH),
        _ => (WIDE, HIGH_IN_TWO),
    };
    (room.x * wide / columns(count, rows) as f32)
        .min(room.y * high * aspect)
        .round()
}

/// A length `padding` gives, in logical pixels.
fn padding_px(v: Val) -> f32 {
    match v {
        Val::Px(n) => n,
        _ => 0.0,
    }
}

/// The button that takes the spread away, apart from a thing's ground.
type LeaveButton = (With<Leave>, Without<Ground>);

/// Which thing the pointer is over: its ground lit, a soft sound as the pointer comes onto it.
fn point(
    buttons: Query<(&ItemButton, &Hovered)>,
    mut grounds: Query<(&Ground, &mut BackgroundColor, &mut BoxShadow)>,
    mut leaves: Query<(&Hovered, &mut BackgroundColor), LeaveButton>,
    mut pointed: ResMut<Pointed>,
    mut cues: MessageWriter<Cue>,
) {
    let now = buttons.iter().find(|(_, h)| h.get()).map(|(b, _)| b.0);
    for (hovered, mut ground) in &mut leaves {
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
        let lit = now == Some(ground.item);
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

/// Lifts the thing pointed at towards the eye, and lets the others down; in a tray, glows it in
/// the spread's paint.
#[allow(clippy::type_complexity)]
fn lean(
    mut commands: Commands,
    time: Res<Time>,
    (pointed, open): (Res<Pointed>, Res<Open>),
    mut models: Query<(Entity, &Model, &mut Transform, Option<&Glow>, Has<Aura>)>,
) {
    let step = (time.delta_secs() * LIFT_RATE).min(1.0);
    let tray = open.0.as_ref().filter(|s| s.tray);
    for (entity, model, mut at, glow, glowing) in &mut models {
        let on = pointed.0 == Some(model.0);
        match (tray, glow) {
            (Some(spread), Some(glow)) if on && !glowing => {
                let [r, g, b, _] = spread.paint.to_srgba().to_f32_array();
                commands.entity(entity).insert(Aura {
                    width: glow.0,
                    color: crate::aura::bright([r, g, b]),
                    inlays: false,
                });
            }
            _ if glowing && !(on && tray.is_some()) => {
                commands.entity(entity).remove::<Aura>();
            }
            _ => {}
        }
        let wanted = match (on, tray) {
            (true, Some(_)) => TRAY_LIFTED,
            (true, None) => LIFTED,
            _ => 1.0,
        };
        let now = at.scale.x;
        if (now - wanted).abs() > 1e-4 {
            at.scale = Vec3::splat(now + (wanted - now) * step);
        }
    }
}

/// The card of words for the thing under the pointer, where it has any.
fn explain(pointed: Res<Pointed>, open: Res<Open>, mut saying: ResMut<Saying>) {
    let item = pointed
        .0
        .and_then(|i| open.0.as_ref()?.items.get(i))
        .filter(|item| !item.hint.is_empty());
    if let Some(item) = item {
        saying.0 = Some(Words::plain(item.label.clone(), item.hint.clone()));
    }
}

/// Takes the spread away and says so: its button, a click where any click does, or a
/// controller's button to go back.
pub fn leave(open: &mut Open, left: &mut MessageWriter<Left>) {
    if let Some(spread) = open.0.take() {
        left.write(Left(spread.who));
    }
}

/// A click on a thing: its owner is told, with where on the picture it was made, and where any
/// click ends the spread, it ends.
fn on_press(
    activate: On<Activate>,
    buttons: Query<&ItemButton>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    picture: Query<(&ComputedNode, &UiGlobalTransform), With<Picture>>,
    overlay: Query<(), (With<Overlay>, Without<UiTargetCamera>)>,
    mut open: ResMut<Open>,
    mut told: (MessageWriter<Picked>, MessageWriter<Left>),
) {
    let (picked, left) = (&mut told.0, &mut told.1);
    let (Ok(button), Some(spread)) = (buttons.get(activate.entity), open.0.as_ref()) else {
        return;
    };
    // Where the window's pointer is on the picture, where the overlay is the window's (not a
    // headset's panel).
    let at = (|| {
        overlay.single().ok()?;
        let window = windows.single().ok()?;
        let pointer = window.cursor_position()? * window.scale_factor();
        let (node, transform) = picture.single().ok()?;
        node.normalize_point(*transform, pointer)
            .map(|n| n + Vec2::splat(0.5))
    })();
    picked.write(Picked {
        who: spread.who,
        item: button.0,
        at,
    });
    if spread.any_click_ends {
        leave(&mut open, left);
    }
}

/// The button under the things: the spread is taken away.
fn on_leave(_: On<Activate>, mut open: ResMut<Open>, mut left: MessageWriter<Left>) {
    leave(&mut open, &mut left);
}

/// A click anywhere on the darkened window, where any click ends the spread.
fn on_click(_: On<PointerClick>, mut open: ResMut<Open>, mut left: MessageWriter<Left>) {
    if open.0.as_ref().is_some_and(|s| s.any_click_ends) {
        leave(&mut open, &mut left);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_message::<Cue>()
            .init_resource::<Saying>()
            .insert_resource(UiFonts::for_test())
            .add_plugins(SpreadPlugin);
        app
    }

    /// Whether the window is darkened, and how many things stand on it.
    pub(crate) fn shown(app: &mut App) -> (Display, usize) {
        let world = app.world_mut();
        let display = world
            .query_filtered::<&Node, With<Overlay>>()
            .single(world)
            .unwrap()
            .display;
        let buttons = world.query::<&ItemButton>().iter(world).count();
        (display, buttons)
    }

    fn spread(things: usize, any_click_ends: bool) -> Spread {
        Spread {
            who: "test",
            title: "Which?".into(),
            items: (0..things)
                .map(|i| Item {
                    label: format!("thing {i}"),
                    ..default()
                })
                .collect(),
            paint: Color::WHITE,
            leave: (!any_click_ends).then(|| "Not now".to_string()),
            any_click_ends,
            tray: false,
        }
    }

    fn messages<M: Message + Clone>(app: &mut App) -> Vec<M> {
        app.world_mut()
            .resource_mut::<Messages<M>>()
            .drain()
            .collect()
    }

    #[test]
    fn the_window_is_darkened_with_a_button_for_each_thing_while_a_spread_is_open() {
        let mut app = app();
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        app.world_mut().resource_mut::<Open>().0 = Some(spread(3, false));
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 3));
        let leaves = |app: &mut App| {
            let world = app.world_mut();
            world.query::<&Leave>().iter(world).count()
        };
        assert_eq!(leaves(&mut app), 1);
        // One any click ends has no button to leave it by.
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, true));
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        assert_eq!(leaves(&mut app), 0);
        app.world_mut().resource_mut::<Open>().0 = None;
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
    }

    /// In a window, what darkens it stands clear of the game's panel and the line along the
    /// window's bottom, where the panel of actions gives way to it; over a headset's panel of
    /// its own it takes all the room.
    #[test]
    fn a_spread_keeps_clear_of_the_games_panel_in_a_window() {
        let mut app = app();
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, false));
        app.update();
        let padding = |app: &mut App| {
            let world = app.world_mut();
            world
                .query_filtered::<&Node, With<Overlay>>()
                .single(world)
                .unwrap()
                .padding
        };
        let clear = padding(&mut app);
        assert_eq!(clear.left, px(TRAY_ASIDE), "clear of the game's panel");
        assert!(matches!(clear.bottom, Val::Px(n) if n > BOTTOM));
        assert!(app.world().resource::<Open>().darkens());
        // A tray darkens nothing, and keeps to the middle as it did.
        let mut tray = spread(2, false);
        tray.tray = true;
        app.world_mut().resource_mut::<Open>().0 = Some(tray);
        app.update();
        assert!(!app.world().resource::<Open>().darkens());
        assert_eq!(
            padding(&mut app),
            super::padding(true, true, default(), false)
        );
        assert_eq!(padding(&mut app).right, px(TRAY_ASIDE));
        // Beside a status board, clear of it too.
        app.insert_resource(crate::camera::Room {
            left: crate::game_panel::MARGIN + crate::game_panel::WIDTH,
            right: 312.0,
        });
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, false));
        app.update();
        let beside = padding(&mut app);
        assert_eq!(beside.left, px(TRAY_ASIDE));
        assert_eq!(beside.right, px(312.0 + crate::game_panel::MARGIN));
        // The game's panel aside: the room reaches the window's left edge, and so does it.
        app.insert_resource(crate::camera::Room {
            left: 0.0,
            right: 312.0,
        });
        app.insert_resource(crate::game_panel::Aside(true));
        app.update();
        assert_eq!(padding(&mut app).left, px(crate::game_panel::MARGIN));
        app.world_mut()
            .remove_resource::<crate::game_panel::Aside>();
        app.world_mut().remove_resource::<crate::camera::Room>();
        // A headset's panel of its own.
        let camera = app.world_mut().spawn_empty().id();
        let world = app.world_mut();
        let overlay = world
            .query_filtered::<Entity, With<Overlay>>()
            .single(world)
            .unwrap();
        world.entity_mut(overlay).insert(UiTargetCamera(camera));
        world.resource_mut::<Open>().0 = Some(spread(2, false));
        app.update();
        assert_eq!(padding(&mut app), UiRect::ZERO);
        // Nothing spread darkens nothing.
        app.world_mut().resource_mut::<Open>().0 = None;
        assert!(!app.world().resource::<Open>().darkens());
    }

    #[test]
    fn words_already_on_a_thing_are_not_written_under_it_but_the_card_says_them() {
        let mut app = app();
        let mut tablets = spread(2, false);
        tablets.items[1].on_it = true;
        tablets.items[1].hint = "What it does.".into();
        app.world_mut().resource_mut::<Open>().0 = Some(tablets);
        app.update();
        let under = |app: &mut App| {
            let world = app.world_mut();
            let mut said: Vec<String> = world
                .query::<&Text>()
                .iter(world)
                .map(|t| t.0.clone())
                .collect();
            said.sort();
            said
        };
        assert_eq!(under(&mut app), ["Not now", "Which?", "thing 0"]);
        app.world_mut().resource_mut::<Pointed>().0 = Some(1);
        app.update();
        assert_eq!(
            app.world().resource::<Saying>().0,
            Some(Words::plain("thing 1".into(), "What it does.".into()))
        );
    }

    #[test]
    fn a_click_on_a_thing_tells_its_owner_and_ends_only_a_spread_any_click_ends() {
        let mut app = app();
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, false));
        app.update();
        let button = |app: &mut App, i: usize| {
            let world = app.world_mut();
            world
                .query::<(Entity, &ItemButton)>()
                .iter(world)
                .find(|(_, b)| b.0 == i)
                .unwrap()
                .0
        };
        let second = button(&mut app, 1);
        app.world_mut().trigger(Activate { entity: second });
        app.update();
        assert_eq!(
            messages::<Picked>(&mut app),
            [Picked {
                who: "test",
                item: 1,
                at: None,
            }]
        );
        assert!(messages::<Left>(&mut app).is_empty());
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        // Where any click ends it, it is gone and its owner told of both.
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, true));
        app.update();
        let first = button(&mut app, 0);
        app.world_mut().trigger(Activate { entity: first });
        app.update();
        assert_eq!(messages::<Picked>(&mut app).len(), 1);
        assert_eq!(messages::<Left>(&mut app), [Left("test")]);
        assert_eq!(shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn a_tray_leaves_the_table_to_be_clicked_and_glows_the_thing_pointed_at() {
        let mut app = app();
        let mut tray = spread(2, false);
        tray.tray = true;
        tray.title = String::new();
        tray.leave = None;
        for item in &mut tray.items {
            item.on_it = true;
        }
        app.world_mut().resource_mut::<Open>().0 = Some(tray);
        let models: Vec<Entity> = (0..2)
            .map(|i| {
                app.world_mut()
                    .spawn((Model(i), Glow(0.002), Transform::default()))
                    .id()
            })
            .collect();
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        // Not darkened, and no target itself: only its things are.
        let world = app.world_mut();
        let (background, pickable) = world
            .query_filtered::<(&BackgroundColor, &Pickable), With<Overlay>>()
            .single(world)
            .unwrap();
        assert_eq!(background.0, Color::NONE);
        assert_eq!(*pickable, Pickable::IGNORE);
        assert_eq!(world.query::<&Ground>().iter(world).count(), 0);
        assert_eq!(world.query::<&Text>().iter(world).count(), 0, "no words");
        // The one pointed at glows round its body, and grows; the other does neither.
        let hover = |app: &mut App, on: bool| {
            let world = app.world_mut();
            let buttons: Vec<(Entity, usize)> = world
                .query::<(Entity, &ItemButton)>()
                .iter(world)
                .map(|(e, b)| (e, b.0))
                .collect();
            for (button, i) in buttons {
                world.entity_mut(button).insert(Hovered(on && i == 1));
            }
        };
        hover(&mut app, true);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(50),
        ));
        for _ in 0..30 {
            app.update();
        }
        let glow = |app: &mut App, e: Entity| app.world().get::<Aura>(e).copied();
        let scale = |app: &mut App, e: Entity| app.world().get::<Transform>(e).unwrap().scale.x;
        let aura = glow(&mut app, models[1]).expect("a glow");
        assert_eq!((aura.width, aura.inlays), (0.002, false));
        assert!(glow(&mut app, models[0]).is_none());
        assert!(
            scale(&mut app, models[1]) > 1.05,
            "{}",
            scale(&mut app, models[1])
        );
        assert_eq!(scale(&mut app, models[0]), 1.0);
        hover(&mut app, false);
        for _ in 0..30 {
            app.update();
        }
        assert!(glow(&mut app, models[1]).is_none());
        assert!(scale(&mut app, models[1]) < 1.01);
    }

    #[test]
    fn the_button_under_the_things_takes_them_away() {
        let mut app = app();
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, false));
        app.update();
        let world = app.world_mut();
        let button = world
            .query_filtered::<Entity, With<Leave>>()
            .single(world)
            .unwrap();
        world.trigger(Activate { entity: button });
        app.update();
        assert_eq!(messages::<Left>(&mut app), [Left("test")]);
        assert_eq!(shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn a_stage_laid_gets_a_camera_on_the_spreads_layer_and_the_overlay_its_picture() {
        let mut app = app();
        app.world_mut().resource_mut::<Open>().0 = Some(spread(2, false));
        app.update();
        let stage = app
            .world_mut()
            .spawn((
                Stage {
                    count: 2,
                    rows: 1,
                    radius: 0.02,
                    wide: 1.0,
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
            panic!("the things are drawn without perspective");
        };
        let ScalingMode::Fixed { width, height } = ortho.scaling_mode else {
            panic!("a fixed view");
        };
        assert!(
            (width - 2.0 * height).abs() < 1e-6,
            "two things side by side"
        );
        assert!(height > 2.0 * 0.02, "room round a thing");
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
        // A slab twice as wide as deep has a share half as high, drawn and in the window.
        app.world_mut().entity_mut(stage).despawn();
        app.world_mut().resource_mut::<Open>().0 = Some(spread(1, true));
        app.update();
        app.world_mut().spawn((
            Stage {
                count: 1,
                rows: 1,
                radius: 0.05,
                wide: 2.0,
            },
            Transform::default(),
        ));
        app.update();
        let world = app.world_mut();
        let Projection::Orthographic(ortho) = world.query::<&Projection>().single(world).unwrap()
        else {
            panic!("the things are drawn without perspective");
        };
        let ScalingMode::Fixed { width, height } = ortho.scaling_mode else {
            panic!("a fixed view");
        };
        assert!((width - 2.0 * height).abs() < 1e-6, "a wide share");
        let picture = world
            .query_filtered::<&ImageNode, With<Picture>>()
            .single(world)
            .unwrap()
            .image
            .clone();
        let image = world.resource::<Assets<Image>>().get(&picture).unwrap();
        assert_eq!((image.width(), image.height()), (TILE, TILE / 2));
    }

    #[test]
    fn many_things_share_a_picture_no_wider_than_a_card_draws() {
        assert_eq!(tile(1), TILE);
        assert_eq!(tile(4), TILE);
        for count in 1..=MOST + 3 {
            assert!(tile(count) * count.min(MOST) as u32 <= PICTURE_MOST);
            assert!(tile(count) >= 256, "still read: {count}");
        }
    }

    fn stage(count: usize, wide: f32) -> Stage {
        Stage {
            count,
            rows: rows(count, false),
            radius: 0.02,
            wide,
        }
    }

    #[test]
    fn things_stand_side_by_side_about_the_stages_middle() {
        assert_eq!(stage(1, 1.0).at(0), Vec3::ZERO);
        let (a, b) = (stage(2, 1.0).at(0), stage(2, 1.0).at(1));
        assert!(
            (a.x + b.x).abs() < 1e-6 && b.x > 0.02,
            "apart, neither touching: {a} {b}"
        );
        assert!((b.x - a.x - 2.0 * 0.02 * SPREAD).abs() < 1e-6);
        assert_eq!((a.y, a.z, b.y, b.z), (0.0, 0.0, 0.0, 0.0), "in one row");
    }

    /// Six tablets in one row were too small to read: more than four are two rows, the first
    /// the longer, each as far from the next as a share is high in the picture, a shorter
    /// second row in the middle under the first.
    #[test]
    fn more_than_four_things_stand_in_two_rows_the_shorter_under_the_middle() {
        assert_eq!(rows(4, false), 1);
        assert_eq!(rows(5, false), 2);
        assert_eq!(rows(MOST + 3, false), 2);
        assert_eq!(rows(8, true), 1, "a tray is one row along the bottom");
        let five = stage(5, 2.0);
        assert_eq!(five.columns(), 3);
        let at: Vec<Vec3> = (0..5).map(|i| five.at(i)).collect();
        let side = 2.0 * 0.02 * SPREAD;
        // The first row's three about the middle, over the second's two.
        assert!((at[0].x + side).abs() < 1e-6 && at[1].x.abs() < 1e-6);
        assert!((at[3].x + side / 2.0).abs() < 1e-6 && (at[4].x - side / 2.0).abs() < 1e-6);
        let up = Vec3::new(0.0, TILT.sin(), -TILT.cos());
        let apart = (at[0] - at[3]).dot(up);
        assert!(
            (apart - side / 2.0).abs() < 1e-6,
            "a share's height: {apart}"
        );
        assert!((at[0] - at[3]).reject_from(up).y.abs() < 1e-6);
        assert!(
            (at[0].dot(up) + at[3].dot(up)).abs() < 1e-6,
            "about the middle"
        );
        // Each larger than in one row, and both rows within the room.
        let room = Vec2::new(912.0, 634.0);
        let one_row = (room.x * WIDE / 6.0).min(room.y * HIGH * 1.5).round();
        let two = share(room, 6, false, 1.5);
        assert!(two > 1.6 * one_row, "{two} against {one_row}");
        assert!(2.0 * two / 1.5 < room.y * 0.85);
        assert_eq!(share(room, 4, false, 1.5), (room.x * WIDE / 4.0).round());
    }

    #[test]
    fn the_thing_pointed_at_is_lifted_and_the_others_let_down() {
        let mut app = app();
        app.update();
        let a = app.world_mut().spawn((Model(0), Transform::default())).id();
        let b = app
            .world_mut()
            .spawn((Model(1), Transform::from_scale(Vec3::splat(LIFTED))))
            .id();
        // The pointer over the first one's button.
        app.world_mut().spawn((ItemButton(0), Hovered(true)));
        app.world_mut().spawn((ItemButton(1), Hovered(false)));
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            app.update();
        }
        let scale = |app: &App, e| app.world().get::<Transform>(e).unwrap().scale.x;
        assert!((scale(&app, a) - LIFTED).abs() < 0.01, "{}", scale(&app, a));
        assert!((scale(&app, b) - 1.0).abs() < 0.01, "{}", scale(&app, b));
        assert_eq!(app.world().resource::<Pointed>().0, Some(0));
    }

    #[test]
    fn a_point_of_the_picture_is_a_ray_through_the_camera_that_draws_it() {
        let eye = Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z);
        let mut lens = OrthographicProjection::default_3d();
        lens.area = Rect::new(-1.0, -0.5, 1.0, 0.5);
        let projection = Projection::Orthographic(lens);
        let ray = |at| ray(&GlobalTransform::from(eye), &projection, at).unwrap();
        let middle = ray(Vec2::splat(0.5));
        assert!(middle.origin.abs_diff_eq(Vec3::new(0.0, 10.0, 0.0), 1e-5));
        assert!(middle.direction.abs_diff_eq(Vec3::NEG_Y, 1e-5));
        // The picture's top left corner: left and up the picture, which is away (-z) here.
        let corner = ray(Vec2::ZERO);
        assert!(corner.origin.abs_diff_eq(Vec3::new(-1.0, 10.0, -0.5), 1e-5));
        let perspective = Projection::Perspective(PerspectiveProjection::default());
        assert!(super::ray(&GlobalTransform::from(eye), &perspective, Vec2::ZERO).is_none());
    }
}
