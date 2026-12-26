//! A seat's card on the status board (format 51): what a click on a seat's plaque opens beside
//! the board, in the board's art. It is the seat's page of the game's book of reference
//! (`codex.rs`, what it says is `card_sheet.rs`'s): its ability, a tile for each of its pieces,
//! a cover for each of its books, open once the seat has it, its tasks, and whatever else the
//! book has for it.
//!
//! **A click on any of them opens its page on a leaf that slides out from under the card** on
//! its other side, so that the card is never lost: a piece with everything about it, a book with
//! its rule and, under a bar that a click unfolds, what the rulebook settles about it. A page
//! leads on to others, *Back* the way one came ([`Reading`], the trail), and the part of the
//! card it is of has the light running round it. Esc, or a click on the cross, closes the leaf,
//! then the card (`escape_menu.rs` asks [`Reading::escape`] first).
//!
//! Its size follows the window's height as the board's does, and it ends above what the panels
//! cover along the window's bottom (`camera::Floor`): the same whatever it shows, its contents
//! scrolled where they are longer. Where the window is too narrow for both, the leaf lies over
//! the card (`Stands::over`).
//!
//! **It is drawn again only when what it says changes**, each of the two on its own, so that
//! nothing under the pointer flickers as the game goes on; how far it was scrolled is kept.
//!
//! [`stands`], [`columns`], [`Reading`] and [`rest`] have no Bevy systems in them.

use std::collections::BTreeSet;

use bevy::camera::visibility::VisibilitySystems;
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::{LetterSpacing, LineHeight};
use bevy::ui::{Pressed, UiSystems};
use bevy::ui_render::prelude::MaterialNode;
use bevy::ui_widgets::{
    Activate, Button, ControlOrientation, ScrollArea, Scrollbar, ScrollbarThumb, observe,
};
use bevy::window::PrimaryWindow;

use super::card_sheet::{
    Art, Block, Body, Captor, Card, Cell, Cover, Held, Link, Page, Part, Picture, Pips, Place,
    Reader, Rule, Ruled, Task, Tile, Writ,
};
use super::chat_page::{PRESS, press};
use super::{
    BONE, Board, COLUMN_RIGHT, COLUMN_TOP, CREST, CREST_OUT, GOLD, INK, LARGEST, LIGHT_OUT, PAD,
    PLAIN_EDGE, PLAIN_PLAQUE, PLAYER, Pictures, Plaque, PlaqueParts, QUIET, SMALLEST, Tab, Tabs,
    WIDTH, light_uniform, medallion_node,
};
use crate::appearance::{Appearances, Face as Lettered, StatusLook};
use crate::browser::colors;
use crate::camera;
use crate::codex::{self, Codex, Library, Measure};
use crate::fonts::UiFonts;
use crate::game_panel::SeatCards;
use crate::net::WatchStatus;
use crate::net::api::Position;
use crate::panel_art::{Raised, RunningLight, ease_out, made_light_color, sliced};
use crate::slab_tooltip::Load;
use crate::words_card::{Plate, WordsPlate};

/// How wide the card is, the leaf beside it, and the room between them and beside the board, at
/// a window 1080 pixels tall.
pub const CARD: f32 = 620.0;
pub const LEAF: f32 = 478.0;
pub const BETWEEN: f32 = 8.0;
/// How far the card keeps above what the panels cover along the window's bottom, and at least
/// from the window's edges.
pub const OVER_FLOOR: f32 = 8.0;
pub const FROM_EDGE: f32 = 16.0;
/// The tallest it is.
pub const TALLEST: f32 = 940.0;
/// How far in from a panel's edge what it says lies, across, clear of its frame; the last of it
/// is the scrolled part's own, so that a light round something at its edge is not cut off.
const IN: f32 = 24.0;
const GUTTER: f32 = 13.0;
/// Above and below what scrolls, the same.
const ENDS: f32 = 9.0;
/// The frame and no more, under it.
const FOOT: f32 = 15.0;
/// The bar beside what scrolls, in the room between the two: how wide, and how far in.
const BAR: f32 = 4.0;
const BAR_IN: f32 = 16.5;
/// How long the card and its leaf take to slide out or back, and a page to settle.
pub const SLIDE: f32 = 0.24;
pub const SETTLE: f32 = 0.2;
/// How long a part takes to rise under the pointer.
const RISE: f32 = 0.1;

/// Type sizes: the seat's name at the head of its card, a page's name, a part's title, a name in
/// a part, words to read, and the smaller ones after them.
const TITLE_TYPE: f32 = 29.0;
const PAGE_TYPE: f32 = 25.0;
const PART_TYPE: f32 = 15.0;
const NAME_TYPE: f32 = 16.0;
const READ_TYPE: f32 = 14.0;
/// The picture after words written on the card, square.
const WRIT_PICTURE: f32 = 44.0;
const FINE_TYPE: f32 = 12.0;
const BRIEF_TYPE: f32 = 11.0;
/// Words to read are quieter than names, and lighter than what is only said beside them.
const BODY: Color = Color::srgb(0.835, 0.806, 0.734);

/// Heights: the card's heading, a part's title and the look's line after it, a tile, a cover
/// (its width by the room), a task's line.
const HEAD: f32 = 104.0;
const TITLE: f32 = 17.0;
const RULE: f32 = 9.0;
const TILE: f32 = 129.0;
const COVER: Vec2 = Vec2::new(86.0, 124.0);
const TASK: f32 = 45.0;
/// A task's mark, the picture of what lies on it, and the portrait of a piece held.
const MARK: f32 = 28.0;
const LAID: f32 = 32.0;
const HELD: f32 = 37.0;
/// How far in from a tile's edges its portrait begins, under the frame's, how much of its foot
/// is the plate its name is on, and how far in from the tile's edges the name keeps.
const TILE_IN: f32 = 5.0;
const TILE_PLATE: f32 = 43.0;
const TILE_NAME: f32 = 6.0;
/// Where the seat's emblem lies large and faint on the heading, its middle from the left, and how
/// large: in the ring the look's picture has there.
const HEAD_EMBLEM: f32 = 472.0;
const HEAD_EMBLEM_SIZE: f32 = 100.0;
/// How wide the words on the heading are, clear of it.
const HEAD_WORDS: f32 = 294.0;
/// How large the same lies at the leaf's foot, behind what it says.
const LEAF_EMBLEM: f32 = 250.0;

pub(super) fn add_systems(app: &mut App) {
    app.init_resource::<Reading>()
        .init_resource::<Drawn>()
        .init_resource::<OpenAtStart>()
        .init_resource::<WordsPlate>()
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            (open_at_start, draw, slide, (settle, lift, faces, ring))
                .chain()
                .after(super::build)
                .after(super::tabs::follow),
        )
        // Once what scrolls is laid out, so that a panel drawn again has its bar in that frame.
        .add_systems(
            PostUpdate,
            (
                bars.after(UiSystems::Layout)
                    .before(VisibilitySystems::VisibilityPropagate),
                clip_thumbs.after(UiSystems::PostLayout),
            ),
        )
        .add_systems(Update, letter_words.after(super::build));
}

// ---------------------------------------------------------------------------------------------
// Where it stands, and what is read: no Bevy systems.

/// Where the card and its leaf stand in a window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stands {
    pub scale: f32,
    /// From the window's top, and how tall.
    pub top: f32,
    pub height: f32,
    /// The card's right edge, from the window's right.
    pub right: f32,
    pub card: f32,
    pub leaf: f32,
    /// The window has no room for both: the leaf lies over the card.
    pub over: bool,
    /// What the leaf is drawn at: as the card is, but where it has the whole of a face.
    pub leaf_scale: f32,
}

/// Where they stand in a window of `window` logical pixels, beside a board drawn at `board`
/// times its size, above what the panels cover along the bottom (`floor`).
pub fn stands(window: Vec2, board: f32, floor: f32) -> Stands {
    let right = COLUMN_RIGHT + WIDTH * board + BETWEEN;
    let room = (window.x - right - FROM_EDGE).max(1.0);
    let step = |s: f32| (s * 40.0).floor() / 40.0;
    let scale = step((window.y / 1080.0).clamp(SMALLEST, LARGEST));
    let scale = if CARD * scale > room {
        step(room / CARD).max(0.5)
    } else {
        scale
    };
    // A little smaller, where that is all it takes for both to have room.
    let both = CARD + BETWEEN + LEAF;
    let fits = step(room / both);
    let scale = if both * scale > room && fits >= scale * 0.92 {
        fits
    } else {
        scale
    };
    let over = both * scale > room;
    let top = COLUMN_TOP;
    let below = (floor + OVER_FLOOR).max(FROM_EDGE);
    let height = (window.y - top - below).min(TALLEST * scale).max(240.0);
    Stands {
        scale,
        top,
        height,
        right,
        card: CARD * scale,
        leaf: if over { CARD * scale } else { LEAF * scale },
        over,
        leaf_scale: scale,
    }
}

/// Where they stand on a face of their own, `face` of its pixels large (`side::OnFace`): over the board,
/// one at a time, each as wide as the face, the leaf's words so much larger.
pub fn stands_on(face: Vec2) -> Stands {
    let step = |s: f32| (s * 40.0).floor() / 40.0;
    let scale = step((face.x - 2.0 * super::FACE_SIDE) / CARD).max(0.1);
    let wide = CARD * scale;
    let height = (face.y - 2.0 * super::FACE_SIDE).min(TALLEST * scale);
    Stands {
        scale,
        top: (face.y - height) / 2.0,
        height,
        right: (face.x - wide) / 2.0,
        card: wide,
        leaf: wide,
        over: true,
        leaf_scale: wide / LEAF,
    }
}

/// How `n` things lie in rows as wide as `room`, `gap` apart, each at least `least` and at most
/// `most` wide: how many to a row, and how wide each is. One row where they fit in one; else
/// rows as even as they can be.
pub fn columns(n: usize, room: f32, gap: f32, least: f32, most: f32) -> (usize, f32) {
    let n = n.max(1);
    let fits = (((room + gap) / (least + gap)).floor() as usize).max(1);
    let rows = n.div_ceil(fits);
    let columns = n.div_ceil(rows);
    let wide = (room - gap * (columns - 1) as f32) / columns as f32;
    (columns, wide.min(most))
}

/// Whose card is open, and the pages read beside it: the trail of them, the last the one shown,
/// each with how far it was scrolled, and the rulings unfolded.
#[derive(Resource, Debug, Default)]
pub struct Reading {
    of: Option<(String, u32)>,
    trail: Vec<(Place, f32)>,
    unfolded: BTreeSet<String>,
    /// The card is on the screen.
    shown: bool,
}

impl Reading {
    /// The card of seat `seat` in room `room` is open: what was read beside another's is not
    /// read beside this one.
    pub fn of(&mut self, room: &str, seat: u32) {
        if self
            .of
            .as_ref()
            .is_some_and(|(r, s)| r == room && *s == seat)
        {
            return;
        }
        self.of = Some((room.to_string(), seat));
        self.trail.clear();
        self.unfolded.clear();
    }

    /// The page shown.
    pub fn place(&self) -> Option<&Place> {
        self.trail.last().map(|(place, _)| place)
    }

    /// How far the page shown was scrolled when it was left.
    fn scrolled(&self) -> f32 {
        self.trail.last().map_or(0.0, |(_, at)| *at)
    }

    /// There is a page to go back to.
    pub fn deep(&self) -> bool {
        self.trail.len() > 1
    }

    /// A click on a part of the card: its page, with no way back but the card itself; the part
    /// whose page is shown already closes it.
    pub fn open(&mut self, place: Place) {
        if self.place() == Some(&place) {
            self.trail.clear();
        } else {
            self.trail = vec![(place, 0.0)];
        }
    }

    /// A click on a way on in the page shown, scrolled this far. To a page on the way here, it
    /// goes back to it.
    pub fn on(&mut self, place: Place, scrolled: f32) {
        if let Some(i) = self.trail.iter().position(|(p, _)| *p == place) {
            self.trail.truncate(i + 1);
            return;
        }
        if let Some((_, at)) = self.trail.last_mut() {
            *at = scrolled;
        }
        self.trail.push((place, 0.0));
    }

    pub fn back(&mut self) {
        self.trail.pop();
    }

    /// Whether a card is on the screen, which `escape` would go a step back in.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// Closes the leaf.
    pub fn shut(&mut self) {
        self.trail.clear();
    }

    /// Unfolds the rulings under `key`, or folds them again.
    pub fn fold(&mut self, key: &str) {
        if !self.unfolded.remove(key) {
            self.unfolded.insert(key.to_string());
        }
    }

    /// The card of this seat, on the screen with no page beside it.
    #[cfg(test)]
    pub fn on_screen(room: &str, seat: u32) -> Self {
        Reading {
            of: Some((room.to_string(), seat)),
            shown: true,
            ..default()
        }
    }

    /// Esc: closes the leaf if it is open, else the card, and says whether there was anything to
    /// close: while the card is on the screen, Esc does nothing else. A page shown alone goes
    /// with its leaf.
    pub fn escape(&mut self, cards: &mut SeatCards) -> bool {
        if !self.shown {
            return false;
        }
        if self.trail.is_empty() || cards.alone() {
            cards.close();
        }
        self.shut();
        true
    }

    /// The button that goes back, in a headset: to the page read before this one, else as Esc does. Says
    /// whether there was anything to go back from.
    pub fn step_back(&mut self, cards: &mut SeatCards) -> bool {
        if self.shown && self.deep() {
            self.back();
            return true;
        }
        self.escape(cards)
    }
}

// ---------------------------------------------------------------------------------------------
// In the window.

/// The card and its leaf's root: what they slide in, cut off at the board's edge.
#[derive(Component)]
pub(crate) struct CardSpot;

/// One of the two.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Panel {
    Card,
    Leaf,
}

/// How far out a panel has slid: 0 away, 1 in its place.
#[derive(Component, Debug, Default)]
struct Slide {
    at: f32,
    out: bool,
    /// How far it slides, in logical pixels.
    way: f32,
}

/// The part of a panel that scrolls.
#[derive(Component)]
struct Scrolled(Panel);

/// What the two show, as they were drawn last.
#[derive(Resource, Debug, Default)]
struct Drawn {
    card: Option<Card>,
    leaf: Option<(Page, bool)>,
    /// What else the drawing depends on.
    stands: Stands,
    look: Option<StatusLook>,
    /// The leaf was shown alone.
    alone: bool,
}

/// What a click on a part does.
#[derive(Component, Debug, Clone, PartialEq)]
enum Go {
    /// On the card: opens the page beside it.
    Open(Place),
    /// On the leaf: on to another page.
    On(Place),
    Fold(String),
    Back,
    /// Closes the leaf.
    Shut,
    /// Closes the card.
    Close,
}

/// A part rises under the pointer, and is lighter (its [`Sheen`]): how far, at scale 1, and how
/// far it has.
#[derive(Component, Debug)]
struct Lift {
    up: f32,
    now: f32,
}

#[derive(Component)]
struct Sheen;

/// A part's picture as it stands: at rest, under the pointer, and while its page is shown.
#[derive(Component, Debug)]
struct Face {
    rest: Handle<Image>,
    hover: Option<Handle<Image>>,
    chosen: Option<Handle<Image>>,
}

/// The light round the part whose page is shown.
#[derive(Component)]
struct ChosenLight;

/// Newly drawn contents settle: they come a little from one side, out of a veil that fades.
#[derive(Component, Debug)]
struct Settling {
    t: f32,
    from: f32,
}

#[derive(Component)]
struct Veil(f32);

/// What shows beside and over the scrolled part of a panel: the bar, while there is more of it
/// than fits, and the shade at its foot, while there is more below.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum More {
    Bar(Panel),
    Below(Panel),
}

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Name::new("Seat card beside the status board"),
            CardSpot,
            crate::login::MainOnly,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                top: px(0),
                bottom: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
            GlobalZIndex(30),
        ))
        .with_children(|spot| {
            // The leaf first: it slides out from under the card.
            for panel in [Panel::Leaf, Panel::Card] {
                spot.spawn((
                    panel,
                    Slide::default(),
                    UiTransform::default(),
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                ));
            }
        });
}

/// What the card is drawn from besides the game.
type Makings<'w> = (
    Option<Res<'w, UiFonts>>,
    Option<Res<'w, Appearances>>,
    Option<Res<'w, AssetServer>>,
    Option<Res<'w, Library>>,
    Option<Res<'w, camera::Floor>>,
    Option<Res<'w, crate::spread::Open>>,
);

type SpotParts = (&'static mut Node, &'static CardSpot);
type PanelParts = (
    Entity,
    &'static Panel,
    &'static mut Node,
    &'static mut Slide,
);

/// Draws the card of the seat whose plaque was clicked, while the seats' tab shows, and the page
/// beside it: each again only when what it says changed.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    (mut cards, tabs, board): (ResMut<SeatCards>, Res<Tabs>, Res<Board>),
    (fonts, appearances, server, library, floor, spread): Makings,
    mut pictures: ResMut<Pictures>,
    mut reading: ResMut<Reading>,
    mut drawn: ResMut<Drawn>,
    mut spot: Query<SpotParts>,
    mut panels: Query<PanelParts, Without<CardSpot>>,
    scrolls: Query<(&Scrolled, &ScrollPosition)>,
    (windows, face): (
        Query<&Window, With<PrimaryWindow>>,
        Res<crate::side::OnFace>,
    ),
) {
    let Ok((mut spot, _)) = spot.single_mut() else {
        return;
    };
    // What is spread over the darkened window is to be chosen among first: the card is put away
    // while it shows, and is there again after it.
    let aside = spread.is_some_and(|s| s.darkens());
    let open = watch.table.as_ref().and_then(|table| {
        let sheet = board.sheet.as_ref()?;
        let look = board.look.as_ref()?;
        // A seat's card goes with the seats' plaques; a page read alone was opened from the line
        // under the heading, which is there whichever tab is chosen.
        if (tabs.chosen != Tab::Seats && !cards.alone()) || aside {
            return None;
        }
        let seat = cards.open_in(&table.room_code)?;
        let plaque = sheet.plaques.iter().find(|p| p.seat == seat)?;
        Some((table, look, plaque))
    });
    if reading.shown != open.is_some() {
        reading.shown = open.is_some();
    }
    let Some((table, look, plaque)) = open else {
        // Put away as it was, then hidden (`slide`).
        for (_, _, _, mut slide) in &mut panels {
            if slide.out {
                slide.out = false;
            }
        }
        return;
    };
    let (Some(fonts), Some(appearances), Some(shown)) = (fonts, appearances, watch.shown()) else {
        return;
    };
    if reading
        .of
        .as_ref()
        .is_none_or(|(room, seat)| *room != table.room_code || *seat != plaque.seat)
    {
        reading.of(&table.room_code, plaque.seat);
    }
    // A page shown alone that is put away takes the card's place with it.
    let alone = cards.alone();
    if alone && reading.place().is_none() {
        cards.close();
        return;
    }

    // Where they stand.
    let window = windows
        .single()
        .map_or(Vec2::new(1920.0, 1080.0), |w| w.size());
    let at = match face.0 {
        Some(face) => stands_on(face),
        None => stands(window, board.fit.scale, floor.map_or(0.0, |f| f.0)),
    };
    let moved = drawn.stands != at || drawn.alone != alone;
    let whole = match (alone, at.over) {
        (true, _) => at.leaf,
        (false, true) => at.card,
        (false, false) => at.card + at.leaf + BETWEEN * at.scale,
    };
    // Room round them for the crest over the frame, and for the light round a part.
    let want = (
        px(at.right - BETWEEN / 2.0),
        px(whole + BETWEEN + FROM_EDGE),
    );
    if (spot.right, spot.width) != want {
        (spot.right, spot.width) = want;
    }
    if spot.display != Display::Flex {
        spot.display = Display::Flex;
    }

    // What they say.
    let anew = moved
        || drawn.card.is_none()
        || watch.is_changed()
        || board.is_changed()
        || reading.is_changed()
        || appearances.is_changed()
        || library.as_ref().is_some_and(|l| l.is_changed());
    if !anew {
        for (_, panel, _, mut slide) in &mut panels {
            let out = match panel {
                Panel::Card => !alone,
                Panel::Leaf => drawn.leaf.is_some() && reading.place().is_some(),
            };
            if slide.out != out {
                slide.out = out;
            }
        }
        return;
    }
    let book = look
        .card
        .codex
        .as_ref()
        .and_then(|file| library.as_ref()?.of(&table.info.id, file));
    let reader = Reader {
        table,
        shown,
        book: book.map(|b| &**b),
        look,
        appearances: &appearances,
    };
    let card = reader.card(plaque);
    let page = reading
        .place()
        .and_then(|place| reader.page(plaque.seat, place, &reading.unfolded));
    if page.is_none() && reading.place().is_some() {
        // The book has that page no more, for this seat.
        reading.shut();
    }
    let restyled = moved || drawn.look.as_ref() != Some(look);
    let server = server.as_deref();
    let mut load = |file: &str| pictures.get(server, file);
    let mut pen = Pen {
        s: at.scale,
        fonts: &fonts,
        look,
        paint: plaque.paint,
        emblem: look.emblems.get(&card.color),
        load: &mut load,
    };
    let scrolled = |panel: Panel| {
        scrolls
            .iter()
            .find(|(s, _)| s.0 == panel)
            .map_or(0.0, |(_, at)| at.y)
    };
    for (entity, panel, mut node, mut slide) in &mut panels {
        let (wide, right, out) = match panel {
            Panel::Card => (at.card, BETWEEN / 2.0, !alone),
            // Alone, in the card's place.
            Panel::Leaf if at.over || alone => (at.leaf, BETWEEN / 2.0, page.is_some()),
            Panel::Leaf => (
                at.leaf,
                BETWEEN / 2.0 + at.card + BETWEEN * at.scale,
                page.is_some(),
            ),
        };
        pen.s = match panel {
            Panel::Card => at.scale,
            Panel::Leaf => at.leaf_scale,
        };
        let want = (px(wide), px(at.height), px(at.top), px(right));
        if (node.width, node.height, node.top, node.right) != want {
            (node.width, node.height, node.top, node.right) = want;
            node.padding = UiRect {
                bottom: px(FOOT * pen.s),
                ..UiRect::axes(px(GUTTER * pen.s), px(PAD * pen.s))
            };
        }
        if moved && *panel == Panel::Leaf {
            // Under the card, from where it slides out; over it where there is no room beside it.
            let z = ZIndex(i32::from(at.over));
            commands.entity(entity).insert(z);
        }
        slide.way = wide + right;
        if slide.out != out {
            slide.out = out;
            if out && slide.at <= 0.0 {
                node.display = Display::Flex;
            }
        }
        if out && node.display != Display::Flex {
            node.display = Display::Flex;
        }
        match panel {
            Panel::Card => {
                if !restyled && drawn.card.as_ref() == Some(&card) {
                    continue;
                }
                // The same card keeps where it was scrolled to; another's begins at its top.
                let same = drawn.card.as_ref().is_some_and(|c| c.seat == card.seat);
                let from = if same { scrolled(Panel::Card) } else { 0.0 };
                let mut root = commands.entity(entity);
                root.despawn_related::<Children>();
                framed(&mut root, &mut pen);
                let settles = (drawn.card.is_some() && !same).then_some(0.0);
                root.with_children(|p| draw_card(p, &mut pen, &card, plaque, from, settles));
            }
            Panel::Leaf => {
                let Some(page) = &page else {
                    continue;
                };
                let deep = reading.deep();
                let had = drawn.leaf.as_ref();
                if !restyled && had.is_some_and(|(p, d)| p == page && *d == deep) {
                    continue;
                }
                let same = had.is_some_and(|(p, _)| p.place == page.place);
                // A page gone back to is where it was left.
                let from = if same {
                    scrolled(Panel::Leaf)
                } else {
                    reading.scrolled()
                };
                let mut root = commands.entity(entity);
                root.despawn_related::<Children>();
                framed(&mut root, &mut pen);
                let settles = (slide.at > 0.0 && !same).then_some(18.0);
                root.with_children(|p| draw_leaf(p, &mut pen, page, deep, at.over, from, settles));
            }
        }
    }
    drawn.card = Some(card);
    // A leaf sliding back keeps its page until it is away.
    if let Some(page) = page {
        drawn.leaf = Some((page, reading.deep()));
    }
    if restyled {
        drawn.look = Some(look.clone());
    }
    drawn.stands = at;
    drawn.alone = alone;
}

/// A click on a part of the card or the leaf.
fn go(
    activate: On<Activate>,
    parts: Query<&Go>,
    scrolls: Query<(&Scrolled, &ScrollPosition)>,
    mut reading: ResMut<Reading>,
    mut cards: ResMut<SeatCards>,
) {
    let Ok(go) = parts.get(activate.entity) else {
        return;
    };
    match go {
        Go::Open(place) => reading.open(place.clone()),
        Go::On(place) => {
            let at = scrolls
                .iter()
                .find(|(s, _)| s.0 == Panel::Leaf)
                .map_or(0.0, |(_, at)| at.y);
            reading.on(place.clone(), at);
        }
        Go::Fold(key) => reading.fold(key),
        Go::Back => reading.back(),
        Go::Shut => reading.shut(),
        Go::Close => cards.close(),
    }
}

/// The page a book names `page` for seat `seat`: every ruling (`rulings`), a section of its
/// folio set apart, or an entry, its folio's own or a common one.
pub(crate) fn place_named(book: &Codex, shown: &Position, seat: u32, page: &str) -> Option<Place> {
    if page == "rulings" {
        return Some(Place::Rulings);
    }
    let (folio, f) = book.folio_of(shown, seat)?;
    let section = f.sections.iter().find(|s| s.apart && s.id == page);
    section
        .map(|s| Place::Section(s.id.clone()))
        .or_else(|| book.entry(folio, page).map(|(id, _)| Place::Entry(id)))
}

/// A page of the book shown alone, with no card beside it, read as seat `seat`'s (a click on
/// the status board's line); the same page asked for again is put away.
pub(crate) fn read_alone(
    cards: &mut SeatCards,
    reading: &mut Reading,
    room: &str,
    seat: u32,
    place: Place,
) {
    if cards.alone() && cards.open_in(room).is_some() && reading.place() == Some(&place) {
        cards.close();
        reading.shut();
        return;
    }
    cards.open_alone(room, seat);
    reading.of(room, seat);
    reading.trail = vec![(place, 0.0)];
}

/// `--card`: whose card is opened at the start, and the page beside it, by its entry's id.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct OpenAtStart(pub Option<(u32, Option<String>)>);

/// Opens the card `--card` names once the game is there, and its page once the book is. It opens
/// the card once: one closed before its page comes stays closed.
fn open_at_start(
    mut start: ResMut<OpenAtStart>,
    mut opened: Local<bool>,
    watch: Res<WatchStatus>,
    board: Res<Board>,
    library: Option<Res<Library>>,
    mut cards: ResMut<SeatCards>,
    mut reading: ResMut<Reading>,
) {
    let Some((seat, page)) = &start.0 else {
        return;
    };
    let (Some(table), Some(look), Some(shown)) = (&watch.table, &board.look, watch.shown()) else {
        return;
    };
    let seat = *seat;
    if cards.open_in(&table.room_code) != Some(seat) {
        if *opened {
            start.0 = None;
            return;
        }
        cards.toggle(&table.room_code, seat);
        reading.of(&table.room_code, seat);
    }
    *opened = true;
    if let Some(page) = page {
        let Some(file) = &look.card.codex else {
            start.0 = None;
            return;
        };
        // Waits for the book: one that never comes leaves the card alone.
        let Some(book) = library.as_ref().and_then(|l| l.of(&table.info.id, file)) else {
            return;
        };
        match place_named(book, shown, seat, page) {
            Some(place) => reading.open(place),
            None => warn!("--card: no page {page} in the book"),
        }
    }
    start.0 = None;
}

// ---------------------------------------------------------------------------------------------
// Motion.

/// The card slides out from under the board and the leaf from under the card, and back; one that
/// is away is hidden, with nothing in it.
fn slide(
    mut commands: Commands,
    time: Res<Time>,
    mut panels: Query<(Entity, &Panel, &mut Slide, &mut Node, &mut UiTransform), Without<CardSpot>>,
    mut spot: Query<&mut Node, With<CardSpot>>,
    mut drawn: ResMut<Drawn>,
) {
    let mut away = true;
    for (entity, panel, mut slide, mut node, mut transform) in &mut panels {
        let to = if slide.out { 1.0 } else { 0.0 };
        if slide.at != to {
            let step = time.delta_secs() / SLIDE;
            slide.at = if slide.out {
                (slide.at + step).min(1.0)
            } else {
                (slide.at - step).max(0.0)
            };
        }
        let x = px((1.0 - ease_out(slide.at)) * slide.way);
        if transform.translation.x != x {
            transform.translation.x = x;
        }
        if !slide.out && slide.at <= 0.0 {
            if node.display != Display::None {
                node.display = Display::None;
                commands.entity(entity).despawn_related::<Children>();
                match panel {
                    Panel::Card => drawn.card = None,
                    Panel::Leaf => drawn.leaf = None,
                }
            }
        } else {
            away = false;
        }
    }
    if away
        && let Ok(mut spot) = spot.single_mut()
        && spot.display != Display::None
    {
        spot.display = Display::None;
    }
}

/// New contents settle into place as their veil fades.
fn settle(
    mut commands: Commands,
    time: Res<Time>,
    board: Res<Board>,
    mut contents: Query<(Entity, &mut Settling, &mut UiTransform)>,
    mut veils: Query<(Entity, &mut Veil, &mut BackgroundColor)>,
) {
    for (entity, mut settling, mut transform) in &mut contents {
        settling.t += time.delta_secs() / SETTLE;
        let left = 1.0 - ease_out(settling.t);
        transform.translation.x = px(settling.from * board.fit.scale * left);
        if settling.t >= 1.0 {
            commands.entity(entity).remove::<Settling>();
        }
    }
    for (entity, mut veil, mut color) in &mut veils {
        veil.0 += time.delta_secs() / SETTLE;
        color.0 = VEIL.with_alpha(0.9 * (1.0 - ease_out(veil.0)));
        if veil.0 >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// What the veil is: the ground of the board's frame.
const VEIL: Color = Color::srgb(0.055, 0.052, 0.068);

type Lifted = (
    &'static mut Lift,
    &'static Hovered,
    Has<Pressed>,
    &'static mut UiTransform,
    Option<&'static Children>,
);

/// A part under the pointer rises and is lighter, and one pressed goes down.
fn lift(
    time: Res<Time>,
    drawn: Res<Drawn>,
    mut parts: Query<Lifted>,
    mut sheens: Query<&mut BackgroundColor, With<Sheen>>,
) {
    let s = drawn.stands.scale;
    for (mut lift, hovered, pressed, mut transform, children) in &mut parts {
        let to = if hovered.get() { 1.0 } else { 0.0 };
        if lift.now != to {
            let step = time.delta_secs() / RISE;
            lift.now = if to > lift.now {
                (lift.now + step).min(1.0)
            } else {
                (lift.now - step).max(0.0)
            };
            let light = SHEEN * lift.now;
            for child in children.into_iter().flat_map(|c| c.iter()) {
                if let Ok(mut sheen) = sheens.get_mut(child) {
                    sheen.0 = Color::WHITE.with_alpha(light);
                }
            }
        }
        let down = if pressed { 1.5 } else { 0.0 };
        let y = px((down - lift.up * ease_out(lift.now)) * s);
        if transform.translation.y != y {
            transform.translation.y = y;
        }
    }
}

/// How much lighter a part under the pointer is: the interface is blended in linear light, where
/// a little white goes a long way.
const SHEEN: f32 = 0.014;

/// Each part's picture as it stands: under the pointer, its page shown, or neither.
fn faces(
    reading: Res<Reading>,
    parts: Query<(&Hovered, &Go)>,
    mut faces: Query<(&Face, &ChildOf, &mut ImageNode)>,
) {
    for (face, parent, mut image) in &mut faces {
        let Ok((hovered, go)) = parts.get(parent.parent()) else {
            continue;
        };
        let chosen = matches!(go, Go::Open(place) if reading.place() == Some(place));
        let want = match (chosen, hovered.get()) {
            (true, _) => face.chosen.as_ref().or(face.hover.as_ref()),
            (false, true) => face.hover.as_ref(),
            (false, false) => None,
        }
        .unwrap_or(&face.rest);
        if image.image != *want {
            image.image = want.clone();
        }
    }
}

/// The bar beside what scrolls shows only where it can, and the shade at its foot only while
/// there is more below.
fn bars(
    areas: Query<(&Scrolled, &ComputedNode, &ScrollPosition)>,
    mut marks: Query<(&More, &mut Visibility)>,
) {
    for (more, mut visibility) in &mut marks {
        let (More::Bar(panel) | More::Below(panel)) = *more;
        let shows = areas
            .iter()
            .find(|(scrolled, ..)| scrolled.0 == panel)
            .is_some_and(|(_, node, at)| {
                let size = (node.content_size() - node.size()) * node.inverse_scale_factor;
                match more {
                    More::Bar(_) => size.y > 1.0,
                    More::Below(_) => size.y - at.y > 1.0,
                }
            });
        let want = if shows {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
}

/// Cuts a bar's thumb off where its bar is cut off. Bevy (0.20) lays a thumb out by itself, with
/// no `Node` of its own, and passes it over as it works out what cuts each node off: as the card
/// slid out from under the board, its thumb was drawn whole over the board.
fn clip_thumbs(
    mut commands: Commands,
    bars: Query<Option<&CalculatedClip>, With<Scrollbar>>,
    thumbs: Query<(Entity, &ChildOf, Option<&CalculatedClip>), With<ScrollbarThumb>>,
) {
    for (thumb, bar, has) in &thumbs {
        let Ok(want) = bars.get(bar.parent()) else {
            continue;
        };
        if has == want {
            continue;
        }
        match want {
            Some(clip) => commands.entity(thumb).insert(clip.clone()),
            None => commands.entity(thumb).remove::<CalculatedClip>(),
        };
    }
}

/// The light runs round the part of the card whose page is shown.
fn ring(
    mut commands: Commands,
    reading: Res<Reading>,
    drawn: Res<Drawn>,
    mut lights: Option<ResMut<Assets<RunningLight>>>,
    parts: Query<(Entity, &Go)>,
    rings: Query<(Entity, &ChildOf), With<ChosenLight>>,
) {
    let chosen = reading.place().and_then(|place| {
        parts
            .iter()
            .find(|(_, go)| matches!(go, Go::Open(to) if to == place))
            .map(|(part, _)| part)
    });
    let mut lit = false;
    for (ring, parent) in &rings {
        if Some(parent.parent()) == chosen {
            lit = true;
        } else {
            commands.entity(ring).despawn();
        }
    }
    let (Some(part), Some(lights), Some(card)) = (chosen, lights.as_mut(), &drawn.card) else {
        return;
    };
    if lit {
        return;
    }
    let s = drawn.stands.scale;
    let light = lights.add(RunningLight {
        light: light_uniform(card.paint, s, false, 1.0),
    });
    let out = px(-LIGHT_OUT * s);
    commands.entity(part).with_child((
        ChosenLight,
        Node {
            position_type: PositionType::Absolute,
            left: out,
            right: out,
            top: out,
            bottom: out,
            ..default()
        },
        MaterialNode(light),
        Pickable::IGNORE,
    ));
}

// ---------------------------------------------------------------------------------------------
// Drawing.

/// What the card is drawn with: its scale, its lettering, its look, the seat's paint and
/// emblem, and the look's pictures by file.
struct Pen<'a> {
    s: f32,
    fonts: &'a UiFonts,
    look: &'a StatusLook,
    paint: Color,
    emblem: Option<&'a String>,
    load: &'a mut dyn FnMut(&str) -> Handle<Image>,
}

impl Pen<'_> {
    fn px(&self, v: f32) -> Val {
        px(v * self.s)
    }

    /// The board's lettering, the interface's type, and the same heavier.
    fn face(&self, size: f32) -> TextFont {
        match self.look.face {
            Lettered::Serif => self.fonts.serif(size * self.s),
            Lettered::Sans => self.fonts.semibold(size * self.s),
        }
    }

    fn sans(&self, size: f32) -> TextFont {
        self.fonts.regular(size * self.s)
    }

    fn bold(&self, size: f32) -> TextFont {
        self.fonts.semibold(size * self.s)
    }

    fn picture(&mut self, file: &Option<String>) -> Option<Handle<Image>> {
        file.as_deref().map(&mut *self.load)
    }

    fn shadow(&self) -> TextShadow {
        TextShadow {
            offset: Vec2::splat(1.2 * self.s),
            color: INK,
        }
    }

    /// A node that fills the one it is in.
    fn fill(&self) -> Node {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            ..default()
        }
    }
}

/// Room that grows with its row, and whose words wrap in it.
fn grows() -> Node {
    Node {
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        ..default()
    }
}

/// The frame round a panel: the board's.
fn framed(root: &mut EntityCommands, pen: &mut Pen) {
    root.insert(Raised::Sheet);
    match pen.picture(&pen.look.frame) {
        Some(image) => {
            root.insert((
                sliced(image, pen.look.frame_cut, pen.s, Color::WHITE),
                BackgroundColor(Color::NONE),
            ));
        }
        None => {
            let round = BorderRadius::all(pen.px(12.0));
            root.remove::<ImageNode>();
            root.insert(BackgroundColor(colors::PANEL));
            root.entry::<Node>()
                .and_modify(move |mut n| n.border_radius = round);
        }
    }
}

/// Puts a picture of the look's behind a node, cut in nine, or a plain dark plate.
fn plated(node: &mut EntityCommands, pen: &mut Pen, file: &Option<String>, cut: [f32; 4]) {
    node.insert(Raised::Plate);
    match pen.picture(file) {
        Some(image) => {
            node.insert(sliced(image, cut, pen.s, Color::WHITE));
        }
        None => {
            let round = BorderRadius::all(pen.px(7.0));
            node.insert((BackgroundColor(PLAIN_PLAQUE), BorderColor::all(PLAIN_EDGE)));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = round;
            });
        }
    }
}

/// The card of words beside the pointer, on the look's plate while a board with one shows.
fn letter_words(
    board: Res<Board>,
    server: Option<Res<AssetServer>>,
    mut plate: ResMut<WordsPlate>,
    mut pictures: ResMut<Pictures>,
) {
    if !board.is_changed() {
        return;
    }
    let of = |look: &StatusLook| {
        let file = look.card.plate.as_ref()?;
        Some(Plate {
            image: pictures.get(server.as_deref(), file),
            cut: look.card.plate_cut,
        })
    };
    let want = WordsPlate(board.look.as_ref().and_then(of));
    plate.set_if_neq(want);
}

/// Puts a slip of the look's behind a line that may be clicked, cut in nine: lit for a thing that
/// is done. Plain, a faint ground.
fn slipped(node: &mut EntityCommands, pen: &mut Pen, done: bool) {
    node.insert(Raised::Slip);
    let card = &pen.look.card;
    let file = match &card.row_done {
        Some(_) if done => &card.row_done,
        _ => &card.row,
    };
    match pen.picture(file) {
        Some(image) => {
            node.insert(sliced(image, card.row_cut, pen.s, Color::WHITE));
        }
        None => {
            let round = BorderRadius::all(pen.px(6.0));
            node.insert(BackgroundColor(if done {
                pen.paint.with_alpha(0.13)
            } else {
                Color::srgba(1.0, 1.0, 1.0, 0.02)
            }));
            node.entry::<Node>()
                .and_modify(move |mut n| n.border_radius = round);
        }
    }
}

/// A wash of a paint over a plate, from its left, under what lies on it.
fn washed(node: &mut EntityCommands, pen: &Pen, paint: Color, strength: f32) {
    let inset = pen.px(3.5);
    node.with_child((
        Node {
            position_type: PositionType::Absolute,
            left: inset,
            right: inset,
            top: inset,
            bottom: inset,
            border_radius: BorderRadius::all(pen.px(5.0)),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::auto(paint.with_alpha(strength)),
            ColorStop::percent(paint.with_alpha(0.0), 72.0),
        ])),
        Pickable::IGNORE,
    ));
}

/// Words as they are read: wrapped in the room they have.
fn words(p: &mut ChildSpawnerCommands, font: TextFont, color: Color, text: &str) {
    p.spawn((
        Text::new(text),
        font,
        TextColor(color),
        LineHeight::RelativeToFont(1.28),
        Pickable::IGNORE,
    ));
}

/// A name in the board's lettering.
fn name(p: &mut ChildSpawnerCommands, pen: &Pen, size: f32, color: Color, text: &str) {
    p.spawn((
        Text::new(text),
        pen.face(size),
        TextColor(color),
        LineHeight::RelativeToFont(1.1),
        pen.shadow(),
        Pickable::IGNORE,
    ));
}

/// A clickable part: what it does, and how far it rises.
fn clicked(node: &mut EntityCommands, go: Option<Go>, up: f32) {
    if let Some(go) = go {
        node.insert((
            go,
            Button,
            Hovered::default(),
            Lift { up, now: 0.0 },
            UiTransform::default(),
            observe(self::go),
        ));
        // Under the pointer it is a little lighter, as what is round it is.
        node.with_child((
            Sheen,
            Node {
                position_type: PositionType::Absolute,
                left: px(2),
                right: px(2),
                top: px(2),
                bottom: px(2),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
        ));
    }
}

/// The scrolled part of a panel, `from` down it, with a thin bar beside it and a shade at its
/// foot; `settles`, newly come from this far to the right.
fn scrolls(
    p: &mut ChildSpawnerCommands,
    pen: &mut Pen,
    panel: Panel,
    from: f32,
    settles: Option<f32>,
    contents: impl FnOnce(&mut ChildSpawnerCommands, &mut Pen),
) {
    let s = pen.s;
    let mut area = p.spawn((
        Scrolled(panel),
        ScrollArea,
        ScrollPosition(Vec2::new(0.0, from)),
        UiTransform::default(),
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            min_height: px(0),
            overflow: Overflow::scroll_y(),
            padding: UiRect::axes(px((IN - GUTTER) * s), px(ENDS * s)),
            row_gap: px(match panel {
                Panel::Card => 7.5,
                Panel::Leaf => 11.0,
            } * s),
            ..default()
        },
    ));
    if let Some(from) = settles {
        area.insert(Settling { t: 0.0, from });
    }
    area.with_children(|c| contents(c, pen));
    let target = area.id();
    p.spawn((
        More::Below(panel),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: px(GUTTER * s),
            right: px(GUTTER * s),
            bottom: px(FOOT * s),
            height: px(30.0 * s),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_top(vec![
            ColorStop::auto(VEIL),
            ColorStop::auto(VEIL.with_alpha(0.0)),
        ])),
        Pickable::IGNORE,
    ));
    // Beside what scrolls, below the bar or the heading over it.
    let over = match panel {
        Panel::Card => HEAD + 3.0,
        Panel::Leaf => PRESS + 16.0,
    };
    p.spawn((
        More::Bar(panel),
        Visibility::Hidden,
        Scrollbar::new(target, ControlOrientation::Vertical, 28.0 * s),
        Node {
            position_type: PositionType::Absolute,
            right: px(BAR_IN * s),
            top: px((PAD + over + ENDS) * s),
            bottom: px((FOOT + ENDS) * s),
            width: px(BAR * s),
            border_radius: BorderRadius::all(px(BAR / 2.0 * s)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        children![(
            ScrollbarThumb {
                border_radius: BorderRadius::all(px(BAR / 2.0 * s)),
                ..default()
            },
            BackgroundColor(GOLD.mix(&Color::BLACK, 0.35)),
        )],
    ));
    if settles.is_some() {
        p.spawn((
            Veil(0.0),
            Node {
                position_type: PositionType::Absolute,
                left: px(GUTTER * s),
                right: px(GUTTER * s),
                top: px(PAD * s),
                bottom: px(PAD * s),
                ..default()
            },
            BackgroundColor(VEIL.with_alpha(0.9)),
            Pickable::IGNORE,
        ));
    }
}

/// A part's title: its words, the look's line after them, and how many of it are done.
fn title(p: &mut ChildSpawnerCommands, pen: &mut Pen, text: &str, tally: Option<(u32, u32)>) {
    let s = pen.s;
    let rule = pen.picture(&pen.look.card.rule);
    let figure = pen.face(PART_TYPE);
    let lettered = pen.face(PART_TYPE);
    let shadow = pen.shadow();
    let mut row = p.spawn((
        Node {
            height: px(TITLE * s),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(9.0 * s),
            ..default()
        },
        Pickable::IGNORE,
    ));
    if !text.is_empty() {
        // Between two rows of plates it is seen over the nearer from below too.
        row.insert(Raised::Slip);
    }
    row.with_children(|row| {
        // A part with no title is set off by its rule alone.
        if !text.is_empty() {
            row.spawn((
                Text::new(text.to_uppercase()),
                lettered,
                TextColor(GOLD),
                TextLayout::no_wrap(),
                LetterSpacing::Px(0.9 * s),
                shadow,
                Pickable::IGNORE,
            ));
        }
        let line = Node {
            height: px(if rule.is_some() { RULE * s } else { 1.0 }),
            ..grows()
        };
        match rule {
            Some(image) => {
                // Its ends, as long as it is tall, keep their shape.
                let cut = [2.0 * RULE, 0.0, 2.0 * RULE, 0.0];
                row.spawn((line, sliced(image, cut, s, Color::WHITE), Pickable::IGNORE));
            }
            None => {
                row.spawn((
                    line,
                    BackgroundColor(GOLD.with_alpha(0.25)),
                    Pickable::IGNORE,
                ));
            }
        }
        if let Some((n, of)) = tally {
            row.spawn((
                Text::new(format!("{n} / {of}")),
                figure,
                TextColor(BONE),
                TextLayout::no_wrap(),
                shadow,
                Pickable::IGNORE,
            ));
        }
    });
}

/// When an ability may be used, on a ribbon.
fn ribbon(p: &mut ChildSpawnerCommands, pen: &Pen, timing: &str) {
    if timing.is_empty() {
        return;
    }
    p.spawn((
        Node {
            padding: UiRect::axes(pen.px(7.0), pen.px(1.5)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(pen.px(9.0)),
            flex_shrink: 0.0,
            align_self: AlignSelf::FlexStart,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)),
        BorderColor::all(GOLD.with_alpha(0.35)),
        children![(
            Text::new(timing),
            pen.bold(FINE_TYPE - 0.5),
            TextColor(GOLD),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        )],
    ));
}

/// A picture beside a name, `size` square: an emblem as it is, a portrait cropped round with a
/// ring in the paint.
fn pictured(p: &mut ChildSpawnerCommands, pen: &mut Pen, picture: &Picture, size: f32, dim: bool) {
    let image = (pen.load)(picture.file());
    let light = if dim {
        Color::srgb(0.5, 0.49, 0.47)
    } else {
        Color::WHITE
    };
    let mut node = p.spawn((
        Node {
            width: pen.px(size),
            height: pen.px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(image).with_color(light),
        Pickable::IGNORE,
    ));
    if matches!(picture, Picture::Portrait(_)) {
        let round = BorderRadius::all(pen.px(size / 2.0));
        let edge = pen.px(1.5);
        node.insert(BorderColor::all(
            made_light_color(pen.paint).with_alpha(if dim { 0.35 } else { 0.9 }),
        ));
        node.entry::<Node>().and_modify(move |mut n| {
            n.border_radius = round;
            n.border = UiRect::all(edge);
        });
    }
}

/// A square portrait in room that is wider than it is tall, or the other way: it fills the
/// room, what is over cut off, more of it at the foot than at the head.
fn cropped(
    p: &mut ChildSpawnerCommands,
    image: Handle<Image>,
    mut node: Node,
    size: Vec2,
    light: Color,
) {
    let side = size.x.max(size.y);
    node.width = px(size.x);
    node.height = px(size.y);
    node.overflow = Overflow::clip();
    p.spawn((node, Pickable::IGNORE)).with_child((
        Node {
            position_type: PositionType::Absolute,
            left: px((size.x - side) / 2.0),
            top: px((size.y - side) * 0.3),
            width: px(side),
            height: px(side),
            ..default()
        },
        ImageNode::new(image).with_color(light),
        Pickable::IGNORE,
    ));
}

// --- the card ----------------------------------------------------------------------------------

fn draw_card(
    p: &mut ChildSpawnerCommands,
    pen: &mut Pen,
    card: &Card,
    plaque: &Plaque,
    from: f32,
    settles: Option<f32>,
) {
    let s = pen.s;
    if let Some(crest) = pen.picture(&pen.look.crest) {
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(-CREST_OUT * s),
                height: px(CREST * s),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
            children![(
                Node {
                    height: px(CREST * s),
                    ..default()
                },
                ImageNode::new(crest),
                Pickable::IGNORE,
            )],
        ));
    }
    heading(p, pen, card, plaque);
    scrolls(p, pen, Panel::Card, from, settles, |c, pen| {
        for part in &card.parts {
            c.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    row_gap: pen.px(4.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| draw_part(c, pen, part));
        }
    });
}

/// The card's heading: the seat's medallion, its name, who plays it and a line about it, over
/// the look's picture in the seat's paint, its emblem large and faint behind.
fn heading(p: &mut ChildSpawnerCommands, pen: &mut Pen, card: &Card, plaque: &Plaque) {
    let s = pen.s;
    let look = &pen.look;
    let (head, paint) = (look.card.head.clone(), look.card.head_paint.clone());
    let (head, paint) = (pen.picture(&head), pen.picture(&paint));
    let emblem = pen.emblem.map(|file| (pen.load)(file));
    let parts = PlaqueParts {
        ring: None,
        plaque: None,
        plaque_paint: None,
        medallion: pen.picture(&pen.look.medallion),
        medallion_glow: pen.picture(&pen.look.medallion_glow),
        first_mark: None,
        emblem: emblem.clone(),
    };
    let close = pen.picture(&pen.look.card.close);
    p.spawn((
        Node {
            height: px(HEAD * s),
            margin: UiRect {
                left: px((IN - GUTTER) * s),
                right: px((IN - GUTTER) * s),
                bottom: px(3.0 * s),
                ..default()
            },
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(16.0 * s),
            padding: UiRect::horizontal(px(16.0 * s)),
            border_radius: BorderRadius::all(px(6.0 * s)),
            overflow: Overflow::clip(),
            ..default()
        },
        Raised::Plate,
        Pickable::IGNORE,
    ))
    .with_children(|h| {
        if let Some(image) = head {
            h.spawn((
                pen.fill(),
                ImageNode::new(image).with_mode(NodeImageMode::Stretch),
                Pickable::IGNORE,
            ));
        }
        match paint {
            Some(image) => {
                h.spawn((
                    pen.fill(),
                    ImageNode::new(image)
                        .with_mode(NodeImageMode::Stretch)
                        .with_color(card.paint),
                    Pickable::IGNORE,
                ));
            }
            None => {
                h.spawn((
                    pen.fill(),
                    BackgroundGradient::from(LinearGradient::to_right(vec![
                        ColorStop::auto(card.paint.with_alpha(0.35)),
                        ColorStop::auto(card.paint.with_alpha(0.04)),
                    ])),
                    Pickable::IGNORE,
                ));
            }
        }
        if let Some(image) = emblem {
            let size = HEAD_EMBLEM_SIZE;
            h.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px((HEAD_EMBLEM - size / 2.0) * s),
                    top: px((HEAD - size) / 2.0 * s),
                    width: px(size * s),
                    height: px(size * s),
                    ..default()
                },
                ImageNode::new(image).with_color(made_light_color(card.paint).with_alpha(0.13)),
                Pickable::IGNORE,
            ));
        }
        medallion_node(h, plaque, &parts, 78.0 * s, s);
        h.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2.0 * s),
                ..grows()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            c.spawn((
                Text::new(card.title.to_uppercase()),
                pen.face(TITLE_TYPE),
                TextColor(BONE),
                TextLayout::no_wrap(),
                LineHeight::RelativeToFont(1.0),
                LetterSpacing::Px(0.8 * s),
                TextShadow {
                    offset: Vec2::splat(2.0 * s),
                    color: INK,
                },
                Pickable::IGNORE,
            ));
            c.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(7.0 * s),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|line| {
                line.spawn((
                    Text::new(card.player.as_deref().unwrap_or("open")),
                    pen.bold(READ_TYPE),
                    TextColor(if card.player.is_some() { BODY } else { QUIET }),
                    TextLayout::no_wrap(),
                    pen.shadow(),
                    Pickable::IGNORE,
                ));
            });
            if !card.words.is_empty() {
                c.spawn((
                    Text::new(&card.words),
                    pen.sans(12.5),
                    TextColor(BODY),
                    LineHeight::RelativeToFont(1.2),
                    pen.shadow(),
                    Node {
                        max_width: px(HEAD_WORDS * s),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
        });
    });
    // Over the heading, clear of the picture's cut.
    p.spawn(Node {
        position_type: PositionType::Absolute,
        right: px((IN + 14.0) * s),
        top: px((PAD + 13.0) * s),
        ..default()
    })
    .with_children(|c| {
        press(c, s, close, "\u{d7}", pen.fonts, None).insert((Go::Close, observe(go)));
    });
}

fn draw_part(c: &mut ChildSpawnerCommands, pen: &mut Pen, part: &Part) {
    // An ability says what it is on its own plate; everything else has its title over it.
    if !matches!(part.body, Body::Rules(_)) {
        title(c, pen, &part.title, part.tally);
    }
    let room = CARD - 2.0 * IN;
    match &part.body {
        Body::Rules(all) => {
            for rule in all {
                draw_rule(c, pen, rule, &part.title);
            }
        }
        Body::Pieces(all) => {
            let gap = 10.0;
            let (n, wide) = columns(all.len(), room, gap, 84.0, 136.0);
            for row in all.chunks(n) {
                rowed(c, pen, gap).with_children(|r| {
                    for tile in row {
                        draw_tile(r, pen, tile, Vec2::new(wide, TILE));
                    }
                });
            }
        }
        Body::Books(all) => {
            // As many to a row as fit, then the rest: what it took up beside its own lies under
            // them.
            let gap = 9.0;
            let fits = ((room + gap) / (78.0 + gap)) as usize;
            let (n, wide) = columns(all.len().min(fits), room, gap, 78.0, COVER.x);
            // A row that is nearly full is spread over all of it.
            let spread = (room - wide * n as f32) / (n.max(2) - 1) as f32;
            let gap = if spread <= 1.8 * gap { spread } else { gap };
            for row in all.chunks(n) {
                rowed(c, pen, gap).with_children(|r| {
                    for cover in row {
                        draw_cover(r, pen, cover, wide / COVER.x);
                    }
                });
            }
        }
        Body::Tasks(all) => {
            let gap = 8.0;
            let wide = (room - gap) / 2.0;
            for row in all.chunks(2) {
                rowed(c, pen, gap).with_children(|r| {
                    for task in row {
                        draw_task(r, pen, task, wide);
                    }
                });
            }
        }
        Body::Held(all) => {
            let gap = 8.0;
            let wide = (room - gap) / 2.0;
            for row in all.chunks(2) {
                rowed(c, pen, gap).with_children(|r| {
                    for held in row {
                        draw_held(r, pen, held, wide);
                    }
                });
            }
        }
        Body::Links(all) => {
            let (rulings, topics): (Vec<&Link>, Vec<&Link>) =
                all.iter().partition(|link| link.to == Place::Rulings);
            if !topics.is_empty() {
                wraps(c, pen).with_children(|r| {
                    for link in topics {
                        draw_chip(r, pen, link);
                    }
                });
            }
            for link in rulings {
                draw_strap(c, pen, link);
            }
        }
        Body::Writs(all) => {
            for writ in all {
                draw_writ(c, pen, writ);
            }
        }
    }
}

/// Words written on the card as they are, on the look's parchment, and the picture that follows
/// them under their middle.
fn draw_writ(c: &mut ChildSpawnerCommands, pen: &mut Pen, writ: &Writ) {
    let look = pen.look;
    let [left, top, right, bottom] = look.card.page_inset.map(|v| pen.px(v));
    let ink = look.card.page_ink();
    let mut page = c.spawn(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Stretch,
        row_gap: pen.px(6.0),
        padding: UiRect {
            left,
            right,
            top,
            bottom,
        },
        flex_shrink: 0.0,
        ..default()
    });
    plated(&mut page, pen, &look.card.page, look.card.page_cut);
    let image = writ.picture.as_ref().map(|p| (pen.load)(p.file()));
    page.with_children(|p| {
        words(p, pen.bold(READ_TYPE + 0.5), ink, &writ.words);
        if let Some(image) = image {
            p.spawn((
                Node {
                    width: pen.px(WRIT_PICTURE),
                    height: pen.px(WRIT_PICTURE),
                    align_self: AlignSelf::Center,
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(image),
                Pickable::IGNORE,
            ));
        }
    });
}

/// A row of parts side by side.
fn rowed<'a>(c: &'a mut ChildSpawnerCommands, pen: &Pen, gap: f32) -> EntityCommands<'a> {
    c.spawn((
        Node {
            column_gap: pen.px(gap),
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    ))
}

/// Parts side by side, as many to a line as fit.
fn wraps<'a>(c: &'a mut ChildSpawnerCommands, pen: &Pen) -> EntityCommands<'a> {
    c.spawn((
        Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: pen.px(8.0),
            row_gap: pen.px(7.0),
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    ))
}

/// An ability on a plate: its picture, its name and when it works, and what it does.
fn draw_rule(c: &mut ChildSpawnerCommands, pen: &mut Pen, rule: &Rule, over: &str) {
    let look = pen.look;
    let mut node = c.spawn(Node {
        padding: UiRect::axes(pen.px(13.0), pen.px(6.0)),
        column_gap: pen.px(12.0),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    });
    plated(&mut node, pen, &look.card.plate, look.card.plate_cut);
    washed(&mut node, pen, pen.paint, 0.16);
    clicked(&mut node, rule.to.clone().map(Go::Open), 1.0);
    node.with_children(|n| {
        if let Some(picture) = &rule.picture {
            pictured(n, pen, picture, 50.0, false);
        }
        n.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: pen.px(3.0),
                ..grows()
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            text.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: pen.px(9.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|line| {
                name(line, pen, NAME_TYPE + 1.5, BONE, &rule.name);
                line.spawn((
                    Text::new(over),
                    pen.sans(FINE_TYPE),
                    TextColor(QUIET),
                    TextLayout::no_wrap(),
                    grows(),
                    Pickable::IGNORE,
                ));
                ribbon(line, pen, &rule.timing);
            });
            words(text, pen.sans(READ_TYPE - 0.5), BODY, &rule.words);
            if !rule.note.is_empty() {
                words(text, pen.bold(FINE_TYPE + 0.5), GOLD, &rule.note);
            }
        });
    });
}

/// A figure on its picture, `size` square: a cost on the look's coin, a strength beside its
/// icon; or on a plain disc.
fn figured(
    c: &mut ChildSpawnerCommands,
    pen: &mut Pen,
    file: &Option<String>,
    figure: &str,
    size: f32,
    node: Node,
) {
    let image = pen.picture(file);
    // A figure of three letters is smaller, to stay on its picture.
    let wide = figure.chars().count().max(1) as f32;
    let type_size = size
        * if wide <= 1.0 {
            0.62
        } else {
            (1.12 / wide).min(0.5)
        };
    let mut disc = c.spawn((
        Node {
            width: pen.px(size),
            height: pen.px(size),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..node
        },
        Raised::Boss,
        Pickable::IGNORE,
    ));
    match image {
        Some(image) => {
            disc.insert(ImageNode::new(image));
        }
        None => {
            let round = BorderRadius::all(pen.px(size / 2.0));
            disc.insert((
                BackgroundColor(Color::srgb(0.10, 0.09, 0.10)),
                BorderColor::all(GOLD.with_alpha(0.7)),
            ));
            disc.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1.5));
                n.border_radius = round;
            });
        }
    }
    disc.with_child((
        Text::new(figure),
        pen.face(type_size),
        TextColor(BONE),
        TextLayout::no_wrap(),
        pen.shadow(),
        Pickable::IGNORE,
    ));
}

/// How large a piece's tile is that is drawn elsewhere, at the card's own size: without its name, it ends with
/// the rule of the frame between that and the portrait.
pub const PIECE: Vec2 = Vec2::new(104.0, TILE - TILE_PLATE + 4.0);

/// A piece's tile for somewhere else (`moved_slate.rs`), `scale` times as large as on the card, without its name.
pub fn draw_piece(
    c: &mut ChildSpawnerCommands,
    (fonts, load): (&UiFonts, &mut Load),
    (look, paint): (&StatusLook, Color),
    (tile, scale): (&Tile, f32),
) {
    let mut pen = Pen {
        s: scale,
        fonts,
        look,
        paint,
        emblem: None,
        load,
    };
    let node = Node {
        width: pen.px(PIECE.x),
        height: pen.px(PIECE.y),
        overflow: Overflow::clip(),
        flex_shrink: 0.0,
        ..default()
    };
    c.spawn((node, Pickable::IGNORE))
        .with_children(|c| draw_tile(c, &mut pen, tile, Vec2::new(PIECE.x, TILE)));
}

/// A piece's tile: its portrait in the look's frame, what one costs and how strong it is on
/// the frame's corners, and under it its name and a pip for each of it.
fn draw_tile(c: &mut ChildSpawnerCommands, pen: &mut Pen, tile: &Tile, size: Vec2) {
    let s = pen.s;
    let look = pen.look;
    let mut node = c.spawn((
        Node {
            width: px(size.x * s),
            height: px(size.y * s),
            flex_shrink: 0.0,
            ..default()
        },
        Raised::Plate,
    ));
    let portrait = tile.portrait.as_deref().map(&mut *pen.load);
    let frames = [
        &look.card.tile,
        &look.card.tile_hover,
        &look.card.tile_chosen,
    ]
    .map(|f| pen.picture(f));
    let mist = pen.picture(&look.card.tile_paint);
    let light = made_light_color(pen.paint);
    let out = tile.pips.is_none_or(|p| p.out > 0);
    node.with_children(|n| {
        // The ground the portrait and its plate lie on.
        n.spawn((
            Node {
                border_radius: BorderRadius::all(px(6.0 * s)),
                ..pen.fill()
            },
            BackgroundColor(Color::srgb(0.07, 0.068, 0.08)),
            Pickable::IGNORE,
        ));
        if let Some(image) = portrait {
            let room = Vec2::new(size.x - 2.0 * TILE_IN, size.y - TILE_IN - TILE_PLATE);
            cropped(
                n,
                image,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(TILE_IN * s),
                    top: px(TILE_IN * s),
                    ..default()
                },
                room * s,
                // One that has none on the table is in the shade.
                if out {
                    Color::WHITE
                } else {
                    Color::srgb(0.62, 0.61, 0.60)
                },
            );
        }
        if let Some(image) = mist {
            n.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(TILE_IN * s),
                    right: px(TILE_IN * s),
                    top: px(TILE_IN * s),
                    bottom: px(TILE_PLATE * s),
                    ..default()
                },
                ImageNode::new(image)
                    .with_mode(NodeImageMode::Stretch)
                    .with_color(light.with_alpha(if out { 1.0 } else { 0.5 })),
                Pickable::IGNORE,
            ));
        }
        let [rest, hover, chosen] = frames;
        match rest {
            Some(rest) => {
                n.spawn((
                    pen.fill(),
                    sliced(rest.clone(), look.card.tile_cut, s, Color::WHITE),
                    Face {
                        rest,
                        hover,
                        chosen,
                    },
                    Pickable::IGNORE,
                ));
            }
            None => {
                n.spawn((
                    Node {
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6.0 * s)),
                        ..pen.fill()
                    },
                    BorderColor::all(PLAIN_EDGE),
                    Pickable::IGNORE,
                ));
            }
        }
        if !tile.captors.is_empty() {
            draw_captors(n, pen, &tile.captors, size.x - 2.0 * (TILE_IN + CAPTOR_IN));
        }
        // Its name, and its pips under it.
        let (type_size, lines) = tile_type(&tile.name, size.x - 2.0 * TILE_NAME);
        n.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(TILE_NAME * s),
                right: px(TILE_NAME * s),
                bottom: px(5.5 * s),
                height: px((TILE_PLATE - 9.0) * s),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceEvenly,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|plate| {
            plate.spawn((
                Text::new(&tile.name),
                pen.face(type_size),
                TextColor(BONE),
                TextLayout {
                    justify: Justify::Center,
                    linebreak: if lines > 1 {
                        LineBreak::WordBoundary
                    } else {
                        LineBreak::NoWrap
                    },
                },
                LineHeight::RelativeToFont(1.0),
                pen.shadow(),
                Pickable::IGNORE,
            ));
            if let Some(pips) = tile.pips {
                draw_pips(plate, pen, pips);
            }
        });
        if let Some(cost) = &tile.cost {
            figured(
                n,
                pen,
                &look.card.cost,
                cost,
                25.0,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(3.0 * s),
                    top: px(3.0 * s),
                    ..default()
                },
            );
        }
        if let Some(strength) = &tile.strength {
            figured(
                n,
                pen,
                &look.card.strength,
                strength,
                28.0,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(2.0 * s),
                    top: px(2.0 * s),
                    ..default()
                },
            );
        }
    });
    clicked(&mut node, tile.to.clone().map(Go::Open), 3.0);
}

/// How large the emblem of who holds a piece is on its tile, how far in from the portrait's
/// corner the first is, and how far from one to the next where there is room.
const CAPTOR: f32 = 23.0;
const CAPTOR_IN: f32 = 3.0;
const CAPTOR_STEP: f32 = CAPTOR + 2.0;

/// How far it is from each of `count` emblems in a row to the next, in room this wide: over each
/// other where they do not fit side by side.
fn captor_step(count: usize, room: f32) -> f32 {
    match count {
        0 | 1 => CAPTOR_STEP,
        _ => CAPTOR_STEP.min((room - CAPTOR) / (count - 1) as f32),
    }
}

/// Along the foot of a piece's portrait, an emblem for each of it that another seat holds: that
/// seat's, ringed in its paint.
fn draw_captors(c: &mut ChildSpawnerCommands, pen: &mut Pen, captors: &[Captor], room: f32) {
    let s = pen.s;
    let all: Vec<&Captor> = captors
        .iter()
        .flat_map(|by| std::iter::repeat_n(by, by.count as usize))
        .collect();
    let step = captor_step(all.len(), room);
    for (i, by) in all.into_iter().enumerate() {
        let light = made_light_color(by.paint);
        let image = by.emblem.as_deref().map(&mut *pen.load);
        c.spawn((
            Name::new("Captor"),
            Node {
                position_type: PositionType::Absolute,
                left: px((TILE_IN + CAPTOR_IN + step * i as f32) * s),
                bottom: px((TILE_PLATE + CAPTOR_IN) * s),
                width: px(CAPTOR * s),
                height: px(CAPTOR * s),
                border: UiRect::all(px(1.5 * s)),
                border_radius: BorderRadius::all(px(CAPTOR / 2.0 * s)),
                ..default()
            },
            BackgroundColor(if image.is_some() {
                Color::srgb(0.05, 0.048, 0.06)
            } else {
                by.paint
            }),
            BorderColor::all(light),
            BoxShadow::new(
                Color::srgba(0.0, 0.0, 0.0, 0.8),
                px(0),
                px(1.0 * s),
                px(0),
                px(2.0 * s),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|ring| {
            if let Some(image) = image {
                ring.spawn((
                    Node {
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    ImageNode::new(image),
                    Pickable::IGNORE,
                ));
            }
        });
    }
}

/// The type a tile's name is lettered in, in room this wide, and its lines: one while it can be
/// read so, else two, smaller, to leave the pips under it their room.
fn tile_type(name: &str, room: f32) -> (f32, u32) {
    let wide: f32 = name.chars().map(lettered).sum();
    let one = 0.985 * room / wide.max(0.1);
    if one >= 10.0 {
        (one.min(12.5), 1)
    } else {
        (10.5, 2)
    }
}

/// How wide a letter of the board's own type is, in ems, near enough.
fn lettered(letter: char) -> f32 {
    match letter {
        ' ' | '.' | ',' | ':' | '-' | '\'' | '\u{2019}' => 0.26,
        'i' | 'j' | 'l' => 0.31,
        'f' | 't' | 'I' | 'J' => 0.36,
        'c' | 'r' | 's' | 'z' => 0.45,
        'a' | 'e' | 'g' | 'o' | 'v' | 'y' | 'F' | 'S' => 0.53,
        'A' | 'D' | 'G' | 'K' | 'U' | 'X' => 0.66,
        'H' | 'N' | 'O' | 'Q' | 'w' => 0.72,
        'M' | 'W' | 'm' => 0.88,
        _ => 0.59,
    }
}

/// The most pips in a line: past it, figures.
const MOST_PIPS: u32 = 9;

/// A pip for each of a piece: lit in the paint for those out, a hollow red one for those
/// lost, dim for those left.
fn draw_pips(c: &mut ChildSpawnerCommands, pen: &Pen, pips: Pips) {
    let s = pen.s;
    if pips.all() > MOST_PIPS {
        c.spawn((
            Text::new(format!("{} of {}", pips.out, pips.all())),
            pen.bold(FINE_TYPE - 1.0),
            TextColor(PLAYER),
            Pickable::IGNORE,
        ));
        return;
    }
    spawn_pips(c, pips, made_light_color(pen.paint), s, MOST_PIPS as usize);
}

/// A row of pips, or as many as it takes with no more than `most` in each: `light` is the seat's
/// paint made light, and `s` the size of what they are on.
pub(crate) fn spawn_pips(
    c: &mut ChildSpawnerCommands,
    pips: Pips,
    light: Color,
    s: f32,
    most: usize,
) {
    let lost = (Color::srgb(0.25, 0.03, 0.03), Color::srgb(0.86, 0.27, 0.22));
    let left = (
        Color::srgb(0.11, 0.105, 0.12),
        Color::srgba(1.0, 1.0, 1.0, 0.22),
    );
    let of = |n: u32, ground: (Color, Color), glows: bool| {
        std::iter::repeat_n((ground, glows), n as usize)
    };
    let all: Vec<_> = of(pips.out, (light, light), true)
        .chain(of(pips.lost, lost, false))
        .chain(of(pips.left, left, false))
        .collect();
    // As even as they go.
    let rows = all.len().div_ceil(most.max(1)).max(1);
    for line in all.chunks(all.len().div_ceil(rows).max(1)) {
        c.spawn((
            Node {
                column_gap: px(3.5 * s),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for ((ground, edge), glows) in line {
                let mut node = row.spawn((
                    Node {
                        width: px(7.0 * s),
                        height: px(7.0 * s),
                        border: UiRect::all(px(1.0)),
                        border_radius: BorderRadius::all(px(3.5 * s)),
                        ..default()
                    },
                    BackgroundColor(*ground),
                    BorderColor::all(*edge),
                    Pickable::IGNORE,
                ));
                if *glows {
                    node.insert(BoxShadow::new(
                        light.with_alpha(0.55),
                        px(0),
                        px(0),
                        px(0),
                        px(2.5 * s),
                    ));
                }
            }
        });
    }
}

/// A book's cover, `k` times its size: bound shut until the seat has it, then open and lit in
/// its paint; its picture on it and its name under that.
fn draw_cover(c: &mut ChildSpawnerCommands, pen: &mut Pen, cover: &Cover, k: f32) {
    let mut node = covered(
        c,
        pen,
        cover.picture.as_ref(),
        &cover.name,
        cover.open,
        !cover.note.is_empty(),
        k,
    );
    clicked(&mut node, cover.to.clone().map(Go::Open), 3.0);
}

/// The cover itself; `marked`, with a mark at its corner that something is to be said of it now.
fn covered<'a>(
    c: &'a mut ChildSpawnerCommands,
    pen: &mut Pen,
    picture: Option<&Picture>,
    title: &str,
    open: bool,
    marked: bool,
    k: f32,
) -> EntityCommands<'a> {
    let s = pen.s * k;
    let look = pen.look;
    let light = made_light_color(pen.paint);
    let (bound, opened) = (&look.card.cover, &look.card.cover_open);
    let image = pen
        .picture(if open { opened } else { bound })
        .or_else(|| pen.picture(bound));
    let paint = if open {
        pen.picture(&look.card.cover_paint)
    } else {
        None
    };
    let mut node = c.spawn((
        Node {
            width: px(COVER.x * s),
            height: px(COVER.y * s),
            flex_shrink: 0.0,
            ..default()
        },
        Raised::Plate,
    ));
    match &image {
        Some(image) => {
            node.insert(ImageNode::new(image.clone()).with_mode(NodeImageMode::Stretch));
        }
        None => {
            let round = BorderRadius::all(px(5.0 * s));
            node.insert((
                BackgroundColor(if open {
                    pen.paint.mix(&Color::BLACK, 0.55)
                } else {
                    PLAIN_PLAQUE
                }),
                BorderColor::all(if open { light } else { PLAIN_EDGE }),
            ));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = round;
            });
        }
    }
    let file = picture.map(|p| (pen.load)(p.file()));
    let round = matches!(picture, Some(Picture::Portrait(_)));
    node.with_children(|n| {
        if let Some(image) = paint {
            n.spawn((
                pen.fill(),
                ImageNode::new(image)
                    .with_mode(NodeImageMode::Stretch)
                    .with_color(light),
                Pickable::IGNORE,
            ));
        }
        if let Some(image) = file {
            let size = 48.0;
            let mut emblem = n.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px((COVER.x - size) / 2.0 * s),
                    top: px(19.0 * s),
                    width: px(size * s),
                    height: px(size * s),
                    ..default()
                },
                ImageNode::new(image).with_color(if open {
                    Color::WHITE
                } else {
                    Color::srgb(0.46, 0.45, 0.44)
                }),
                Pickable::IGNORE,
            ));
            if round {
                let radius = BorderRadius::all(px(size / 2.0 * s));
                emblem
                    .entry::<Node>()
                    .and_modify(move |mut n| n.border_radius = radius);
            }
        }
        n.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(11.5 * s),
                right: px(6.0 * s),
                top: px(74.5 * s),
                bottom: px(9.5 * s),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
            children![(
                Text::new(title),
                TextFont {
                    font_size: FontSize::Px(cover_type(title) * s),
                    ..pen.face(1.0)
                },
                TextColor(if open { BONE } else { PLAYER }),
                TextLayout::justify(Justify::Center),
                LineHeight::RelativeToFont(1.02),
                TextShadow {
                    offset: Vec2::splat(1.2 * s),
                    color: INK,
                },
                Pickable::IGNORE,
            )],
        ));
        if marked {
            n.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(4.0 * s),
                    top: px(4.0 * s),
                    width: px(11.0 * s),
                    height: px(11.0 * s),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(5.5 * s)),
                    ..default()
                },
                BackgroundColor(GOLD),
                BorderColor::all(Color::BLACK),
                Pickable::IGNORE,
            ));
        }
    });
    node
}

/// The type a book's name is lettered in on its cover: smaller where a word of it would not fit
/// the cover's width, or where it is long.
fn cover_type(title: &str) -> f32 {
    let longest = title
        .split_whitespace()
        .map(|w| w.chars().count())
        .max()
        .unwrap_or(1) as f32;
    let fits = (COVER.x - 17.5) / (longest * 0.54);
    let most = if title.chars().count() > 18 {
        11.5
    } else {
        12.5
    };
    fits.clamp(8.5, most)
}

/// A task's line: its mark, its short name, the words of it, and the book that lies on it.
fn draw_task(c: &mut ChildSpawnerCommands, pen: &mut Pen, task: &Task, wide: f32) {
    let s = pen.s;
    let laid = task.laid.as_ref();
    let done = task.done.unwrap_or(false);
    let mut node = c.spawn(Node {
        width: px(wide * s),
        min_height: px(TASK * s),
        padding: UiRect::axes(px(9.0 * s), px(1.5 * s)),
        column_gap: px(8.0 * s),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    });
    slipped(&mut node, pen, done);
    let picture = laid.and_then(|l| l.picture.as_ref());
    node.with_children(|n| {
        if task.done.is_some() {
            draw_mark(n, pen, done, MARK);
        }
        n.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                ..grows()
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            name(
                text,
                pen,
                13.5,
                if done || task.done.is_none() {
                    BONE
                } else {
                    BODY
                },
                &task.name,
            );
            if !task.words.is_empty() && task.words != task.name {
                // Two lines of it: the rest is on its page.
                let marked = if task.done.is_some() { MARK + 8.0 } else { 0.0 };
                let room = wide - 18.0 - marked - picture.map_or(0.0, |_| LAID + 8.0);
                text.spawn((
                    Node {
                        max_height: px(2.0 * 1.2 * BRIEF_TYPE * s),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![(
                        Text::new(brief(&task.words, 2, room, BRIEF_TYPE)),
                        pen.sans(BRIEF_TYPE),
                        TextColor(QUIET),
                        LineHeight::RelativeToFont(1.2),
                        Pickable::IGNORE,
                    )],
                ));
            }
        });
        if let Some(picture) = picture {
            pictured(n, pen, picture, LAID, false);
        }
    });
    clicked(&mut node, task.to.clone().map(Go::Open), 1.0);
}

/// How wide a letter of the interface's type is, in ems, near enough.
fn em(letter: char) -> f32 {
    match letter {
        'i' | 'j' | 'l' | 'I' | ' ' | '.' | ',' | ':' | ';' | '\'' | '\u{2019}' | '!' => 0.27,
        'f' | 'r' | 't' | 'J' | '(' | ')' | '-' => 0.37,
        'c' | 's' | 'v' | 'x' | 'y' | 'z' | 'F' | 'L' | '1'..='3' | '7' | '?' | '+' => 0.48,
        'b' | 'd' | 'h' | 'n'..='q' | 'u' | 'B' | 'D' | 'G' | 'H' | 'K' | 'N'..='R' | 'U' => 0.61,
        'm' | 'w' | 'M' | 'W' | '\u{2014}' | '&' | '\u{bd}' => 0.86,
        _ => 0.56,
    }
}

/// How many lines of a list lie side by side on the leaf: two where every one of them is short
/// enough for it, `gap` between a line and its dot.
fn abreast(lines: &[String], gap: f32) -> usize {
    let half = (LEAF - 2.0 * IN - gap) / 2.0 - 2.0 * gap;
    let short = |line: &String| line.chars().map(em).sum::<f32>() * READ_TYPE <= half;
    if lines.iter().all(short) { 2 } else { 1 }
}

/// As much of `words` as goes into `lines` lines `room` wide in type this large, cut at the end
/// of a word, with an ellipsis, where there is more.
fn brief(words: &str, lines: usize, room: f32, size: f32) -> String {
    let room = room / size;
    let space = em(' ');
    let (mut line, mut x, mut kept, mut at) = (1, 0.0, 0, 0);
    for word in words.split_inclusive(' ') {
        let wide: f32 = word.trim_end().chars().map(em).sum();
        if x > 0.0 && x + wide > room {
            (line, x) = (line + 1, 0.0);
        }
        if line > lines {
            let end = words[..kept].trim_end_matches([',', '.', ';', ':', ' ', '(']);
            return format!("{end}\u{2026}");
        }
        at += word.len();
        x += wide + space;
        if line < lines || x - space + em('\u{2014}') <= room {
            kept = at;
        }
    }
    words.to_string()
}

/// The mark of a thing done, or still to do.
fn draw_mark(c: &mut ChildSpawnerCommands, pen: &mut Pen, done: bool, size: f32) {
    let look = &pen.look.card;
    let file = if done { &look.mark_done } else { &look.mark };
    let light = made_light_color(pen.paint);
    let node = Node {
        width: pen.px(size),
        height: pen.px(size),
        flex_shrink: 0.0,
        ..default()
    };
    match pen.picture(file) {
        Some(image) => {
            c.spawn((node, ImageNode::new(image), Pickable::IGNORE));
        }
        None => {
            let small = size * 0.6;
            c.spawn((
                Node {
                    width: pen.px(small),
                    height: pen.px(small),
                    margin: UiRect::all(pen.px((size - small) / 2.0)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(pen.px(small / 2.0)),
                    ..node
                },
                BackgroundColor(if done { light } else { Color::NONE }),
                BorderColor::all(if done { light } else { QUIET }),
                Pickable::IGNORE,
            ));
        }
    }
}

/// Pieces the seat holds, on a plate washed in their own color's paint: their portrait in a ring
/// of it, their name and whose they are, and how many.
fn draw_held(c: &mut ChildSpawnerCommands, pen: &mut Pen, held: &Held, wide: f32) {
    let look = pen.look;
    let image = held.portrait.as_deref().map(&mut *pen.load);
    let none = held.count == 0;
    let count = match held.of {
        Some(of) => format!("{} of {of}", held.count),
        None => format!("\u{d7}{}", held.count),
    };
    let mut node = c.spawn(Node {
        width: pen.px(wide),
        min_height: pen.px(TASK),
        padding: UiRect::axes(pen.px(9.0), pen.px(3.0)),
        column_gap: pen.px(9.0),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    });
    plated(&mut node, pen, &look.card.plate, look.card.plate_cut);
    washed(&mut node, pen, held.paint, if none { 0.06 } else { 0.2 });
    node.with_children(|n| {
        let mut ring = n.spawn((
            Node {
                width: pen.px(HELD),
                height: pen.px(HELD),
                border: UiRect::all(pen.px(1.5)),
                border_radius: BorderRadius::all(pen.px(HELD / 2.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BorderColor::all(made_light_color(held.paint)),
            Pickable::IGNORE,
        ));
        match image {
            Some(image) => {
                ring.insert(ImageNode::new(image).with_color(if none {
                    Color::srgb(0.45, 0.45, 0.45)
                } else {
                    Color::WHITE
                }));
            }
            None => {
                ring.insert(BackgroundColor(held.paint.with_alpha(0.4)));
            }
        }
        n.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: pen.px(1.0),
                ..grows()
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            let light = if none { QUIET } else { BONE };
            name(text, pen, 13.5, light, &held.name);
            text.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: pen.px(5.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|whose| {
                whose.spawn((
                    Node {
                        width: pen.px(7.0),
                        height: pen.px(7.0),
                        border_radius: BorderRadius::all(pen.px(3.5)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(held.paint),
                    Pickable::IGNORE,
                ));
                words(whose, pen.sans(FINE_TYPE), QUIET, &held.whose);
            });
        });
        n.spawn((
            Text::new(&count),
            pen.face(if held.of.is_some() { 14.0 } else { 19.0 }),
            TextColor(if none { QUIET } else { BONE }),
            TextLayout::no_wrap(),
            pen.shadow(),
            Pickable::IGNORE,
        ));
    });
    clicked(&mut node, held.to.clone().map(Go::Open), 1.0);
}

/// A way on to a page, on a small plate; those on a line fill it between them. What the position
/// says of it is on the card of words.
fn draw_chip(c: &mut ChildSpawnerCommands, pen: &mut Pen, link: &Link) {
    let look = pen.look;
    let mut node = c.spawn(Node {
        height: pen.px(30.0),
        flex_grow: 1.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: pen.px(6.0),
        padding: UiRect::horizontal(pen.px(9.0)),
        ..default()
    });
    plated(&mut node, pen, &look.card.plate, look.card.plate_cut);
    clicked(&mut node, Some(Go::Open(link.to.clone())), 1.5);
    node.with_child((
        Text::new(&link.brief),
        pen.face(13.0),
        TextColor(BONE),
        TextLayout::no_wrap(),
        pen.shadow(),
        Pickable::IGNORE,
    ));
}

/// The way to everything the rulebook settles about the seat, across the card: the strap its
/// rulings lie under on every page.
fn draw_strap(c: &mut ChildSpawnerCommands, pen: &mut Pen, link: &Link) {
    let look = pen.look;
    let file = &look.card.strap;
    let mut node = c.spawn(Node {
        height: pen.px(33.0),
        align_items: AlignItems::Center,
        padding: UiRect {
            left: pen.px(22.0),
            ..UiRect::axes(pen.px(14.0), pen.px(4.0))
        },
        flex_shrink: 0.0,
        ..default()
    });
    if file.is_some() {
        plated(&mut node, pen, file, look.card.fold_cut);
    } else {
        plated(&mut node, pen, &look.card.plate, look.card.plate_cut);
    }
    clicked(&mut node, Some(Go::Open(link.to.clone())), 1.0);
    let drawn = file.is_some();
    node.with_children(|n| {
        n.spawn((grows(), Pickable::IGNORE))
            .with_children(|t| name(t, pen, NAME_TYPE - 1.0, BONE, &link.name));
        n.spawn((
            Text::new(&link.note),
            pen.face(NAME_TYPE - 1.0),
            TextColor(GOLD),
            TextLayout::no_wrap(),
            pen.shadow(),
            Node {
                margin: UiRect::right(pen.px(if drawn { ARROW } else { 0.0 })),
                ..default()
            },
            Pickable::IGNORE,
        ));
    });
}

/// How much room the arrow at the end of the look's bars takes.
const ARROW: f32 = 22.0;

// --- the leaf ------------------------------------------------------------------------------------

fn draw_leaf(
    p: &mut ChildSpawnerCommands,
    pen: &mut Pen,
    page: &Page,
    deep: bool,
    over: bool,
    from: f32,
    settles: Option<f32>,
) {
    let s = pen.s;
    if let Some(emblem) = pen.emblem {
        let image = (pen.load)(emblem);
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(IN * s),
                bottom: px((PAD + 8.0) * s),
                width: px(LEAF_EMBLEM * s),
                height: px(LEAF_EMBLEM * s),
                ..default()
            },
            ImageNode::new(image).with_color(pen.paint.with_alpha(0.08)),
            Pickable::IGNORE,
        ));
    }
    // The bar over the page: the way back, what kind of thing it is, and the cross.
    let back = pen.picture(&pen.look.card.back);
    let close = pen.picture(&pen.look.card.close);
    let divider = pen.picture(&pen.look.divider);
    p.spawn((
        Node {
            height: px(PRESS * s),
            margin: UiRect::horizontal(px((IN - GUTTER) * s)),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(9.0 * s),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|bar| {
        // Over the card, the way back is to the card as well.
        if deep || over {
            let to = if deep { Go::Back } else { Go::Shut };
            press(bar, s, back, "\u{2039} Back", pen.fonts, None).insert((to, observe(go)));
        }
        bar.spawn((
            Text::new(page.kind.to_uppercase()),
            pen.face(13.0),
            TextColor(GOLD),
            TextLayout::no_wrap(),
            LetterSpacing::Px(0.9 * s),
            pen.shadow(),
            Node {
                overflow: Overflow::clip(),
                ..grows()
            },
            Pickable::IGNORE,
        ));
        press(bar, s, close, "\u{d7}", pen.fonts, None).insert((Go::Shut, observe(go)));
    });
    let line = Node {
        height: px(if divider.is_some() { 12.0 * s } else { 1.0 }),
        margin: UiRect::axes(px((IN - GUTTER) * s), px(2.0 * s)),
        flex_shrink: 0.0,
        ..default()
    };
    match divider {
        Some(image) => {
            p.spawn((
                line,
                ImageNode::new(image).with_mode(NodeImageMode::Stretch),
                Pickable::IGNORE,
            ));
        }
        None => {
            p.spawn((
                line,
                BackgroundColor(GOLD.with_alpha(0.25)),
                Pickable::IGNORE,
            ));
        }
    }
    scrolls(p, pen, Panel::Leaf, from, settles, |c, pen| {
        if let Art::Wide(file) = &page.art {
            let image = (pen.load)(file);
            c.spawn((
                Node {
                    border: UiRect::all(px((1.5 * pen.s).max(1.0))),
                    border_radius: BorderRadius::all(pen.px(6.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(image),
                BorderColor::all(GOLD.mix(&Color::BLACK, 0.35)),
                Pickable::IGNORE,
            ));
        }
        page_head(c, pen, page);
        for block in &page.blocks {
            c.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    row_gap: pen.px(6.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| draw_block(c, pen, block));
        }
    });
}

/// How wide the picture at the head of a page is, at scale 1.
const PAGE_ART: f32 = 150.0;

/// A page's head: its picture, its name, how it stands now, and its facts.
fn page_head(c: &mut ChildSpawnerCommands, pen: &mut Pen, page: &Page) {
    c.spawn((
        Node {
            column_gap: pen.px(15.0),
            flex_shrink: 0.0,
            align_items: match page.art {
                Art::Emblem(_) => AlignItems::Center,
                _ => AlignItems::FlexStart,
            },
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        match &page.art {
            Art::None | Art::Wide(_) => {}
            Art::Portrait(file) => {
                let tile = Tile {
                    to: None,
                    name: page.kind.clone(),
                    portrait: Some(file.clone()),
                    cost: None,
                    strength: None,
                    pips: page.pips,
                    captors: page.captors.clone(),
                };
                large_portrait(row, pen, &tile);
            }
            Art::Cover(picture, open) => {
                covered(
                    row,
                    pen,
                    picture.as_ref(),
                    &page.name,
                    *open,
                    false,
                    PAGE_ART * 0.8 / COVER.x,
                );
            }
            Art::Emblem(picture) => pictured(row, pen, picture, 74.0, false),
        }
        row.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: pen.px(8.0),
                ..grows()
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            name(text, pen, page_type(&page.name), BONE, &page.name);
            ribbon(text, pen, &page.timing);
            if let Some((state, met)) = &page.state {
                text.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: pen.px(7.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|line| {
                    if let Some(met) = met {
                        draw_mark(line, pen, *met, 24.0);
                    }
                    let color = if *met == Some(false) { QUIET } else { GOLD };
                    words(line, pen.bold(READ_TYPE), color, state);
                });
            }
            if !page.note.is_empty() {
                words(text, pen.bold(13.0), GOLD, &page.note);
            }
            draw_cells(text, pen, &page.cells);
        });
    });
}

/// The type a page's name is lettered in: smaller where it is long.
fn page_type(name: &str) -> f32 {
    match name.chars().count() {
        0..=18 => PAGE_TYPE,
        19..=26 => PAGE_TYPE * 0.88,
        _ => PAGE_TYPE * 0.78,
    }
}

/// A piece's portrait, large, in the frame its tile has.
fn large_portrait(c: &mut ChildSpawnerCommands, pen: &mut Pen, tile: &Tile) {
    draw_tile(
        c,
        pen,
        tile,
        Vec2::new(PAGE_ART, PAGE_ART + TILE_PLATE - TILE_IN),
    );
}

/// A piece's facts: what it costs and how strong it is on plates side by side, the counts in
/// lines under them.
fn draw_cells(c: &mut ChildSpawnerCommands, pen: &mut Pen, cells: &[Cell]) {
    let look = pen.look;
    let large: Vec<&Cell> = cells
        .iter()
        .filter(|c| matches!(c.is, Measure::Cost | Measure::Strength))
        .collect();
    let small = cells
        .iter()
        .filter(|c| !matches!(c.is, Measure::Cost | Measure::Strength));
    if !large.is_empty() {
        c.spawn((
            Node {
                column_gap: pen.px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for cell in large {
                let mut plate = row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: pen.px(3.0),
                    padding: UiRect::axes(pen.px(6.0), pen.px(8.0)),
                    ..grows()
                });
                plated(&mut plate, pen, &look.card.plate, look.card.plate_cut);
                plate.with_children(|p| {
                    let file = match cell.is {
                        Measure::Cost => &look.card.cost,
                        _ => &look.card.strength,
                    };
                    figured(p, pen, file, &cell.figure, 42.0, Node::default());
                    p.spawn((
                        Text::new(cell.label.to_uppercase()),
                        pen.bold(10.5),
                        TextColor(PLAYER),
                        TextLayout::no_wrap(),
                        LetterSpacing::Px(0.8 * pen.s),
                        Pickable::IGNORE,
                    ));
                    if let Some(printed) = &cell.printed {
                        p.spawn((
                            Text::new(format!("printed {printed}")),
                            pen.sans(10.5),
                            TextColor(QUIET),
                            TextLayout::no_wrap(),
                            Pickable::IGNORE,
                        ));
                    }
                });
            }
        });
    }
    c.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: pen.px(3.0),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|list| {
        for cell in small {
            list.spawn(Node {
                column_gap: pen.px(6.0),
                ..default()
            })
            .with_children(|line| {
                line.spawn((
                    Text::new(&cell.label),
                    pen.sans(13.0),
                    TextColor(PLAYER),
                    grows(),
                    Pickable::IGNORE,
                ));
                line.spawn((
                    Text::new(&cell.figure),
                    pen.bold(13.0),
                    TextColor(BONE),
                    TextLayout::no_wrap(),
                    Pickable::IGNORE,
                ));
            });
        }
    });
}

fn draw_block(c: &mut ChildSpawnerCommands, pen: &mut Pen, block: &Block) {
    let look = pen.look;
    match block {
        Block::Written(rule) => {
            let [left, top, right, bottom] = look.card.page_inset.map(|v| pen.px(v));
            let ink = look.card.page_ink();
            let mut page = c.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: pen.px(7.0),
                padding: UiRect {
                    left,
                    right,
                    top,
                    bottom,
                },
                flex_shrink: 0.0,
                ..default()
            });
            plated(&mut page, pen, &look.card.page, look.card.page_cut);
            page.with_children(|p| {
                for paragraph in rule {
                    words(p, pen.bold(READ_TYPE + 0.5), ink, paragraph);
                }
            });
        }
        Block::Words(paragraphs) => {
            for paragraph in paragraphs {
                words(c, pen.sans(READ_TYPE), BODY, paragraph);
            }
        }
        Block::Ability {
            name: called,
            timing,
            words: rule,
            lines,
        } => {
            let mut plate = c.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: pen.px(5.0),
                padding: UiRect::axes(pen.px(14.0), pen.px(11.0)),
                flex_shrink: 0.0,
                ..default()
            });
            plated(&mut plate, pen, &look.card.plate, look.card.plate_cut);
            plate.with_children(|p| {
                p.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: pen.px(8.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|line| {
                    line.spawn((grows(), Pickable::IGNORE))
                        .with_children(|l| name(l, pen, NAME_TYPE, BONE, called));
                    ribbon(line, pen, timing);
                });
                if !rule.is_empty() {
                    words(p, pen.sans(READ_TYPE), BODY, rule);
                }
                for line in lines {
                    draw_line(p, pen, line);
                }
            });
        }
        Block::Figure { of, words: said } => {
            c.spawn((
                Text::new(""),
                pen.sans(READ_TYPE),
                TextColor(BODY),
                LineHeight::RelativeToFont(1.28),
                Pickable::IGNORE,
                children![
                    (
                        TextSpan::new(format!("{of}. ")),
                        pen.bold(READ_TYPE),
                        TextColor(GOLD)
                    ),
                    (
                        TextSpan::new(said.clone()),
                        pen.sans(READ_TYPE),
                        TextColor(BODY)
                    )
                ],
            ));
        }
        Block::Lines {
            title: over,
            steps,
            lines,
        } => {
            title(c, pen, over, None);
            // Short ones lie two to a row.
            let gap = 9.0;
            let abreast = if *steps { 1 } else { abreast(lines, gap) };
            for (row, pair) in lines.chunks(abreast).enumerate() {
                c.spawn((
                    Node {
                        column_gap: pen.px(gap),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|r| {
                    for line in pair {
                        if *steps {
                            let step = (row + 1).to_string();
                            figured(r, pen, &None, &step, 20.0, Node::default());
                        } else {
                            dot(r, pen);
                        }
                        r.spawn((grows(), Pickable::IGNORE))
                            .with_children(|t| words(t, pen.sans(READ_TYPE), BODY, line));
                    }
                    // The last alone keeps to its half.
                    if pair.len() < abreast {
                        r.spawn((
                            Node {
                                margin: UiRect::left(pen.px(2.0 * gap)),
                                ..grows()
                            },
                            Pickable::IGNORE,
                        ));
                    }
                });
            }
        }
        Block::Links { title: over, links } => {
            title(c, pen, over, None);
            for link in links {
                draw_link(c, pen, link);
            }
        }
        Block::Fold {
            key,
            title: over,
            open,
            rulings,
            to,
        } => {
            fold(c, pen, key, over, *open, rulings.len(), to.as_ref());
            if *open {
                for ruling in rulings {
                    draw_ruling(c, pen, ruling);
                }
                if let Some(to) = to {
                    draw_link(c, pen, to);
                }
            }
        }
        Block::Tips(tips) => {
            title(c, pen, "Advice", None);
            for (tip, page) in tips {
                c.spawn((
                    Node {
                        column_gap: pen.px(9.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    dot(row, pen);
                    row.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            ..grows()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|t| {
                        words(t, pen.sans(READ_TYPE), BODY, tip);
                        if let Some(page) = page {
                            words(t, pen.sans(FINE_TYPE - 0.5), GOLD.with_alpha(0.75), page);
                        }
                    });
                });
            }
        }
    }
}

/// A line of what a rule lists, the words that lead it lighter.
fn draw_line(c: &mut ChildSpawnerCommands, pen: &Pen, line: &str) {
    let (lead, rest) = codex::led(line);
    c.spawn((
        Node {
            column_gap: pen.px(9.0),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        dot(row, pen);
        row.spawn((
            Text::new(""),
            pen.sans(READ_TYPE),
            TextColor(BODY),
            LineHeight::RelativeToFont(1.28),
            grows(),
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            if !lead.is_empty() {
                text.spawn((
                    TextSpan::new(format!("{lead}: ")),
                    pen.bold(READ_TYPE),
                    TextColor(BONE),
                ));
            }
            text.spawn((
                TextSpan::new(rest.to_string()),
                pen.sans(READ_TYPE),
                TextColor(BODY),
            ));
        });
    });
}

/// A small mark before a line.
fn dot(row: &mut ChildSpawnerCommands, pen: &Pen) {
    row.spawn((
        Node {
            width: pen.px(6.0),
            height: pen.px(6.0),
            margin: UiRect {
                top: pen.px(6.5),
                left: pen.px(3.0),
                ..default()
            },
            flex_shrink: 0.0,
            ..default()
        },
        UiTransform::from_rotation(Rot2::degrees(45.0)),
        BackgroundColor(made_light_color(pen.paint).with_alpha(0.85)),
        Pickable::IGNORE,
    ));
}

/// A way on to another page, the length of the leaf: its picture, its name, what it is, and for
/// a book whether the seat has it.
fn draw_link(c: &mut ChildSpawnerCommands, pen: &mut Pen, link: &Link) {
    let s = pen.s;
    let mut node = c.spawn(Node {
        min_height: px(44.0 * s),
        padding: UiRect::axes(px(10.0 * s), px(4.0 * s)),
        column_gap: px(10.0 * s),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    });
    slipped(&mut node, pen, false);
    node.with_children(|n| {
        if let Some(picture) = &link.picture {
            pictured(n, pen, picture, 34.0, link.done == Some(false));
        }
        n.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(1.0 * s),
                ..grows()
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            name(
                text,
                pen,
                14.5,
                if link.done == Some(false) { BODY } else { BONE },
                &link.name,
            );
            if !link.kind.is_empty() {
                words(text, pen.sans(FINE_TYPE), QUIET, &link.kind);
            }
            if !link.note.is_empty() {
                words(text, pen.sans(FINE_TYPE), PLAYER, &link.note);
            }
        });
        if let Some(done) = link.done {
            draw_mark(n, pen, done, 24.0);
        }
        if let Some(pips) = link.pips {
            draw_pips(n, pen, pips);
        }
        n.spawn((
            Text::new("\u{203a}"),
            pen.bold(18.0),
            TextColor(GOLD.with_alpha(0.7)),
            Pickable::IGNORE,
        ));
    });
    clicked(&mut node, Some(Go::On(link.to.clone())), 1.0);
}

/// The bar the rulings unfold from.
fn fold(
    c: &mut ChildSpawnerCommands,
    pen: &mut Pen,
    key: &str,
    over: &str,
    open: bool,
    n: usize,
    of: Option<&Link>,
) {
    let look = pen.look;
    let file = if open && look.card.fold_open.is_some() {
        &look.card.fold_open
    } else {
        &look.card.fold
    };
    let mut bar = c.spawn(Node {
        min_height: pen.px(38.0),
        padding: UiRect {
            left: pen.px(22.0),
            ..UiRect::axes(pen.px(14.0), pen.px(5.0))
        },
        column_gap: pen.px(9.0),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    });
    plated(&mut bar, pen, file, look.card.fold_cut);
    let drawn = file.is_some();
    bar.with_children(|b| {
        if let Some(picture) = of.and_then(|l| l.picture.as_ref()) {
            pictured(b, pen, picture, 26.0, false);
        }
        b.spawn((grows(), Pickable::IGNORE))
            .with_children(|t| name(t, pen, NAME_TYPE - 1.0, BONE, over));
        b.spawn((
            Text::new(n.to_string()),
            pen.face(NAME_TYPE - 1.0),
            TextColor(GOLD),
            pen.shadow(),
            Node {
                // Clear of the arrow the look's bar ends in.
                margin: UiRect::right(pen.px(if drawn { ARROW } else { 0.0 })),
                ..default()
            },
            Pickable::IGNORE,
        ));
        if !drawn {
            b.spawn((
                Text::new(if open { "\u{2212}" } else { "+" }),
                pen.bold(17.0),
                TextColor(GOLD),
                Pickable::IGNORE,
            ));
        }
    });
    clicked(&mut bar, Some(Go::Fold(key.to_string())), 1.0);
}

/// A ruling: what is asked, the answer with its page, and how this game plays it.
fn draw_ruling(c: &mut ChildSpawnerCommands, pen: &mut Pen, ruling: &Ruled) {
    c.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: pen.px(3.0),
            margin: UiRect::left(pen.px(6.0)),
            padding: UiRect {
                left: pen.px(11.0),
                right: pen.px(4.0),
                bottom: pen.px(5.0),
                ..default()
            },
            border: UiRect::left(pen.px(2.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BorderColor::all(GOLD.with_alpha(0.3)),
        Pickable::IGNORE,
    ))
    .with_children(|r| {
        words(r, pen.bold(READ_TYPE), BONE, &ruling.ask);
        r.spawn((
            Text::new(""),
            pen.sans(READ_TYPE),
            TextColor(BODY),
            LineHeight::RelativeToFont(1.28),
            Pickable::IGNORE,
        ))
        .with_children(|t| {
            t.spawn((
                TextSpan::new(ruling.say.clone()),
                pen.sans(READ_TYPE),
                TextColor(BODY),
            ));
            if let Some(page) = &ruling.page {
                t.spawn((
                    TextSpan::new(format!("  {page}")),
                    pen.sans(FINE_TYPE - 0.5),
                    TextColor(GOLD.with_alpha(0.75)),
                ));
            }
        });
        if !ruling.here.is_empty() {
            r.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    margin: UiRect::top(pen.px(3.0)),
                    padding: UiRect::axes(pen.px(9.0), pen.px(5.0)),
                    border_radius: BorderRadius::all(pen.px(5.0)),
                    ..default()
                },
                BackgroundColor(pen.paint.with_alpha(0.16)),
                Pickable::IGNORE,
            ))
            .with_children(|h| {
                h.spawn((
                    Text::new("IN THIS GAME"),
                    pen.bold(10.0),
                    TextColor(made_light_color(pen.paint)),
                    LetterSpacing::Px(0.9 * pen.s),
                    Pickable::IGNORE,
                ));
                words(h, pen.sans(READ_TYPE - 0.5), BODY, &ruling.here);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::super::card_sheet::tests::{Made, made, seats};
    use super::*;
    use crate::chat::GameChat;
    use crate::codex::Id;

    fn entry(id: &str) -> Place {
        Place::Entry(Id {
            folio: None,
            entry: id.into(),
        })
    }

    /// An entry of the first house's own.
    fn own(id: &str) -> Place {
        Place::Entry(Id {
            folio: Some("red".into()),
            entry: id.into(),
        })
    }

    /// The card and its leaf stand side by side left of the board, above the panels along the
    /// bottom, in every window from 1280×720 up; in a narrower one the leaf lies over the card.
    #[test]
    fn captors_stand_side_by_side_until_the_portrait_is_full_then_over_one_another() {
        assert_eq!(captor_step(1, 60.0), CAPTOR_STEP);
        assert_eq!(captor_step(2, 60.0), CAPTOR_STEP, "two fit side by side");
        for count in 3..=12 {
            let step = captor_step(count, 60.0);
            assert!(step < CAPTOR_STEP && step > 0.0);
            let last = step * (count - 1) as f32 + CAPTOR;
            assert!(
                (last - 60.0).abs() < 1e-3,
                "{count} end where the portrait does: {last}"
            );
        }
    }

    #[test]
    fn a_step_back_is_to_the_page_before_then_to_the_card_then_to_the_board() {
        let mut cards = SeatCards::default();
        cards.toggle("R", 1);
        let mut reading = Reading::on_screen("R", 1);
        let page = |entry: &str| {
            Place::Entry(Id {
                entry: entry.into(),
                ..default()
            })
        };
        reading.open(page("one"));
        reading.on(page("two"), 40.0);
        assert!(reading.step_back(&mut cards));
        assert_eq!(reading.place(), Some(&page("one")));
        assert!(reading.step_back(&mut cards));
        assert_eq!((reading.place(), cards.open_in("R")), (None, Some(1)));
        assert!(reading.step_back(&mut cards));
        assert_eq!(cards.open_in("R"), None);
        assert!(!Reading::default().step_back(&mut cards), "nothing is open");
        // A page read alone goes with its leaf, once the first is come back to.
        cards.open_alone("R", 1);
        reading.open(page("one"));
        reading.on(page("two"), 0.0);
        assert!(reading.step_back(&mut cards) && cards.alone());
        assert!(reading.step_back(&mut cards) && !cards.alone());
    }

    #[test]
    fn the_card_and_its_leaf_stand_beside_the_board() {
        let full = stands(Vec2::new(1920.0, 1080.0), 1.0, 218.0);
        assert_eq!((full.scale, full.over), (1.0, false));
        assert_eq!((full.card, full.leaf), (CARD, LEAF));
        assert_eq!(full.top + full.height + OVER_FLOOR + 218.0, 1080.0);
        assert!(full.right > COLUMN_RIGHT + WIDTH, "clear of the board");

        for (window, board, floor) in [
            (Vec2::new(1280.0, 720.0), 0.85, 160.0),
            (Vec2::new(1600.0, 900.0), 0.85, 180.0),
            (Vec2::new(2560.0, 1440.0), 1.325, 290.0),
            (Vec2::new(3840.0, 2160.0), 1.5, 330.0),
        ] {
            let at = stands(window, board, floor);
            assert!(!at.over, "{window}");
            let whole = at.right + at.card + BETWEEN * at.scale + at.leaf;
            assert!(whole + FROM_EDGE <= window.x + 0.1, "{window}: {whole}");
            assert!(at.top + at.height + floor <= window.y, "{window}");
            assert!(at.height >= 400.0, "{window}: {}", at.height);
        }
        let narrow = stands(Vec2::new(1024.0, 768.0), 0.85, 160.0);
        assert!(narrow.over);
        assert_eq!(narrow.leaf, narrow.card, "in the card's place");
        assert!(narrow.right + narrow.card + FROM_EDGE <= 1024.0);
        // With nothing along the bottom it ends a little above the window's edge, and no taller
        // than it need be.
        let free = stands(Vec2::new(1920.0, 1080.0), 1.0, 0.0);
        assert_eq!(free.height, TALLEST);
    }

    /// Things in a row fill it where they can, and lie in even rows where they cannot.
    #[test]
    fn things_side_by_side_fill_their_rows() {
        let wide = |n| columns(n, 564.0, 10.0, 84.0, 133.0);
        assert_eq!(wide(5), (5, (564.0 - 40.0) / 5.0));
        assert_eq!(wide(4).0, 4);
        assert!((wide(4).1 - 133.0).abs() < 1.0, "four fill it");
        assert_eq!(wide(2), (2, 133.0), "never wider than they should be");
        assert_eq!(wide(6).0, 6, "the most that fit");
        assert_eq!(wide(7).0, 4, "four and three");
        assert_eq!(wide(0).0, 1);
        for n in 1..20 {
            let (columns, each) = wide(n);
            assert!(each >= 84.0, "{n}");
            assert!(
                columns as f32 * each + (columns - 1) as f32 * 10.0 <= 564.1,
                "{n}"
            );
        }
    }

    /// A click on the card opens a page, the same again closes it; a page leads on, and back the
    /// way one came, where one had scrolled to.
    #[test]
    fn pages_lead_on_and_back() {
        let mut r = Reading::default();
        r.of("ROOM", 1);
        assert_eq!(r.place(), None);
        r.open(entry("a"));
        assert_eq!((r.place(), r.deep()), (Some(&entry("a")), false));
        r.on(entry("b"), 120.0);
        r.on(entry("c"), 40.0);
        assert_eq!((r.place(), r.deep()), (Some(&entry("c")), true));
        assert_eq!(r.scrolled(), 0.0, "a new page begins at its top");
        r.back();
        assert_eq!((r.place(), r.scrolled()), (Some(&entry("b")), 40.0));
        r.on(entry("a"), 0.0);
        assert_eq!(
            (r.place(), r.deep(), r.scrolled()),
            (Some(&entry("a")), false, 120.0),
            "on to a page one came by is back to it"
        );
        r.open(entry("d"));
        assert_eq!((r.place(), r.deep()), (Some(&entry("d")), false));
        r.open(entry("d"));
        assert_eq!(r.place(), None, "the part whose page is shown closes it");
        // What was read of one seat is not read of another.
        r.open(entry("a"));
        r.fold("a");
        r.of("ROOM", 1);
        assert!(r.place().is_some() && r.unfolded.contains("a"));
        r.of("ROOM", 2);
        assert!(r.place().is_none() && r.unfolded.is_empty());
        r.fold("a");
        r.fold("a");
        assert!(r.unfolded.is_empty(), "folded again");
    }

    /// Esc closes the leaf, then the card, then is anybody's.
    #[test]
    fn esc_closes_the_leaf_and_then_the_card() {
        let mut r = Reading::default();
        let mut cards = SeatCards::default();
        assert!(!r.escape(&mut cards), "nothing is open");
        cards.toggle("ROOM", 1);
        r.of("ROOM", 1);
        r.open(entry("a"));
        r.on(entry("b"), 0.0);
        assert!(
            !r.escape(&mut cards),
            "not on the screen: another tab shows"
        );
        r.shown = true;
        assert!(r.escape(&mut cards));
        assert_eq!((r.place(), cards.open_in("ROOM")), (None, Some(1)));
        assert!(r.escape(&mut cards));
        assert_eq!(cards.open_in("ROOM"), None);
        r.shown = false;
        assert!(!r.escape(&mut cards));
    }

    /// A page read alone (the status board's line) shows with no card beside it; asked for
    /// again, or with Esc, it is put away, and a plaque's click brings the card back beside it.
    #[test]
    fn a_page_read_alone_has_no_card_beside_it() {
        let mut app = card_app();
        let alone = |app: &mut App, place: &str| {
            let book = app
                .world()
                .resource::<Library>()
                .of("g", "guide/book.json")
                .unwrap();
            let watch = app.world().resource::<WatchStatus>();
            let shown = watch.shown().unwrap();
            let place = place_named(book, shown, 1, place).expect("a page of that name");
            let world = app.world_mut();
            world.resource_scope(|world, mut cards: Mut<SeatCards>| {
                let mut reading = world.resource_mut::<Reading>();
                read_alone(&mut cards, &mut reading, "ROOM", 1, place);
            });
            app.update();
            app.update();
        };
        alone(&mut app, "shop");
        assert_eq!(
            (read(&mut app, Panel::Card).0, read(&mut app, Panel::Leaf).0),
            (false, true)
        );
        assert!(
            read(&mut app, Panel::Leaf)
                .1
                .contains(&"For sale".to_string())
        );
        alone(&mut app, "shop");
        assert_eq!(
            (read(&mut app, Panel::Card).0, read(&mut app, Panel::Leaf).0),
            (false, false),
            "the same page again puts it away"
        );
        assert_eq!(app.world().resource::<SeatCards>().open_in("ROOM"), None);

        // An entry common to every folio, by its id: over the game's chat and its history too.
        app.init_resource::<GameChat>();
        app.world_mut().resource_mut::<GameChat>().open = true;
        alone(&mut app, "board");
        assert_eq!(app.world().resource::<Tabs>().chosen, Tab::Chat);
        assert!(read(&mut app, Panel::Leaf).0);
        app.world_mut().resource_mut::<GameChat>().open = false;
        open(&mut app, 1);
        assert_eq!(
            (read(&mut app, Panel::Card).0, read(&mut app, Panel::Leaf).0),
            (true, true),
            "the card comes beside it"
        );
        let mut cards = SeatCards::default();
        let mut reading = Reading::default();
        cards.open_alone("ROOM", 1);
        reading.of("ROOM", 1);
        reading.trail = vec![(Place::Rulings, 0.0)];
        reading.shown = true;
        assert!(reading.escape(&mut cards));
        assert_eq!((cards.open_in("ROOM"), reading.place()), (None, None));
    }

    /// The made-up game watched, with a frame every `SLIDE`, so that whatever slides is there in
    /// two.
    fn card_app() -> App {
        let Made {
            table,
            appearances,
            book,
        } = made();
        let mut library = Library::default();
        library.shelve("g", "guide/book.json", book);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                SLIDE,
            )))
            .insert_resource(UiFonts::for_test())
            .insert_resource(appearances)
            .insert_resource(library)
            .init_resource::<WatchStatus>()
            .init_resource::<SeatCards>()
            .init_resource::<crate::words_card::Saying>()
            .add_plugins(super::super::StatusBoardSystems);
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        app.update();
        app
    }

    fn open(app: &mut App, seat: u32) {
        app.world_mut()
            .resource_mut::<SeatCards>()
            .toggle("ROOM", seat);
        app.update();
        app.update();
    }

    /// The part that does this, and whether it is on the card or the leaf.
    fn part(app: &mut App, does: &Go) -> Option<Entity> {
        let mut parts = app.world_mut().query::<(Entity, &Go)>();
        parts
            .iter(app.world())
            .find(|(_, go)| *go == does)
            .map(|(e, _)| e)
    }

    fn click(app: &mut App, does: Go) {
        let entity = part(app, &does).unwrap_or_else(|| panic!("nothing does {does:?}"));
        app.world_mut().trigger(Activate { entity });
        app.update();
        app.update();
    }

    /// Every word of a panel, and whether the panel shows.
    fn read(app: &mut App, panel: Panel) -> (bool, Vec<String>) {
        let world = app.world_mut();
        let mut panels = world.query::<(Entity, &Panel, &Node)>();
        let (root, shows) = panels
            .iter(world)
            .find(|(_, p, _)| **p == panel)
            .map(|(e, _, n)| (e, n.display != Display::None))
            .unwrap();
        let mut words = Vec::new();
        let mut left = vec![root];
        while let Some(e) = left.pop() {
            if let Some(text) = world.get::<Text>(e) {
                words.push(text.0.clone());
            }
            if let Some(span) = world.get::<TextSpan>(e) {
                words.push(span.0.clone());
            }
            if let Some(children) = world.get::<Children>(e) {
                left.extend(children.iter().rev());
            }
        }
        words.retain(|w| !w.is_empty());
        (shows, words)
    }

    /// A click on a plaque's card opens it beside the board, every part of it leading to its
    /// page on the leaf; a page leads on and back, its rulings unfold, and Esc's way out leaves
    /// nothing behind.
    #[test]
    fn the_card_opens_and_its_parts_lead_to_their_pages() {
        let mut app = card_app();
        assert!(!read(&mut app, Panel::Card).0, "nothing is open yet");
        open(&mut app, 1);
        let (shows, words) = read(&mut app, Panel::Card);
        assert!(shows);
        assert_eq!(words[0], "HOUSE OF RED");
        assert!(words.contains(&"Page boy".to_string()), "{words:?}");
        assert!(!read(&mut app, Panel::Leaf).0, "no page yet");

        click(&mut app, Go::Open(entry("page-boy")));
        let (shows, words) = read(&mut app, Panel::Leaf);
        assert!(shows);
        assert!(words.contains(&"Page boy".to_string()), "{words:?}");
        assert!(part(&mut app, &Go::Back).is_none(), "nothing to go back to");

        // Another part of the card takes its place; and from it on to a book of it, whose
        // rulings are folded until they are asked for.
        click(&mut app, Go::Open(own("knight")));
        assert!(part(&mut app, &Go::Back).is_none());
        click(&mut app, Go::On(own("embers")));
        let (_, words) = read(&mut app, Panel::Leaf);
        assert!(words.contains(&"Embers".to_string()), "{words:?}");
        let folded = words.len();
        let mut folds = app.world_mut().query::<&Go>();
        let fold = folds
            .iter(app.world())
            .find(|go| matches!(go, Go::Fold(_)))
            .cloned()
            .expect("its rulings");
        click(&mut app, fold);
        assert!(read(&mut app, Panel::Leaf).1.len() > folded);

        click(&mut app, Go::Back);
        let (_, words) = read(&mut app, Panel::Leaf);
        assert!(words.contains(&"Knight of Ash".to_string()));
        // Esc: the leaf goes back under the card, then the card under the board, and whatever
        // they were drawn with goes with them.
        for (panel, left) in [(Panel::Leaf, true), (Panel::Card, false)] {
            app.world_mut()
                .resource_scope(|world, mut reading: Mut<Reading>| {
                    assert!(reading.escape(&mut world.resource_mut::<SeatCards>()));
                });
            app.update();
            app.update();
            let (shows, words) = read(&mut app, panel);
            assert!(!shows && words.is_empty(), "{panel:?}");
            assert_eq!(read(&mut app, Panel::Card).0, left);
        }
    }

    /// The leaf lies under the card and slides out beside it, or, in a window with no room for
    /// that, lies over it: never behind it, where a page would not be seen.
    #[test]
    fn a_page_is_never_hidden_by_the_card() {
        let mut app = card_app();
        let window = |size: Vec2| Window {
            resolution: bevy::window::WindowResolution::new(size.x as u32, size.y as u32),
            ..default()
        };
        let shown = app
            .world_mut()
            .spawn((window(Vec2::new(1920.0, 1080.0)), PrimaryWindow))
            .id();
        open(&mut app, 1);
        click(&mut app, Go::Open(own("knight")));
        let lies = |app: &mut App| {
            let mut panels = app.world_mut().query::<(&Panel, &Node, Option<&ZIndex>)>();
            let mut of = |want: Panel| {
                let (_, node, z) = panels
                    .iter(app.world())
                    .find(|(p, ..)| **p == want)
                    .unwrap();
                (node.right, z.map_or(0, |z| z.0))
            };
            (of(Panel::Card), of(Panel::Leaf))
        };
        // The leaf is the first of the two, so under the card where neither says otherwise.
        let (card, leaf) = lies(&mut app);
        assert!(leaf.0 != card.0 && leaf.1 <= card.1, "{card:?} {leaf:?}");
        app.world_mut()
            .entity_mut(shown)
            .insert(window(Vec2::new(1024.0, 768.0)));
        app.update();
        let (card, leaf) = lies(&mut app);
        assert!(leaf.0 == card.0 && leaf.1 > card.1, "{card:?} {leaf:?}");
        app.world_mut()
            .entity_mut(shown)
            .insert(window(Vec2::new(1920.0, 1080.0)));
        app.update();
        let (card, leaf) = lies(&mut app);
        assert!(leaf.0 != card.0 && leaf.1 <= card.1, "{card:?} {leaf:?}");
    }

    /// What is drawn stays as it is until what it says changes: a move that changes nothing on
    /// the card leaves its parts alone, and one that does draws that panel again.
    #[test]
    fn the_card_is_drawn_again_only_when_it_says_something_else() {
        let mut app = card_app();
        open(&mut app, 1);
        click(&mut app, Go::Open(own("flame")));
        let boy = Go::Open(entry("page-boy"));
        let before = (part(&mut app, &boy), part(&mut app, &Go::Shut));
        app.world_mut().resource_mut::<WatchStatus>().set_changed();
        app.update();
        assert_eq!((part(&mut app, &boy), part(&mut app, &Go::Shut)), before);

        let mut now = seats();
        now["1"]["pieces"][0]["out"] = 4.into();
        now["1"]["pieces"][0]["lost"] = 0.into();
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let table = watch.table.as_mut().unwrap();
        table.state.state.ext["view"]["seats"] = now;
        app.update();
        assert_ne!(part(&mut app, &boy), before.0, "one more is out");
        assert_eq!(
            part(&mut app, &Go::Shut),
            before.1,
            "the book's page is the same"
        );

        // Another seat's card takes its place, with no page beside it.
        open(&mut app, 2);
        let (_, words) = read(&mut app, Panel::Card);
        assert_eq!(words[0], "HOUSE OF BLUE");
        assert!(!read(&mut app, Panel::Leaf).0);
    }

    /// What is spread over the darkened window to be chosen among is not under the card: it
    /// stands aside meanwhile, and is there again after it, at the page it was. A tray along the
    /// bottom darkens nothing, and leaves it alone.
    #[test]
    fn the_card_stands_aside_for_what_is_spread_over_the_window() {
        use crate::spread::{Item, Open, Spread};
        let spread = |tray| {
            Open(Some(Spread {
                who: "test",
                title: "Choose".into(),
                items: vec![Item::default()],
                paint: Color::WHITE,
                leave: None,
                any_click_ends: false,
                tray,
            }))
        };
        let mut app = card_app();
        app.insert_resource(Open(None));
        open(&mut app, 1);
        click(&mut app, Go::Open(entry("board")));
        for (open, shows) in [
            (spread(true), true),
            (spread(false), false),
            (Open(None), true),
        ] {
            app.insert_resource(open);
            for _ in 0..3 {
                app.update();
            }
            for panel in [Panel::Card, Panel::Leaf] {
                assert_eq!(read(&mut app, panel).0, shows, "{panel:?}");
            }
        }
        let (_, words) = read(&mut app, Panel::Leaf);
        assert!(
            words.contains(&"The flooded board".to_string()),
            "{words:?}"
        );
    }

    /// `--card` opens a seat's card at a page of it.
    #[test]
    fn a_card_is_opened_at_the_start_at_a_page_of_it() {
        let mut app = card_app();
        app.insert_resource(OpenAtStart(Some((1, Some("knight".into())))));
        for _ in 0..3 {
            app.update();
        }
        assert!(read(&mut app, Panel::Card).0);
        let (shows, words) = read(&mut app, Panel::Leaf);
        assert!(shows && words.contains(&"Knight".to_string()), "{words:?}");
        assert_eq!(app.world().resource::<OpenAtStart>().0, None, "once");
    }

    /// While the book `--card`'s page is in has not come, and where it never does, the card is
    /// open alone, and once closed it stays closed.
    #[test]
    fn a_card_opened_at_the_start_can_be_closed_before_its_page_comes() {
        let mut app = card_app();
        app.insert_resource(Library::default());
        app.insert_resource(OpenAtStart(Some((1, Some("knight".into())))));
        let wait = |app: &mut App| {
            for _ in 0..3 {
                app.update();
            }
        };
        wait(&mut app);
        assert!(read(&mut app, Panel::Card).0);
        assert!(!read(&mut app, Panel::Leaf).0, "there is nothing to read");
        app.world_mut().resource_mut::<SeatCards>().close();
        wait(&mut app);
        assert!(!read(&mut app, Panel::Card).0);
        // Nor does the book open it when it comes after all.
        app.insert_resource(Library::default());
        let mut library = app.world_mut().resource_mut::<Library>();
        library.shelve("g", "guide/book.json", made().book);
        wait(&mut app);
        assert!(!read(&mut app, Panel::Card).0);
    }

    /// A page the book has no more for the seat (its house is taken back) goes away, and stays
    /// away.
    #[test]
    fn a_page_that_is_no_more_is_closed() {
        let mut app = card_app();
        open(&mut app, 1);
        click(&mut app, Go::Open(own("knight")));
        assert!(read(&mut app, Panel::Leaf).0);
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let state = &mut watch.table.as_mut().unwrap().state.state;
        state.ext["view"]["seats"]["1"]["house"] = "none".into();
        for _ in 0..6 {
            app.update();
        }
        assert!(!read(&mut app, Panel::Leaf).0);
        assert_eq!(app.world().resource::<Reading>().place(), None);
        assert!(read(&mut app, Panel::Card).0, "the card is still open");
    }

    /// The bar beside what scrolls is there in the very frame that part is drawn, and in each it
    /// is drawn again in: it does not blink.
    #[test]
    fn the_bar_is_there_as_soon_as_what_it_is_beside() {
        let mut app = card_app();
        // As the layout would: more in it than there is room for.
        let lay_out = |mut areas: Query<&mut ComputedNode, With<Scrolled>>| {
            for mut node in &mut areas {
                node.size = Vec2::splat(100.0);
                node.content_size = Vec2::new(100.0, 300.0);
                node.inverse_scale_factor = 1.0;
            }
        };
        app.add_systems(PostUpdate, lay_out.in_set(UiSystems::Layout));
        let shows = |app: &mut App| {
            let mut marks = app.world_mut().query::<(&More, &Visibility)>();
            let mut of: Vec<Visibility> = marks
                .iter(app.world())
                .filter(|(more, _)| {
                    matches!(more, More::Bar(Panel::Card) | More::Below(Panel::Card))
                })
                .map(|(_, visibility)| *visibility)
                .collect();
            of.dedup();
            of
        };
        app.world_mut()
            .resource_mut::<SeatCards>()
            .toggle("ROOM", 1);
        app.update();
        assert_eq!(shows(&mut app), [Visibility::Inherited]);
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let state = &mut watch.table.as_mut().unwrap().state.state;
        state.ext["view"]["seats"]["1"]["pieces"][0]["cost"] = 2.into();
        app.update();
        assert_eq!(shows(&mut app), [Visibility::Inherited]);
    }

    /// The bar's thumb is cut off where the bar is, as the card slides out from under the board,
    /// and no longer once the bar is not.
    #[test]
    fn a_thumb_is_cut_off_with_its_bar() {
        let mut app = card_app();
        open(&mut app, 1);
        let world = app.world_mut();
        let mut bars = world.query_filtered::<Entity, With<Scrollbar>>();
        let bars: Vec<Entity> = bars.iter(world).collect();
        assert!(!bars.is_empty());
        let clips = |app: &mut App| -> Vec<Option<CalculatedClip>> {
            let world = app.world_mut();
            let mut thumbs =
                world.query_filtered::<Option<&CalculatedClip>, With<ScrollbarThumb>>();
            thumbs.iter(world).map(|clip| clip.cloned()).collect()
        };
        for bar in &bars {
            app.world_mut()
                .entity_mut(*bar)
                .insert(CalculatedClip::FullyClipped);
        }
        app.update();
        assert_eq!(
            clips(&mut app),
            vec![Some(CalculatedClip::FullyClipped); bars.len()]
        );
        for bar in &bars {
            app.world_mut().entity_mut(*bar).remove::<CalculatedClip>();
        }
        app.update();
        assert_eq!(clips(&mut app), vec![None; bars.len()]);
    }

    /// Each watch asks for its game's book once, and another server's game of the same id is
    /// another game: the first server's book is not shown in it.
    #[test]
    fn a_watch_asks_once_and_a_server_has_books_of_its_own() {
        use crate::codex::CodexPlugin;
        use crate::net::session::Problem;
        use crate::net::{Connection, Net, Request, ServerStatus};
        let Made {
            table,
            appearances,
            book,
        } = made();
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, CodexPlugin))
            .insert_resource(net)
            .insert_resource(appearances)
            .insert_resource(ServerStatus {
                server: "one.example".into(),
                connection: Connection::Connecting,
                notices: Vec::new(),
                retry_in: None,
            })
            .init_resource::<WatchStatus>();
        app.update();
        assert_eq!(requests.try_iter().count(), 0, "no game is watched");
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        app.update();
        app.world_mut().resource_mut::<WatchStatus>().set_changed();
        app.update();
        let (g, file) = ("g".to_string(), "guide/book.json".to_string());
        let asked: Vec<Request> = requests.try_iter().collect();
        let wanted = Request::Codex {
            game_def_id: g.clone(),
            file: file.clone(),
        };
        assert_eq!(asked, [wanted]);
        let has = |app: &App| {
            let library = app.world().resource::<Library>();
            library.of("g", "guide/book.json").is_some()
        };
        // One that cannot be read again leaves the one there was.
        for result in [Ok(Box::new(book)), Err(Problem::NotBingle("gone".into()))] {
            let mut library = app.world_mut().resource_mut::<Library>();
            library.arrived(g.clone(), file.clone(), result);
            assert!(has(&app));
        }

        app.world_mut().resource_mut::<ServerStatus>().server = "two.example".into();
        app.world_mut().resource_mut::<WatchStatus>().set_changed();
        app.update();
        assert_eq!(requests.try_iter().count(), 1, "it is asked for there");
        assert!(!has(&app), "the first server's is not its");
    }

    /// Nothing on the card or its leaf says more of itself under the pointer: what lights under
    /// it is what a click opens. The rule on a page has no words on what its timing means.
    #[test]
    fn nothing_on_the_card_waits_for_the_pointer_to_say_more() {
        let mut app = card_app();
        open(&mut app, 1);
        click(&mut app, Go::Open(own("knight")));
        let world = app.world_mut();
        let mut panels = world.query_filtered::<Entity, With<Panel>>();
        let mut left: Vec<Entity> = panels.iter(world).collect();
        assert_eq!(left.len(), 2, "the card and its leaf");
        while let Some(e) = left.pop() {
            let hovers = world.get::<Hovered>(e).is_some();
            assert!(!hovers || world.get::<Button>(e).is_some(), "{e}");
            if let Some(children) = world.get::<Children>(e) {
                left.extend(children.iter());
            }
        }
        // The book's words for what "Action" means.
        for panel in [Panel::Card, Panel::Leaf] {
            let (_, words) = read(&mut app, panel);
            assert!(
                !words.iter().any(|w| w.contains("Once a turn")),
                "{words:?}"
            );
        }
    }

    /// Long words are cut at the end of one of them; names are lettered to fit.
    #[test]
    fn words_are_cut_and_names_fit() {
        let room = 8.0;
        assert_eq!(brief("a few words", 1, room, 1.0), "a few words");
        assert_eq!(
            brief("a few words, and a few more", 1, room, 1.0),
            "a few words\u{2026}"
        );
        assert_eq!(
            brief("a few words, and a few more", 2, room, 1.0),
            "a few words, and a few more",
            "they go into two lines"
        );
        let long = "every one of the many words that nobody will ever read to their end";
        for lines in 1..4 {
            let cut = brief(long, lines, room, 1.0);
            let wide: f32 = cut.chars().map(em).sum();
            assert!(
                cut.ends_with('\u{2026}') && long.starts_with(cut.trim_end_matches('\u{2026}'))
            );
            assert!(wide <= lines as f32 * room, "{cut}");
        }
        assert!(cover_type("Incomprehensibility") < cover_type("Short"));
        assert!(page_type("A name of a goodly length indeed") < page_type("Short"));
    }

    /// A tile's name is on one line for as long as it can be read there, then on two, smaller,
    /// whatever the tile's width.
    #[test]
    fn a_tiles_name_is_on_one_line_while_it_can_be_read() {
        let room = 75.0;
        assert_eq!(tile_type("Pawn", room), (12.5, 1));
        let (smaller, lines) = tile_type("Candle keeper", room);
        assert!(smaller < 12.5 && lines == 1, "{smaller} on {lines}");
        assert_eq!(tile_type("Keeper of the candles", room), (10.5, 2));
        assert_eq!(tile_type("Keeper of the candles", 160.0).1, 1, "a wide one");
        for room in [60.0, 75.0, 90.0, 120.0] {
            for name in ["Moth", "Candle keeper", "Keeper of the candles", "W"] {
                let (size, lines) = tile_type(name, room);
                let wide: f32 = name.chars().map(lettered).sum::<f32>() * size;
                assert!((10.0..=12.5).contains(&size), "{name}");
                assert!(wide <= lines as f32 * room, "{name} in {room}: {wide}");
            }
        }
    }

    /// Short lines lie two to a row, and one long one among them gives each a row.
    #[test]
    fn short_lines_lie_side_by_side() {
        let lines = |all: &[&str]| all.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let gap = 9.0;
        assert_eq!(abreast(&lines(&["By the sea", "In the hills"]), gap), 2);
        let long = "In the hills beyond the sea, where nobody has been";
        assert_eq!(abreast(&lines(&["By the sea", long]), gap), 1);
    }

    /// What a seat holds of another's says whose it is and how many; a way on to a page has its
    /// short name, and its page the whole.
    #[test]
    fn captives_say_whose_they_are_and_ways_on_are_short() {
        let mut app = card_app();
        open(&mut app, 1);
        let (_, words) = read(&mut app, Panel::Card);
        let boy = words.iter().position(|w| w == "Boy").expect("the captive");
        assert_eq!(words[boy + 1..boy + 3], ["South", "\u{d7}2"]);
        assert!(words.contains(&"The board".to_string()), "{words:?}");
        assert!(!words.contains(&"The flooded board".to_string()));
        // Its page has the whole name, and the picture across it says nothing.
        click(&mut app, Go::Open(entry("board")));
        let (_, words) = read(&mut app, Panel::Leaf);
        assert!(
            words.contains(&"The flooded board".to_string()),
            "{words:?}"
        );
    }

    #[test]
    fn on_a_face_of_its_own_the_card_and_its_leaf_have_all_of_it_in_turn() {
        let face = Vec2::new(640.0, 960.0);
        let at = stands_on(face);
        assert!(at.over && at.card == at.leaf);
        assert!(at.card <= face.x && at.card > face.x * 0.9);
        assert!(
            (at.right * 2.0 + at.card - face.x).abs() < 1e-3,
            "in its middle"
        );
        assert!(at.top >= 0.0 && at.top + at.height <= face.y);
        // A page's words are the larger for the room.
        assert!(at.leaf_scale > at.scale * 1.2);
        assert!((at.leaf_scale * LEAF - at.leaf).abs() < 1e-3);
    }
}
