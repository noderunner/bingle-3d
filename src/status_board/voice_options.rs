//! The rest of the voice chat (format 71), which the button after the chat page's voice head
//! opens beside the status board, and puts away: a panel in the board's own frame, at its left
//! and level with the head. In it, shutting everybody out and a key held to talk; everybody
//! else in the call, how they are connected and how loud they are; and the microphones and the
//! speakers to choose among. What each does is `voice_chat.rs`'s, as in the game's panel.

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::LineBreak;
use bevy::ui_widgets::ScrollArea;

use super::chat_page::{PRESS, VoiceArt, emblem, press};
use super::{INK, PLAIN_EDGE, PLAIN_PLAQUE, QUIET};
use crate::browser::{Action, colors};
use crate::fonts::UiFonts;
use crate::panel_art::{BONE, GOLD, sliced};
use crate::voice::PeerState;
use crate::voice::devices::Choice;
use crate::voice_chat::{Person, VoiceAction, VoiceChat, labels};

/// The panel at scale 1: how wide it is, how far its frame's inside is in, and how far it stands
/// from the board's frame.
pub const WIDE: f32 = 320.0;
const IN: f32 = 24.0;
pub const BESIDE: f32 = 8.0;
/// An icon at the head of a line, a toggle's tile, and a list's most height before it scrolls.
const ICON: f32 = 26.0;
const TILE: f32 = 40.0;
const LIST: f32 = 132.0;

/// The look's pictures the panel is drawn with; plain where it has none.
#[derive(Debug, Clone, Default)]
pub(super) struct OptionsArt {
    pub frame: Option<Handle<Image>>,
    pub frame_cut: [f32; 4],
    pub divider: Option<Handle<Image>>,
    /// A tile's plate, and one that is on.
    pub plate: Option<Handle<Image>>,
    pub plate_on: Option<Handle<Image>>,
    pub plate_cut: [f32; 4],
    /// A row's, and the chosen one's.
    pub row: Option<Handle<Image>>,
    pub row_on: Option<Handle<Image>>,
    pub row_cut: [f32; 4],
    pub deafen: Option<Handle<Image>>,
    pub undeafen: Option<Handle<Image>>,
    pub talk: Option<Handle<Image>>,
    pub talk_on: Option<Handle<Image>>,
    pub microphone: Option<Handle<Image>>,
    pub speaker: Option<Handle<Image>>,
    pub quieter: Option<Handle<Image>>,
    pub louder: Option<Handle<Image>>,
}

/// The panel's node, put away: a child of the chat's page, standing to the board's left; or over the
/// page, under the voice chat's head, where there is nothing beside the board (`side::OnFace`).
pub(super) fn node(s: f32, on_face: bool) -> Node {
    let (right, top, margin) = if on_face {
        (px(0), (super::PAGE_PAD + super::chat_page::VOICE) * s, 0.0)
    } else {
        (percent(100), 0.0, (super::PAD + BESIDE) * s)
    };
    Node {
        display: Display::None,
        position_type: PositionType::Absolute,
        right,
        top: px(top),
        width: px(WIDE * s),
        margin: UiRect::right(px(margin)),
        padding: UiRect::all(px(IN * s)),
        flex_direction: FlexDirection::Column,
        row_gap: px(7.0 * s),
        ..default()
    }
}

/// How somebody else in the call is connected, after their name; nothing while all is well.
pub(super) fn state_words(person: &Person) -> &'static str {
    match person.state {
        PeerState::Connected if person.speaking => "speaking",
        PeerState::Connected => "",
        PeerState::Failed => "no connection",
        _ => "connecting…",
    }
}

/// Draws the panel's inside.
pub(super) fn draw(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    art: &VoiceArt,
    voice: &VoiceChat,
    me: u32,
) {
    let s = art.s;
    let look = &art.options;
    title(p, art, None, "VOICE CHAT");
    p.spawn(Node {
        column_gap: px(6.0 * s),
        ..default()
    })
    .with_children(|row| {
        let (icon, words) = if voice.deafened {
            (&look.undeafen, "Deafened")
        } else {
            (&look.deafen, "Deafen")
        };
        let action = VoiceAction::Deafen;
        tile(row, f, art, icon, words, voice.deafened, action);
        let icon = if voice.push_to_talk {
            &look.talk_on
        } else {
            &look.talk
        };
        let action = VoiceAction::PushToTalk;
        tile(
            row,
            f,
            art,
            icon,
            "Hold V to talk",
            voice.push_to_talk,
            action,
        );
    });
    divider(p, art);
    if voice.people.is_empty() {
        words(p, f, s, "Nobody else is in the call yet.", QUIET);
    }
    for (seat, person) in voice.people.iter().filter(|(seat, _)| **seat != me) {
        let volume = voice.volume(&person.name);
        p.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(6.0 * s),
            min_height: px(PRESS * s),
            ..default()
        })
        .with_children(|row| {
            let alpha = if person.state == PeerState::Connected {
                1.0
            } else {
                0.45
            };
            if let Some(seat) = art.seats.get(seat) {
                emblem(row, seat, 22.0 * s, alpha);
            }
            row.spawn(Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|who| {
                words(who, f, s, &person.name, BONE);
                let state = state_words(person);
                if !state.is_empty() {
                    let color = if person.state == PeerState::Failed {
                        colors::WARN
                    } else {
                        QUIET
                    };
                    who.spawn((
                        Text::new(state),
                        f.regular(11.0 * s),
                        TextColor(color),
                        Pickable::IGNORE,
                    ));
                }
            });
            let quieter = VoiceAction::Quieter(person.name.clone());
            let louder = VoiceAction::Louder(person.name.clone());
            press(
                row,
                s,
                look.quieter.clone(),
                "−",
                f,
                Some(Action::Voice(quieter)),
            );
            row.spawn((
                Text::new(format!("{:.0}%", volume * 100.0)),
                f.regular(13.0 * s),
                TextColor(BONE),
                TextLayout::no_wrap().with_justify(Justify::Center),
                Node {
                    width: px(40.0 * s),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            press(
                row,
                s,
                look.louder.clone(),
                "+",
                f,
                Some(Action::Voice(louder)),
            );
        });
    }
    let Some((microphones, speakers)) = &voice.devices else {
        return;
    };
    let lists = [
        (
            "MICROPHONE",
            &look.microphone,
            microphones,
            &voice.microphone,
            true,
        ),
        ("SPEAKER", &look.speaker, speakers, &voice.speaker, false),
    ];
    for (heading, icon, list, chosen, input) in lists {
        divider(p, art);
        title(p, art, icon.as_ref(), heading);
        p.spawn((
            ScrollArea,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3.0 * s),
                max_height: px(LIST * s),
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ))
        .with_children(|rows| {
            let does = |c: Choice| {
                if input {
                    VoiceAction::Microphone(c)
                } else {
                    VoiceAction::Speaker(c)
                }
            };
            let on = matches!(chosen, Choice::Default);
            device(rows, f, art, "Default", on, does(Choice::Default));
            for (one, label) in list.iter().zip(labels(list)) {
                let choice = Choice::Device(one.id.clone());
                device(rows, f, art, &label, *chosen == choice, does(choice));
            }
        });
    }
}

/// A heading, after its icon where it has one.
fn title(p: &mut ChildSpawnerCommands, art: &VoiceArt, icon: Option<&Handle<Image>>, text: &str) {
    let s = art.s;
    p.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(7.0 * s),
        ..default()
    })
    .with_children(|row| {
        if let Some(icon) = icon {
            picture(row, icon, s);
        }
        row.spawn((
            Text::new(text),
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
    });
}

fn picture(p: &mut ChildSpawnerCommands, image: &Handle<Image>, s: f32) {
    p.spawn((
        Node {
            width: px(ICON * s),
            height: px(ICON * s),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(image.clone()),
        Pickable::IGNORE,
    ));
}

fn words(p: &mut ChildSpawnerCommands, f: &UiFonts, s: f32, text: &str, color: Color) {
    p.spawn((
        Text::new(text),
        f.regular(13.0 * s),
        TextColor(color),
        TextLayout {
            linebreak: LineBreak::WordOrCharacter,
            ..default()
        },
        Pickable::IGNORE,
    ));
}

/// The line between two parts: the look's divider, else a plain one.
fn divider(p: &mut ChildSpawnerCommands, art: &VoiceArt) {
    let s = art.s;
    let mut node = p.spawn((
        Node {
            width: percent(100),
            height: px(super::UNDER_HEADING * s),
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    ));
    match &art.options.divider {
        Some(image) => {
            node.insert(ImageNode::new(image.clone()).with_mode(NodeImageMode::Stretch));
        }
        None => {
            node.insert(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)));
            node.entry::<Node>().and_modify(|mut n| n.height = px(1));
        }
    }
}

/// A tile that turns something on and off: its icon and its words, on the look's plate, the
/// chosen one while it is on.
fn tile(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    art: &VoiceArt,
    icon: &Option<Handle<Image>>,
    text: &str,
    on: bool,
    action: VoiceAction,
) {
    let s = art.s;
    let look = &art.options;
    let plate = if on {
        look.plate_on.as_ref().or(look.plate.as_ref())
    } else {
        look.plate.as_ref()
    };
    let mut node = button(p, plate.map(|i| (i, look.plate_cut)), on, s, action);
    node.entry::<Node>().and_modify(move |mut n| {
        n.flex_grow = 1.0;
        n.flex_basis = px(0);
        n.min_width = px(0);
        n.height = px(TILE * s);
        n.padding = UiRect::horizontal(px(9.0 * s));
        n.column_gap = px(6.0 * s);
    });
    node.with_children(|inside| {
        if let Some(icon) = icon {
            picture(inside, icon, s);
        }
        inside.spawn((
            Text::new(text),
            f.semibold(12.5 * s),
            TextColor(if on { GOLD } else { BONE }),
            Pickable::IGNORE,
        ));
    });
}

/// A device to choose, on the look's row, the chosen one's where it is.
fn device(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    art: &VoiceArt,
    label: &str,
    on: bool,
    action: VoiceAction,
) {
    let s = art.s;
    let look = &art.options;
    let plate = if on {
        look.row_on.as_ref().or(look.row.as_ref())
    } else {
        look.row.as_ref()
    };
    let mut node = button(p, plate.map(|i| (i, look.row_cut)), on, s, action);
    node.entry::<Node>().and_modify(move |mut n| {
        n.min_height = px(26.0 * s);
        n.flex_shrink = 0.0;
        n.padding = UiRect::axes(px(11.0 * s), px(4.0 * s));
        n.overflow = Overflow::clip();
    });
    node.with_child((
        Text::new(crate::chat::clean(label, 80)),
        f.regular(12.5 * s),
        TextColor(if on { GOLD } else { BONE }),
        TextLayout {
            linebreak: LineBreak::WordOrCharacter,
            ..default()
        },
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            ..default()
        },
        Pickable::IGNORE,
    ));
}

/// A button on a plate cut in nine, or on a plain one.
fn button<'a>(
    p: &'a mut ChildSpawnerCommands,
    plate: Option<(&Handle<Image>, [f32; 4])>,
    on: bool,
    s: f32,
    action: VoiceAction,
) -> EntityCommands<'a> {
    let mut node = p.spawn((
        super::chat_page::Press {
            pictured: plate.is_some(),
        },
        bevy::ui_widgets::Button,
        bevy::picking::hover::Hovered::default(),
        UiTransform::default(),
        Action::Voice(action),
        crate::browser::acts(),
        Node {
            align_items: AlignItems::Center,
            ..default()
        },
    ));
    match plate {
        Some((image, cut)) => {
            node.insert(sliced(image.clone(), cut, s, Color::WHITE));
        }
        None => {
            node.insert((
                BackgroundColor(PLAIN_PLAQUE),
                BorderColor::all(if on { GOLD } else { PLAIN_EDGE }),
            ));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::all(px(6.0 * s));
            });
        }
    }
    node
}
