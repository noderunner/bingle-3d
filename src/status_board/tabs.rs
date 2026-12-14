//! The status board's tabs (format 48): the seats' plaques, the game's chat and its history,
//! each a page under a row of tabs in the look's art (`[status.tabs]`), one shown at a time.
//!
//! Which tab shows is what `chat.rs` and `history.rs` say is open ([`follow`]): T and H, `--chat`
//! and `--at-ply` open their tabs as they opened their panels, and a click on a tab opens or
//! closes them ([`choose`]). The chat's tab counts the lines not read on its badge; a line that
//! arrives changes no tab. The tab chosen pops a little as it is chosen, as a figure that
//! changed does, and is lit; nothing of it waits on the motion.
//!
//! [`Tab::of`] and [`badge_words`] have no Bevy in them.

use std::collections::HashMap;

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use super::chat_page::Seat;
use super::{BREATH, Board, INK, Making, OnBoard, PLAIN_EDGE, PLAIN_PLAQUE, TAB_GAP, TABS, pop};
use crate::chat::GameChat;
use crate::history::Page;
use crate::net::{LookBack, Net, WatchStatus};
use crate::panel_art::{BONE, GOLD, sliced};
use crate::words_card::{Saying, Words};

/// A page of the status board.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    /// The seats' plaques.
    #[default]
    Seats,
    /// The game's chat, and its voice chat.
    Chat,
    /// The game's moves.
    History,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Seats, Tab::Chat, Tab::History];

    /// What the tab says.
    pub fn word(self) -> &'static str {
        match self {
            Tab::Seats => "Seats",
            Tab::Chat => "Chat",
            Tab::History => "History",
        }
    }

    /// What the card of words says of it: the key that opens it.
    pub fn said(self) -> &'static str {
        match self {
            Tab::Seats => "The seats",
            Tab::Chat => "The game's chat (T)",
            Tab::History => "The game's moves (H)",
        }
    }

    /// The tab that shows, from whether the chat and the history are open (no more than one
    /// is: `side::one_at_a_time`).
    pub fn of(chat_open: bool, history_open: bool) -> Tab {
        if chat_open {
            Tab::Chat
        } else if history_open {
            Tab::History
        } else {
            Tab::Seats
        }
    }
}

/// The tab chosen, and the chat's lines not read, which its tab counts.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Tabs {
    pub chosen: Tab,
    pub unread: usize,
}

/// What a badge says of `unread` lines: none for none, and no more than two figures.
pub fn badge_words(unread: usize) -> Option<String> {
    match unread {
        0 => None,
        1..=9 => Some(unread.to_string()),
        _ => Some("9+".to_string()),
    }
}

pub(super) fn add_systems(app: &mut App) {
    app.add_systems(
        Update,
        (light_tabs, seats_icon, count_unread, pop_tabs)
            .chain()
            .after(super::build),
    );
    app.add_systems(PostUpdate, fit_words.after(bevy::ui::UiSystems::Layout))
        .add_systems(Update, say.in_set(crate::words_card::Say));
}

/// Follows what is open: the chat's tab while the chat is, the history's while it is.
pub(super) fn follow(
    on: Res<OnBoard>,
    chat: Option<Res<GameChat>>,
    back: Option<Res<LookBack>>,
    mut tabs: ResMut<Tabs>,
) {
    let (chosen, unread) = if on.0 {
        let chat_open = chat.as_ref().is_some_and(|c| c.open);
        let history_open = back.as_ref().is_some_and(|b| b.open);
        let unread = chat.as_ref().map_or(0, |c| c.unread());
        (Tab::of(chat_open, history_open), unread)
    } else {
        (Tab::Seats, 0)
    };
    tabs.set_if_neq(Tabs { chosen, unread });
}

/// The row of tabs.
#[derive(Component)]
pub(super) struct TabRow;

/// A tab, and the pictures it is drawn with in each of its states.
#[derive(Component, Debug, Clone)]
pub(super) struct TabButton {
    pub tab: Tab,
    plate: Option<Handle<Image>>,
    hover: Option<Handle<Image>>,
    chosen: Option<Handle<Image>>,
    /// How the tab was drawn last: chosen, under the pointer.
    drawn: Option<(bool, bool)>,
}

/// A tab's word and icon, which are lit as the tab is chosen.
#[derive(Component)]
pub(super) struct TabWord(Tab);

#[derive(Component)]
pub(super) struct TabIcon(Tab);

/// The seats' tab's icon: the look's, or while another tab is chosen the emblem of the seat the
/// game waits for, which breathes, so whose turn it is shows whatever page does.
#[derive(Component)]
pub(super) struct SeatsIcon {
    rest: Option<Handle<Image>>,
    emblems: HashMap<u32, Handle<Image>>,
}

/// The chat's badge, and the count on it.
#[derive(Component)]
pub(super) struct Badge;

#[derive(Component)]
pub(super) struct BadgeCount;

/// A tab chosen just now pops: how long ago.
#[derive(Component)]
pub(super) struct TabPop(f32);

/// How a tab's word reads at rest, and its icon.
const WORD_RESTING: f32 = 0.8;
const ICON_RESTING: f32 = 0.7;

/// How large a tab's icon and word are, and the badge, at scale 1.
pub const TAB_ICON: f32 = 22.0;
/// How far in a tab's icon stands, and its word after it.
pub const TAB_INSET: f32 = 10.0;
pub const TAB_ICON_GAP: f32 = 6.0;
/// How far in a tab's word stands from each end where it has no icon.
pub const PLAIN_INSET: f32 = 8.0;
pub const TAB_TYPE: f32 = 12.0;
/// How far apart a tab's letters are, at scale 1.
pub const TAB_SPACING: f32 = 0.6;
pub const BADGE: f32 = 20.0;
pub const BADGE_TYPE: f32 = 12.0;

/// The row of tabs, under the heading: each tab's plate, its icon and its word, and the chat's
/// badge, drawn as `chosen` is chosen; the seats' emblems for the seats' tab's icon.
pub(super) fn row(
    b: &mut ChildSpawnerCommands,
    m: &mut Making,
    chosen: Tab,
    seats: &HashMap<u32, Seat>,
) {
    let emblems: HashMap<u32, Handle<Image>> = seats
        .iter()
        .filter_map(|(seat, s)| s.emblem.clone().map(|e| (*seat, e)))
        .collect();
    let s = m.s;
    let look = m.look.tabs.clone();
    let plate = m.picture(&look.plate);
    let hover = m.picture(&look.plate_hover);
    let chosen_plate = m.picture(&look.plate_chosen);
    let badge = m.picture(&look.badge);
    let icons = [
        m.picture(&look.seats),
        m.picture(&look.chat),
        m.picture(&look.history),
    ];
    let word_font = m.face(TAB_TYPE);
    let badge_font = m.face(BADGE_TYPE);
    b.spawn((
        TabRow,
        Node {
            height: px(TABS * s),
            flex_shrink: 0.0,
            column_gap: px(TAB_GAP * s),
            ..default()
        },
    ))
    .with_children(|row| {
        for (tab, icon) in Tab::ALL.into_iter().zip(icons) {
            // With an icon, it stands 10 px in and the word after it; words alone are centred.
            let pictured = icon.is_some() || (tab == Tab::Seats && !emblems.is_empty());
            let (justify, inset) = if pictured {
                (JustifyContent::FlexStart, TAB_INSET)
            } else {
                (JustifyContent::Center, PLAIN_INSET)
            };
            let mut node = row.spawn((
                TabButton {
                    tab,
                    plate: plate.clone(),
                    hover: hover.clone(),
                    chosen: chosen_plate.clone(),
                    drawn: None,
                },
                Button,
                Hovered::default(),
                UiTransform::default(),
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: percent(100),
                    align_items: AlignItems::Center,
                    justify_content: justify,
                    column_gap: px(TAB_ICON_GAP * s),
                    padding: UiRect::horizontal(px(inset * s)),
                    ..default()
                },
                Outline::new(px(1.5 * s), px(0), Color::NONE),
                observe(choose),
            ));
            match &plate {
                Some(image) => {
                    node.insert(sliced(image.clone(), look.plate_cut, s, Color::WHITE));
                }
                None => {
                    node.insert((BackgroundColor(PLAIN_PLAQUE), BorderColor::all(PLAIN_EDGE)));
                    node.entry::<Node>().and_modify(move |mut n| {
                        n.border = UiRect::all(px(1));
                        n.border_radius = BorderRadius::all(px(6.0 * s));
                    });
                }
            }
            node.with_children(|t| {
                if tab == Tab::Seats && (icon.is_some() || !emblems.is_empty()) {
                    let first = icon.clone().or_else(|| emblems.values().next().cloned());
                    t.spawn((
                        SeatsIcon {
                            rest: icon.clone(),
                            emblems: emblems.clone(),
                        },
                        Node {
                            display: if icon.is_some() {
                                Display::Flex
                            } else {
                                Display::None
                            },
                            width: px(TAB_ICON * s),
                            height: px(TAB_ICON * s),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        ImageNode::new(first.unwrap_or_default())
                            .with_color(Color::WHITE.with_alpha(icon_alpha(tab == chosen))),
                        Pickable::IGNORE,
                    ));
                } else if let Some(icon) = icon {
                    t.spawn((
                        TabIcon(tab),
                        Node {
                            width: px(TAB_ICON * s),
                            height: px(TAB_ICON * s),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        ImageNode::new(icon)
                            .with_color(Color::WHITE.with_alpha(icon_alpha(tab == chosen))),
                        Pickable::IGNORE,
                    ));
                }
                t.spawn((
                    TabWord(tab),
                    Text::new(tab.word().to_uppercase()),
                    word_font.clone(),
                    TextColor(word_paint(tab == chosen, false)),
                    TextLayout::no_wrap(),
                    bevy::text::LetterSpacing::Px(TAB_SPACING * s),
                    TextShadow {
                        offset: Vec2::splat(1.2 * s),
                        color: INK,
                    },
                    Pickable::IGNORE,
                ));
                if tab == Tab::Chat {
                    badge_node(t, s, badge.clone(), badge_font.clone());
                }
            });
        }
    });
}

/// The chat's badge, over the top edge of its tab at its right: hidden while nothing is unread.
fn badge_node(
    t: &mut ChildSpawnerCommands,
    s: f32,
    picture: Option<Handle<Image>>,
    font: TextFont,
) {
    let mut badge = t.spawn((
        Badge,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: px(BADGE * s),
            height: px(BADGE * s),
            right: px((6.0 - BADGE / 2.0) * s),
            top: px(-BADGE / 2.0 * s),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        UiTransform::default(),
        Pickable::IGNORE,
    ));
    match picture {
        Some(image) => {
            badge.insert(ImageNode::new(image));
        }
        None => {
            badge.insert((
                BackgroundColor(Color::srgb(0.62, 0.12, 0.10)),
                BorderColor::all(GOLD),
            ));
            badge.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::MAX;
            });
        }
    }
    badge.with_children(|b| {
        b.spawn((
            BadgeCount,
            Text::new(""),
            font,
            TextColor(BONE),
            TextLayout::no_wrap(),
            TextShadow {
                offset: Vec2::splat(1.0 * s),
                color: INK,
            },
            Pickable::IGNORE,
        ));
    });
}

/// A tab's word: gold while it is chosen, else bone, a little faded.
fn word_paint(chosen: bool, pointed: bool) -> Color {
    if chosen {
        GOLD
    } else if pointed {
        BONE
    } else {
        BONE.with_alpha(WORD_RESTING)
    }
}

/// How much of a tab's icon is seen: all of it while it is chosen or pointed at.
fn icon_alpha(chosen: bool) -> f32 {
    if chosen { 1.0 } else { ICON_RESTING }
}

/// Whether a page shows: the chosen tab's.
pub(super) fn display(shown: bool) -> Display {
    if shown { Display::Flex } else { Display::None }
}

/// A click on a tab opens its page: the chat's, the history's, or the seats' (which closes
/// them). One chosen already stays as it is.
fn choose(
    activate: On<Activate>,
    buttons: Query<&TabButton>,
    net: Option<Res<Net>>,
    watch: Option<ResMut<WatchStatus>>,
    chat: Option<ResMut<GameChat>>,
    back: Option<ResMut<LookBack>>,
    page: Option<ResMut<Page>>,
) {
    let (Ok(button), Some(net), Some(mut watch), Some(mut chat), Some(mut back), Some(mut page)) =
        (buttons.get(activate.entity), net, watch, chat, back, page)
    else {
        return;
    };
    match button.tab {
        Tab::Seats => {
            if chat.open {
                chat.show(&net, false);
            }
            if back.open {
                back.show(&net, &mut watch, false);
            }
        }
        Tab::Chat => {
            if !chat.open {
                chat.show(&net, true);
            }
        }
        Tab::History => {
            if !back.open {
                page.0 = None;
                back.show(&net, &mut watch, true);
            }
        }
    }
}

/// Each tab as it stands: chosen, under the pointer, or at rest; and the pages, the chosen
/// tab's shown.
#[allow(clippy::type_complexity)]
fn light_tabs(
    mut commands: Commands,
    tabs: Res<Tabs>,
    mut buttons: Query<(
        Entity,
        &mut TabButton,
        &Hovered,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
        &mut Outline,
    )>,
    mut words: Query<(&TabWord, &mut TextColor)>,
    mut icons: Query<(&TabIcon, &mut ImageNode), Without<TabButton>>,
    mut pages: Query<(&super::PageOf, &mut Node)>,
) {
    let mut pointed = Vec::new();
    for (entity, mut button, hovered, image, background, mut outline) in &mut buttons {
        let chosen = button.tab == tabs.chosen;
        let state = (chosen, hovered.get());
        if state.1 {
            pointed.push(button.tab);
        }
        if button.drawn == Some(state) {
            continue;
        }
        if button.drawn.is_some_and(|(was, _)| !was) && chosen {
            commands.entity(entity).insert(TabPop(0.0));
        }
        button.drawn = Some(state);
        let picture = match state {
            (true, _) => button.chosen.clone().or(button.plate.clone()),
            (false, true) => button.hover.clone().or(button.plate.clone()),
            (false, false) => button.plate.clone(),
        };
        if let (Some(mut image), Some(picture)) = (image, picture) {
            if image.image != picture {
                image.image = picture;
            }
            // A plate with no picture of its own for the pointer is lit a little.
            let lit = state == (false, true) && button.hover.is_none();
            image.color = if lit {
                Color::srgb(1.0, 0.96, 0.86)
            } else if !chosen && button.chosen.is_some() {
                Color::srgb(0.88, 0.88, 0.88)
            } else {
                Color::WHITE
            };
        } else if let Some(mut background) = background {
            background.0 = match state {
                (true, _) => Color::srgba(0.16, 0.15, 0.14, 0.98),
                (false, true) => Color::srgba(0.14, 0.15, 0.17, 0.98),
                (false, false) => PLAIN_PLAQUE,
            };
        }
        // Chosen, with no picture of its own for that: a line of gold round it.
        outline.color = if chosen && button.chosen.is_none() {
            GOLD
        } else {
            Color::NONE
        };
    }
    for (word, mut color) in &mut words {
        let want = word_paint(word.0 == tabs.chosen, pointed.contains(&word.0));
        if color.0 != want {
            color.0 = want;
        }
    }
    for (icon, mut image) in &mut icons {
        let lit = icon.0 == tabs.chosen || pointed.contains(&icon.0);
        let want = Color::WHITE.with_alpha(icon_alpha(lit));
        if image.color != want {
            image.color = want;
        }
    }
    for (page, mut node) in &mut pages {
        let want = display(page.0 == tabs.chosen);
        if node.display != want {
            node.display = want;
        }
    }
}

/// How much room a tab leaves its word, in logical pixels, at the board's scale `s`: its width
/// less the icon's inset and the icon and the gap after it, where it has one, and as much again
/// before its right end; words alone keep the plain inset at each end.
pub fn word_room(tab_width: f32, pictured: bool, s: f32) -> f32 {
    if pictured {
        tab_width - (TAB_INSET + TAB_ICON + TAB_ICON_GAP + TAB_INSET) * s
    } else {
        tab_width - 2.0 * PLAIN_INSET * s
    }
}

/// The share of their size the tabs' words are set at so that the widest fits: 1 where every
/// one does. Each is `(width, room)`, in the same pixels.
pub fn word_fit(words: impl IntoIterator<Item = (f32, f32)>) -> f32 {
    words
        .into_iter()
        .filter(|(width, room)| *width > 0.0 && *width > room + 0.5)
        .map(|(width, room)| (room / width).max(0.5))
        .fold(1.0, f32::min)
}

/// The tabs' words at one size that every tab's fits at, never nearer a tab's right end than its
/// icon stands from its left: set at the board's size, they are made smaller together, once laid
/// out, where the widest would not fit. Nothing is ever clipped.
#[allow(clippy::type_complexity)]
fn fit_words(
    board: Res<Board>,
    tabs: Query<(&ComputedNode, &Children), With<TabButton>>,
    shown: Query<&Node, Or<(With<TabIcon>, With<SeatsIcon>)>>,
    mut words: Query<(&ComputedNode, &mut TextFont), With<TabWord>>,
) {
    let s = board.fit.scale;
    let mut sizes = Vec::new();
    for (tab, children) in &tabs {
        let k = tab.inverse_scale_factor;
        let pictured = children
            .iter()
            .any(|c| shown.get(c).is_ok_and(|n| n.display != Display::None));
        for child in children.iter() {
            if let Ok((word, _)) = words.get(child) {
                sizes.push((word.size.x * k, word_room(tab.size.x * k, pictured, s)));
            }
        }
    }
    let fit = word_fit(sizes);
    if fit >= 1.0 {
        return;
    }
    for (_, mut font) in &mut words {
        if let bevy::text::FontSize::Px(size) = font.font_size {
            font.font_size = bevy::text::FontSize::Px(size * fit);
        }
    }
}

/// The seats' tab's icon: the emblem of the seat the game waits for while another tab is
/// chosen, breathing; else the look's icon.
fn seats_icon(
    time: Res<Time>,
    tabs: Res<Tabs>,
    board: Res<Board>,
    mut icons: Query<(&SeatsIcon, &mut ImageNode, &mut Node)>,
) {
    let waiting = board
        .sheet
        .as_ref()
        .and_then(|s| s.plaques.iter().find(|p| p.on_impulse))
        .map(|p| p.seat)
        .filter(|_| tabs.chosen != Tab::Seats);
    let breath = 0.5 + 0.5 * (time.elapsed_secs() * std::f32::consts::TAU / BREATH).sin();
    for (icon, mut image, mut node) in &mut icons {
        let (picture, alpha) = match waiting.and_then(|seat| icon.emblems.get(&seat)) {
            Some(emblem) => (Some(emblem.clone()), 0.75 + 0.25 * breath),
            None => (icon.rest.clone(), icon_alpha(tabs.chosen == Tab::Seats)),
        };
        let display = if picture.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(picture) = picture
            && image.image != picture
        {
            image.image = picture;
        }
        let color = Color::WHITE.with_alpha(alpha);
        if image.color != color {
            image.color = color;
        }
    }
}

/// The badge on the chat's tab: how many lines are not read, popping as it rises.
fn count_unread(
    mut commands: Commands,
    tabs: Res<Tabs>,
    mut badges: Query<(Entity, &mut Node), With<Badge>>,
    mut counts: Query<&mut Text, With<BadgeCount>>,
    mut was: Local<usize>,
) {
    let words = badge_words(tabs.unread);
    for (entity, mut node) in &mut badges {
        let want = if words.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != want {
            node.display = want;
        }
        if tabs.unread > *was {
            commands.entity(entity).insert(TabPop(0.0));
        }
    }
    let words = words.unwrap_or_default();
    for mut text in &mut counts {
        if text.0 != words {
            text.0.clone_from(&words);
        }
    }
    *was = tabs.unread;
}

/// A tab chosen, or a badge whose count rose, grows quickly and settles: the board's pop.
fn pop_tabs(
    mut commands: Commands,
    time: Res<Time>,
    mut popping: Query<(Entity, &mut TabPop, &mut UiTransform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut t, mut transform) in &mut popping {
        t.0 += dt;
        // Twice the board's pace: a tab is chosen with a click.
        match pop(2.0 * t.0) {
            // A tab is wider than a figure: it grows less.
            Some((grown, _)) => transform.scale = Vec2::splat(1.0 + (grown - 1.0) * 0.25),
            None => {
                transform.scale = Vec2::ONE;
                commands.entity(entity).remove::<TabPop>();
            }
        }
    }
}

/// The pointer over a tab says what it is, and the chat's how many lines are new.
fn say(tabs: Query<(&TabButton, &Hovered)>, unread: Res<Tabs>, mut saying: ResMut<Saying>) {
    for (button, hovered) in &tabs {
        if hovered.get() {
            let new = match unread.unread {
                0 => String::new(),
                1 => "1 new line".to_string(),
                n => format!("{n} new lines"),
            };
            let new = if button.tab == Tab::Chat {
                new
            } else {
                String::new()
            };
            saying.0 = Some(Words::plain(button.tab.said().to_string(), new));
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_shown_is_whichever_is_open() {
        assert_eq!(Tab::of(false, false), Tab::Seats);
        assert_eq!(Tab::of(true, false), Tab::Chat);
        assert_eq!(Tab::of(false, true), Tab::History);
    }

    #[test]
    fn every_tabs_word_fits_at_one_size() {
        // A tab 101.3 wide at 1080p leaves a word after its icon 53.3, with 10 to its end.
        assert!((word_room(101.3, true, 1.0) - 53.3).abs() < 0.01);
        assert!((word_room(101.3, false, 1.0) - 85.3).abs() < 0.01);
        assert!((word_room(86.1, true, 0.85) - 45.3).abs() < 0.01);
        // All fit: as they are.
        assert_eq!(word_fit([(40.0, 53.3), (30.0, 53.3), (53.0, 53.3)]), 1.0);
        // The widest is too wide: all are set smaller, so that it fits.
        let fit = word_fit([(40.0, 53.3), (60.0, 53.3)]);
        assert!((fit - 53.3 / 60.0).abs() < 1e-6);
        // Half a pixel over is not worth a smaller face; never smaller than half.
        assert_eq!(word_fit([(53.7, 53.3)]), 1.0);
        assert_eq!(word_fit([(200.0, 53.3)]), 0.5);
        // A word not laid out yet says nothing.
        assert_eq!(word_fit([(0.0, 53.3)]), 1.0);
    }

    #[test]
    fn a_badge_says_no_more_than_two_figures() {
        assert_eq!(badge_words(0), None);
        assert_eq!(badge_words(1).as_deref(), Some("1"));
        assert_eq!(badge_words(9).as_deref(), Some("9"));
        assert_eq!(badge_words(10).as_deref(), Some("9+"));
        assert_eq!(badge_words(300).as_deref(), Some("9+"));
    }
}
