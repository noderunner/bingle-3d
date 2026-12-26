//! The status board's chat page (format 48): the game's chat (`chat.rs`'s log, list and field)
//! drawn in the board's art, with the voice chat at its head (`voice_chat.rs`, whose call is the
//! same underneath).
//!
//! `chat.rs` draws the lines into the page's list as it draws its panel's, each through
//! [`line`] here: the seat's emblem, the speaker's name in the seat's paint made light (a
//! spectator's plainly), and what was said in the interface's face; the server's lines
//! quieter. The field is the look's `field` picture, `field_focus` while it has the keyboard,
//! which the chat's tab takes as it is chosen ([`focus_field`]) and Esc gives up. The voice
//! chat's head says whether this client is in the call and who is (each seat's emblem, a ring
//! in its paint round whoever speaks, dimmer while connecting), with buttons to join, leave,
//! mute or unmute, and one that opens the rest beside the board (`voice_options.rs`: each
//! person's volume, deafen, push to talk, the devices).

use std::collections::HashMap;

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::{EditableText, LineBreak, TextCursorStyle};
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, Button, TextInput};

use super::voice_options::{self, OptionsArt};
use super::{
    Board, INK, Making, OnBoard, PAGE_PAD, PLAIN_EDGE, PLAIN_PLAQUE, PageOf, QUIET, Tab, Tabs, tabs,
};
use crate::browser::{Action, colors};
use crate::chat::{self, ChatAction, LineList, Notice, SaidLine, WriteField};
use crate::fonts::UiFonts;
use crate::friends::MESSAGE_MAX;
use crate::net::WatchStatus;
use crate::net::api::ChatLine;
use crate::panel_art::{BONE, GOLD, Raised, made_light_color, sliced};
use crate::voice::PeerState;
use crate::voice_chat::{Phase, VoiceAction, VoiceChat};

/// The voice chat's head, the field and its button, at scale 1.
pub const VOICE: f32 = 44.0;
pub const FIELD: f32 = 34.0;
pub const PRESS: f32 = 28.0;
/// An emblem in the voice chat's head, and the ring round one who speaks.
pub const VOICE_EMBLEM: f32 = 22.0;
/// The mark over this client's own emblem while its microphone is shut.
pub const SHUT_MARK: f32 = 13.0;
pub const SPEAKING: f32 = 30.0;
/// A line's emblem.
pub const LINE_EMBLEM: f32 = 16.0;

pub(super) fn add_systems(app: &mut App) {
    app.init_resource::<More>().add_systems(
        Update,
        (
            focus_field,
            light_field,
            draw_voice,
            breathe_rings,
            light_presses,
        )
            .chain()
            .after(super::build),
    );
}

/// The rest of the voice chat shows, beside the board.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub(crate) struct More(pub bool);

/// What the chat's lines on the board are drawn with: the board's scale and each seat's paint
/// and emblem.
#[derive(Component, Debug, Clone, Default)]
pub(crate) struct LineArt {
    pub s: f32,
    pub seats: HashMap<u32, Seat>,
}

/// A seat as the board draws it beside what it said or did: its paint and its emblem.
#[derive(Debug, Clone)]
pub(crate) struct Seat {
    pub paint: Color,
    pub emblem: Option<Handle<Image>>,
}

/// The board's field, and its pictures at rest and with the keyboard.
#[derive(Component)]
pub(crate) struct BoardField {
    rest: Option<Handle<Image>>,
    focus: Option<Handle<Image>>,
}

/// Where the voice chat's head is drawn, and the rest of it.
#[derive(Component)]
pub(super) struct VoiceSpot;

#[derive(Component)]
pub(super) struct VoiceRest;

/// What the voice chat's head is drawn with, kept on it.
#[derive(Component, Clone)]
pub(super) struct VoiceArt {
    pub(super) s: f32,
    pub(super) face: TextFont,
    head: Option<Handle<Image>>,
    head_cut: [f32; 4],
    join: Option<Handle<Image>>,
    leave: Option<Handle<Image>>,
    mute: Option<Handle<Image>>,
    unmute: Option<Handle<Image>>,
    more: Option<Handle<Image>>,
    speaking: Option<Handle<Image>>,
    pub(super) seats: HashMap<u32, Seat>,
    pub(super) options: OptionsArt,
}

/// A ring round somebody speaking, which breathes in their paint.
#[derive(Component)]
pub(super) struct Ring(Color);

/// A button of the board's pages: a picture, or words on a plain plate.
#[derive(Component)]
pub(crate) struct Press {
    pub pictured: bool,
}

/// One of the seats' things as the board draws it, for a seat: its paint and emblem.
pub(super) fn seats(m: &mut Making, sheet: &super::Sheet) -> HashMap<u32, Seat> {
    sheet
        .plaques
        .iter()
        .map(|p| {
            let emblem = m.look.emblems.get(&p.color).cloned();
            let emblem = emblem.map(|f| (m.picture)(&f));
            (
                p.seat,
                Seat {
                    paint: p.paint,
                    emblem,
                },
            )
        })
        .collect()
}

/// A page's backdrop: the look's `page`, else a plain one.
pub(super) fn backdrop(node: &mut EntityCommands, m: &mut Making) {
    let s = m.s;
    let cut = m.look.tabs.page_cut;
    let page = m.look.tabs.page.clone();
    match m.picture(&page) {
        Some(image) => {
            node.insert(sliced(image, cut, s, Color::WHITE));
        }
        None => {
            node.insert((
                BackgroundColor(Color::srgba(0.05, 0.05, 0.06, 0.55)),
                BorderColor::all(PLAIN_EDGE),
            ));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::all(px(8.0 * s));
            });
        }
    }
}

/// The look's pictures the rest of the voice chat is drawn with: its own icons, on the board's
/// frame, the tabs' plates and the history's rows.
fn options_art(m: &mut Making) -> OptionsArt {
    let (look, chat) = (m.look.clone(), m.look.chat.clone());
    OptionsArt {
        frame: m.picture(&look.frame),
        frame_cut: look.frame_cut,
        divider: m.picture(&look.divider),
        plate: m.picture(&look.tabs.plate),
        plate_on: m.picture(&look.tabs.plate_chosen),
        plate_cut: look.tabs.plate_cut,
        row: m.picture(&look.history.row),
        row_on: m.picture(&look.history.row_chosen),
        row_cut: look.history.row_cut,
        deafen: m.picture(&chat.deafen),
        undeafen: m.picture(&chat.undeafen),
        talk: m.picture(&chat.talk),
        talk_on: m.picture(&chat.talk_on),
        microphone: m.picture(&chat.microphone),
        speaker: m.picture(&chat.speaker),
        quieter: m.picture(&chat.quieter),
        louder: m.picture(&chat.louder),
    }
}

/// The chat's page: the voice chat's head, the lines, why a message was not sent, and the
/// field with its button.
pub(super) fn spawn(
    pages: &mut ChildSpawnerCommands,
    m: &mut Making,
    shown: bool,
    writing: &str,
    seats: HashMap<u32, Seat>,
) {
    let s = m.s;
    let look = m.look.chat.clone();
    let voice = VoiceArt {
        s,
        face: m.face(12.0),
        head: m.picture(&look.voice),
        head_cut: look.voice_cut,
        join: m.picture(&look.join),
        leave: m.picture(&look.leave),
        mute: m.picture(&look.mute),
        unmute: m.picture(&look.unmute),
        more: m.picture(&look.more),
        speaking: m.picture(&look.speaking),
        seats: seats.clone(),
        options: options_art(m),
    };
    let frame = (voice.options.frame.clone(), voice.options.frame_cut);
    let field_rest = m.picture(&look.field);
    let field_focus = m.picture(&look.field_focus);
    let send = m.picture(&look.send);
    let fonts: &UiFonts = m.fonts;
    let on_face = m.on_face;
    let mut page = pages.spawn((
        PageOf(Tab::Chat),
        Node {
            display: tabs::display(shown),
            flex_direction: FlexDirection::Column,
            height: percent(100),
            padding: UiRect::all(px(PAGE_PAD * s)),
            row_gap: px(6.0 * s),
            ..default()
        },
    ));
    backdrop(&mut page, m);
    page.with_children(|page| {
        page.spawn((
            VoiceSpot,
            voice,
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                row_gap: px(4.0 * s),
                ..default()
            },
        ));
        let mut rest = page.spawn((
            VoiceRest,
            Raised::Sheet,
            GlobalZIndex(31),
            voice_options::node(s, on_face),
        ));
        match frame {
            (Some(image), cut) => {
                rest.insert(sliced(image, cut, s, Color::WHITE));
            }
            (None, _) => {
                rest.insert(BackgroundColor(colors::PANEL));
                rest.entry::<Node>().and_modify(move |mut n| {
                    n.border_radius = BorderRadius::all(px(12.0 * s));
                });
            }
        }
        page.spawn((
            LineList,
            chat::list(),
            LineArt { s, seats },
            super::FromBottom,
        ));
        page.spawn((
            Notice,
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                ..default()
            },
        ));
        page.spawn(Node {
            height: px(FIELD * s),
            flex_shrink: 0.0,
            column_gap: px(6.0 * s),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            let mut field = row.spawn((
                WriteField,
                BoardField {
                    rest: field_rest.clone(),
                    focus: field_focus,
                },
                TextInput,
                EditableText {
                    max_characters: Some(MESSAGE_MAX),
                    ..EditableText::new(writing)
                },
                TextCursorStyle {
                    color: BONE,
                    selection_color: GOLD.with_alpha(0.35),
                    unfocused_selection_color: Color::NONE,
                    ..default()
                },
                Hovered::default(),
                fonts.regular(14.0 * s),
                TextColor(BONE),
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    height: percent(100),
                    padding: UiRect::axes(px(10.0 * s), px(7.0 * s)),
                    align_items: AlignItems::Center,
                    overflow: Overflow::clip(),
                    ..default()
                },
                TabIndex(0),
            ));
            field.observe(chat::on_write_key);
            match field_rest {
                Some(image) => {
                    field.insert(sliced(image, look.field_cut, s, Color::WHITE));
                }
                None => {
                    field.insert((
                        BackgroundColor(colors::FIELD),
                        BorderColor::all(colors::FIELD_EDGE),
                    ));
                    field.entry::<Node>().and_modify(move |mut n| {
                        n.border = UiRect::all(px(1));
                        n.border_radius = BorderRadius::all(px(6.0 * s));
                    });
                }
            }
            press(
                row,
                s,
                send,
                "Send",
                fonts,
                Some(Action::Chat(ChatAction::Send)),
            );
        });
    });
}

/// A button of the board's pages, `PRESS` square: its picture, or its words on a plain plate.
/// What it does is its `action`, or an observer of its own.
pub(crate) fn press<'a>(
    p: &'a mut ChildSpawnerCommands,
    s: f32,
    picture: Option<Handle<Image>>,
    words: &str,
    fonts: &UiFonts,
    action: Option<Action>,
) -> EntityCommands<'a> {
    let pictured = picture.is_some();
    let mut node = p.spawn((
        Press { pictured },
        Button,
        Hovered::default(),
        UiTransform::default(),
        Node {
            height: px(PRESS * s),
            min_width: px(PRESS * s),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
    if let Some(action) = action {
        // Done as the panels' buttons do theirs: the browser's, or a module's own observer.
        node.insert((action, crate::browser::acts()));
    }
    match picture {
        Some(image) => {
            node.insert(ImageNode::new(image));
            node.entry::<Node>().and_modify(move |mut n| {
                n.width = px(PRESS * s);
            });
        }
        None => {
            node.insert((BackgroundColor(PLAIN_PLAQUE), BorderColor::all(PLAIN_EDGE)));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::all(px(6.0 * s));
                n.padding = UiRect::horizontal(px(8.0 * s));
            });
            node.with_child((
                Text::new(words),
                fonts.semibold(12.0 * s),
                TextColor(BONE),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
            ));
        }
    }
    node
}

/// How much lighter a button under the pointer is drawn, how far one pressed goes down, and
/// how much is seen of one that cannot be pressed.
pub const PRESS_LIGHT: f32 = 1.12;
pub const PRESS_DOWN: f32 = 1.0;
pub const PRESS_DIM: f32 = 0.45;

/// A button as it is drawn: how light (1 its picture as it is), how far down, how much seen.
pub fn press_look(hovered: bool, pressed: bool, disabled: bool) -> (f32, f32, f32) {
    match (disabled, hovered, pressed) {
        (true, ..) => (1.0, 0.0, PRESS_DIM),
        (false, _, true) => (PRESS_LIGHT, PRESS_DOWN, 1.0),
        (false, true, false) => (PRESS_LIGHT, 0.0, 1.0),
        (false, false, false) => (1.0, 0.0, 1.0),
    }
}

/// A button under the pointer is drawn lighter, pressed a pixel lower, and one that cannot be
/// pressed dim. The look's buttons are whole pictures: nothing is drawn under them.
#[allow(clippy::type_complexity)]
fn light_presses(
    board: Res<Board>,
    mut presses: Query<(
        &Press,
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        &mut UiTransform,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
    )>,
) {
    let s = board.fit.scale;
    for (press, hovered, pressed, disabled, mut transform, image, background) in &mut presses {
        let (light, down, alpha) = press_look(hovered.get(), pressed, disabled);
        let at = Val2::px(0.0, down * s);
        if transform.translation != at {
            transform.translation = at;
        }
        if press.pictured {
            if let Some(mut image) = image {
                let color = Color::linear_rgba(light, light, light, alpha);
                if image.color != color {
                    image.color = color;
                }
            }
        } else if let Some(mut background) = background {
            let color = if light > 1.0 {
                Color::srgba(0.17, 0.17, 0.19, 0.98)
            } else {
                PLAIN_PLAQUE.with_alpha(0.96 * alpha)
            };
            if background.0 != color {
                background.0 = color;
            }
        }
    }
}

/// One line of the chat on the board: the emblem of the seat it was said from, the name in
/// the seat's paint made light (a spectator's plainly) and more about who it is (`tag`), over
/// what was said; the server's lines quieter.
pub(crate) fn line(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    said: &ChatLine,
    art: &LineArt,
    tag: &str,
) {
    let s = art.s;
    let wrapped = TextLayout {
        linebreak: LineBreak::WordOrCharacter,
        ..default()
    };
    let seat = art.seats.get(&said.seat).filter(|_| !said.server);
    let shadow = TextShadow {
        offset: Vec2::splat(1.0 * s),
        color: INK,
    };
    p.spawn((
        SaidLine(said.id),
        Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            row_gap: px(1.0 * s),
            // What its words measure while they are laid out adds nothing to the list's length.
            overflow: Overflow::clip(),
            ..default()
        },
    ))
    .with_children(|block| {
        block
            .spawn(Node {
                column_gap: px(5.0 * s),
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|head| {
                if let Some(seat) = seat {
                    emblem(head, seat, LINE_EMBLEM * s, 1.0);
                }
                let paint = match seat {
                    _ if said.server => QUIET,
                    Some(seat) => made_light_color(seat.paint),
                    None => BONE.with_alpha(0.85),
                };
                head.spawn((
                    Text::new(said.name.clone()),
                    f.semibold(13.0 * s),
                    TextColor(paint),
                    shadow,
                    wrapped,
                ));
                if !tag.is_empty() {
                    head.spawn((
                        Text::new(tag),
                        f.regular(12.0 * s),
                        TextColor(QUIET),
                        wrapped,
                    ));
                }
            });
        let (size, paint) = if said.server {
            (13.0, BONE.with_alpha(0.6))
        } else {
            (14.0, BONE)
        };
        block.spawn((
            Text::new(said.text.clone()),
            f.regular(size * s),
            TextColor(paint),
            shadow,
            wrapped,
        ));
    });
}

/// A seat's emblem `size` across, or a dot of its paint where the look has none, `alpha` seen.
pub(crate) fn emblem(p: &mut ChildSpawnerCommands, seat: &Seat, size: f32, alpha: f32) {
    match &seat.emblem {
        Some(image) => {
            p.spawn((
                Node {
                    width: px(size),
                    height: px(size),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(image.clone()).with_color(Color::WHITE.with_alpha(alpha)),
                Pickable::IGNORE,
            ));
        }
        None => {
            let dot = size * 0.6;
            p.spawn((
                Node {
                    width: px(dot),
                    height: px(dot),
                    margin: UiRect::all(px((size - dot) / 2.0)),
                    border_radius: BorderRadius::MAX,
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(seat.paint),
                Pickable::IGNORE,
            ));
        }
    }
}

/// The chat's tab takes the keyboard for its field as it is chosen, and gives it up as another
/// is; the field built again keeps it.
#[derive(Default)]
struct Keyboard {
    chosen: Tab,
    field: Option<Entity>,
    /// The field is to take it as soon as it stands.
    wanted: bool,
}

fn focus_field(
    tabs: Res<Tabs>,
    face: Res<crate::side::OnFace>,
    fields: Query<Entity, With<BoardField>>,
    focus: Option<ResMut<InputFocus>>,
    mut was: Local<Keyboard>,
) {
    let Some(mut focus) = focus else {
        return;
    };
    let field = fields.iter().next();
    let had = was.field.is_some() && focus.get() == was.field;
    if tabs.chosen != was.chosen {
        // On a slate in the hand a page is looked at, and a click on the field takes the keyboard:
        // taken at once, a headset's would stand before the player at every turn of the tabs.
        was.wanted = tabs.chosen == Tab::Chat && face.0.is_none();
        if tabs.chosen != Tab::Chat && had {
            focus.clear();
        }
    }
    if field != was.field && had {
        was.wanted = true;
    }
    if tabs.chosen != Tab::Chat {
        was.wanted = false;
    }
    if was.wanted
        && let Some(field) = field
    {
        focus.set(field, FocusCause::Navigated);
        was.wanted = false;
    }
    was.chosen = tabs.chosen;
    was.field = field;
}

/// The field's picture: `field_focus` while it has the keyboard, where the look has one; a
/// plain field's edge lit.
fn light_field(
    focus: Option<Res<InputFocus>>,
    mut fields: Query<(
        Entity,
        &BoardField,
        Option<&mut ImageNode>,
        Option<&mut BorderColor>,
    )>,
) {
    for (entity, field, image, border) in &mut fields {
        let focused = focus.as_ref().is_some_and(|f| f.get() == Some(entity));
        if let Some(mut image) = image {
            let want = match (&field.focus, &field.rest) {
                (Some(lit), _) if focused => lit.clone(),
                (_, Some(rest)) => rest.clone(),
                _ => continue,
            };
            if image.image != want {
                image.image = want;
            }
        } else if let Some(mut border) = border {
            let want = if focused { GOLD } else { colors::FIELD_EDGE };
            if border.top != want {
                *border = BorderColor::all(want);
            }
        }
    }
}

/// What the voice chat's head shows, to draw it again only when that changes.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    spot: Entity,
    /// The seat this client plays, if it plays one: only a seat's player is in a call.
    seat: Option<u32>,
    here: bool,
    phase: Phase,
    muted: bool,
    deafened: bool,
    push_to_talk: bool,
    speaking: bool,
    people: Vec<(u32, PeerState, bool)>,
    error: Option<String>,
    more: bool,
    rest: Option<String>,
}

/// Draws the voice chat's head, and the rest of it where it shows.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_voice(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    voice: Option<Res<VoiceChat>>,
    mut more: ResMut<More>,
    fonts: Res<UiFonts>,
    on: Res<OnBoard>,
    spot: Query<(Entity, &VoiceArt), With<VoiceSpot>>,
    mut rest: Query<(Entity, &mut Node), With<VoiceRest>>,
    mut was: Local<Option<Shown>>,
) {
    let (Ok((spot, art)), Some(voice), Some(table)) = (spot.single(), voice, &watch.table) else {
        *was = None;
        return;
    };
    if !on.0 {
        return;
    }
    let seat = table.yours().map(|s| s.seat);
    let here = voice.phase != Phase::Off && voice.room == table.room_code;
    if !here && more.0 {
        more.0 = false;
    }
    let shown = Shown {
        spot,
        seat,
        here,
        phase: voice.phase,
        muted: voice.muted,
        deafened: voice.deafened,
        push_to_talk: voice.push_to_talk,
        speaking: voice.speaking && voice.mic_open(),
        people: voice
            .people
            .iter()
            .map(|(seat, p)| (*seat, p.state, p.speaking))
            .collect(),
        error: voice.error.clone(),
        more: more.0,
        // The rest shows each person's volume, and the devices.
        rest: more.0.then(|| {
            format!(
                "{:?}{:?}{:?}{:?}",
                voice.volumes, voice.devices, voice.microphone, voice.speaker
            )
        }),
    };
    if was.as_ref() == Some(&shown) {
        return;
    }
    let s = art.s;
    let art = art.clone();
    let f = &*fonts;
    commands.entity(spot).despawn_related::<Children>();
    if let Some(seat) = seat {
        commands.entity(spot).with_children(|p| {
            head(p, f, &art, &voice, seat, here);
            if let Some(error) = &voice.error {
                p.spawn((
                    Text::new(error.clone()),
                    f.regular(12.0 * s),
                    TextColor(colors::WARN),
                ));
            }
        });
    }
    if let Ok((rest, mut node)) = rest.single_mut() {
        let want = if shown.more {
            Display::Flex
        } else {
            Display::None
        };
        node.display = want;
        commands.entity(rest).despawn_related::<Children>();
        if shown.more {
            commands.entity(rest).with_children(|p| {
                voice_options::draw(p, f, &art, &voice, seat.unwrap_or(0));
            });
        }
    }
    *was = Some(shown);
}

/// The voice chat's head: whether this client is in the call, who is, and its buttons.
fn head(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    art: &VoiceArt,
    voice: &VoiceChat,
    me: u32,
    here: bool,
) {
    let s = art.s;
    let mut node = p.spawn((
        Node {
            height: px(VOICE * s),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(8.0 * s),
            padding: UiRect::horizontal(px(10.0 * s)),
            ..default()
        },
        Raised::Plate,
    ));
    match &art.head {
        Some(image) => {
            node.insert(sliced(image.clone(), art.head_cut, s, Color::WHITE));
        }
        None => {
            node.insert((BackgroundColor(PLAIN_PLAQUE), BorderColor::all(PLAIN_EDGE)));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::all(px(8.0 * s));
            });
        }
    }
    node.with_children(|row| {
        row.spawn((
            Text::new("VOICE"),
            art.face.clone(),
            TextColor(GOLD),
            TextLayout::no_wrap(),
            bevy::text::LetterSpacing::Px(0.8 * s),
            TextShadow {
                offset: Vec2::splat(1.2 * s),
                color: INK,
            },
            Pickable::IGNORE,
        ));
        row.spawn(Node {
            flex_grow: 1.0,
            min_width: px(0),
            align_items: AlignItems::Center,
            column_gap: px(3.0 * s),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|who| {
            let words = |who: &mut ChildSpawnerCommands, text: &str| {
                who.spawn((
                    Text::new(text),
                    f.regular(13.0 * s),
                    TextColor(QUIET),
                    TextLayout::no_wrap(),
                    Pickable::IGNORE,
                ));
            };
            if !here {
                words(who, "Not in the call");
                return;
            }
            if voice.phase == Phase::Joining {
                words(who, "Joining…");
                return;
            }
            let mine = (voice.speaking && voice.mic_open(), !voice.mic_open(), false);
            person(who, art, me, mine);
            for (seat, p) in &voice.people {
                let dim = p.state != PeerState::Connected;
                person(who, art, *seat, (p.speaking && !dim, false, dim));
            }
        });
        let voice_press = |row: &mut ChildSpawnerCommands,
                           picture: &Option<Handle<Image>>,
                           words: &str,
                           action: VoiceAction| {
            press(
                row,
                s,
                picture.clone(),
                words,
                f,
                Some(Action::Voice(action)),
            );
        };
        if !here {
            voice_press(row, &art.join, "Join", VoiceAction::Join);
            return;
        }
        if voice.phase == Phase::In {
            let (picture, words) = if voice.muted {
                (&art.unmute, "Unmute")
            } else {
                (&art.mute, "Mute")
            };
            voice_press(row, picture, words, VoiceAction::Mute);
        }
        voice_press(row, &art.leave, "Leave", VoiceAction::Leave);
        if voice.phase == Phase::In {
            press(row, s, art.more.clone(), "More", f, None).observe(toggle_more);
        }
    });
}

/// Somebody in the call: their seat's emblem, a ring round it in their paint while they speak,
/// a mark while this client's microphone is shut, dimmer while they connect.
fn person(
    p: &mut ChildSpawnerCommands,
    art: &VoiceArt,
    seat: u32,
    (speaking, shut, dim): (bool, bool, bool),
) {
    let s = art.s;
    let Some(look) = art.seats.get(&seat) else {
        return;
    };
    let alpha = if dim { 0.45 } else { 1.0 };
    p.spawn(Node {
        width: px(SPEAKING * s),
        height: px(SPEAKING * s),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|spot| {
        if speaking {
            let paint = made_light_color(look.paint);
            let mut ring = spot.spawn((
                Ring(paint),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(SPEAKING * s),
                    height: px(SPEAKING * s),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            match &art.speaking {
                Some(image) => {
                    ring.insert(ImageNode::new(image.clone()).with_color(paint));
                }
                None => {
                    ring.insert(BorderColor::all(paint));
                    ring.entry::<Node>().and_modify(move |mut n| {
                        n.border = UiRect::all(px(2.0 * s));
                        n.border_radius = BorderRadius::MAX;
                    });
                }
            }
        }
        let faded = Seat {
            paint: look.paint.with_alpha(alpha),
            emblem: look.emblem.clone(),
        };
        emblem(spot, &faded, VOICE_EMBLEM * s, alpha);
        if shut {
            // The look's `unmute`, small over the emblem's lower right; else a red dot.
            match &art.unmute {
                Some(image) => {
                    spot.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(-2.0 * s),
                            bottom: px(-2.0 * s),
                            width: px(SHUT_MARK * s),
                            height: px(SHUT_MARK * s),
                            ..default()
                        },
                        ImageNode::new(image.clone()),
                        Pickable::IGNORE,
                    ));
                }
                None => {
                    spot.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(1.0 * s),
                            bottom: px(1.0 * s),
                            width: px(9.0 * s),
                            height: px(9.0 * s),
                            border: UiRect::all(px(1.0 * s)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(colors::WARN),
                        BorderColor::all(INK),
                        Pickable::IGNORE,
                    ));
                }
            }
        }
    });
}

/// Opens the rest of the voice chat beside the board, with the devices there are now, or puts
/// it away.
fn toggle_more(_: On<Activate>, mut more: ResMut<More>, voice: Option<ResMut<VoiceChat>>) {
    more.0 = !more.0;
    if let Some(mut voice) = voice {
        voice.show_devices(more.0);
    }
}

/// A ring round somebody speaking breathes.
fn breathe_rings(
    time: Res<Time>,
    mut rings: Query<(&Ring, Option<&mut ImageNode>, Option<&mut BorderColor>)>,
) {
    let t = time.elapsed_secs();
    let b = 0.5 + 0.5 * (t * std::f32::consts::TAU / 1.2).sin();
    for (ring, image, border) in &mut rings {
        let paint = ring.0.with_alpha(0.55 + 0.45 * b);
        if let Some(mut image) = image {
            image.color = paint;
        } else if let Some(mut border) = border {
            *border = BorderColor::all(paint);
        }
    }
}
