//! The action panel drawn in a look's own art, for a game whose look has `[action_panel.bar]`
//! (appearance format 47): the bar along the window's bottom in a frame of the look's with a
//! crest over its middle, each choice a tile of carved stone, a cost on a coin, the row of
//! choices an icon opens on a ledge over the bar, and the move sent by a seal. **What the panel
//! shows and what a click does are `action_panel.rs`'s** ([`Now`], [`SlotOf`], `on_press`):
//! this draws them, and moves them.
//!
//! - **The bar moves with the turn** ([`BarMotion`]): it rises into place as the player's turn
//!   begins and the crest's eye opens in their paint, and it settles lower and dimmer, the eye
//!   shut, while another seat plays. Never at once: everything here eases towards where it is
//!   going, frame by frame.
//! - **A tile is a thing of its own** ([`Tile`], by its `Key`), kept while it shows and changed
//!   in place, so its motion goes on: a new one fades and slides in, several one after another,
//!   the bar making room for one that comes among others (a bar or a row new as a whole is laid
//!   out at once, its tiles coming in their places); one that goes fades and the bar closes up
//!   after it, the first of a line within it ([`room_margins`]). [`Motion`]
//!   is where it is in each, [`step`] moves it on and [`drawn`] says how it is drawn: may be
//!   chosen (bright), may not (dim and cold, no paint), pointed at (lifted and glowing in the
//!   seat's paint made light), chosen (popping once, then a light running round it:
//!   `panel_art::RunningLight`), pressed (sunk). Nothing waits on a motion: a tile is clicked
//!   wherever it is in it.
//! - **The seal** is the bar's last, whenever the bar shows: quiet until the move may be sent,
//!   then breathing in the player's paint, flashing as the move goes.
//! - **The row of choices** stands on a ledge over the bar and rises out of it as it opens.
//! - **Its size follows the window's height**, as the status board's ([`fit`]), and is smaller
//!   where its tiles would not fit the room between the game's panel and the rows at the bottom
//!   right in one line.
//!
//! Every picture of the look's may be left out: something plain stands in its place.
//! [`fit`], [`width`], [`order`], [`step`], [`drawn`], [`tone`], [`room_margins`] and
//! [`glow_reach`] have no Bevy systems in them.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{PI, TAU};

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, UiGlobalTransform};
use bevy::ui_render::prelude::MaterialNode;
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::PrimaryWindow;

use super::{Key, Now, Opened, Pictures, Press, Showing, Slot, SlotOf, on_press};
use crate::appearance::{BarLook, Face};
use crate::browser::colors;
use crate::fonts::UiFonts;
use crate::panel_art::{self, BONE, Edge, INK, RunningLight, ease_out, made_light_color, sliced};
use crate::status_board::card::spawn_pips;
use crate::status_board::card_sheet::Pips;

// ---------------------------------------------------------------------------------------------
// Sizes, at a window 1080 pixels tall: no Bevy systems.

/// How far in from the frame's sides and from its top and bottom the tiles lie, and the room
/// between two.
pub const PAD_X: f32 = 20.0;
pub const PAD_Y: f32 = 14.0;
pub const GAP: f32 = 10.0;
/// A tile's side; its height with its label lettered under its picture; the picture in it.
pub const TILE: f32 = 76.0;
pub const LABELLED: f32 = 92.0;
pub const ICON: f32 = 56.0;
/// A piece's own picture on a tile, round, and the ring round it against it.
pub const PORTRAIT: f32 = 52.0;
pub const RING: f32 = 60.0 / 52.0;
/// How far down a labelled tile its picture begins, how large its label is, and how far in
/// from its sides the label keeps.
pub const ICON_TOP: f32 = 8.0;
pub const LABEL_TYPE: f32 = 12.0;
pub const LABEL_PAD: f32 = 6.0;
/// The widest a labelled tile grows for its label.
pub const WIDEST_LABELLED: f32 = 140.0;
/// A tile of words: its type, how far in from its sides the words keep, and the widest it
/// grows.
pub const WORDS_TYPE: f32 = 15.0;
pub const WORDS_PAD: f32 = 12.0;
pub const WIDEST_WORDS: f32 = 170.0;
/// A mark beside a tile's words: its size, how far in from the tile's left, the room between
/// it and the words, and the widest such a tile grows.
pub const MARK: f32 = 40.0;
pub const MARK_IN: f32 = 8.0;
pub const MARK_GAP: f32 = 8.0;
pub const WIDEST_MARKED: f32 = 200.0;
/// The coin a cost is lettered on: its size, how far in from the tile's corner its middle is,
/// and its figure's type.
pub const COIN: f32 = 28.0;
pub const COIN_IN: f32 = 4.0;
pub const COIN_TYPE: f32 = 15.0;
/// The plate of pips over the foot of a piece's picture: the most in a line of it (of two lines; past
/// that, figures), how far down past the tile it reaches, how far past its sides it may, and its
/// figures' type.
pub const PIPS_ACROSS: usize = 5;
pub const PIPS_UNDER: f32 = 9.0;
pub const PIPS_OUT: f32 = 6.0;
pub const PIPS_TYPE: f32 = 12.0;
/// The seal: its size, its glow's against it, its word's type, how wide the band its word is
/// lettered on is, and the room before it (more than between two tiles, so it stands apart).
pub const SEAL: f32 = 88.0;
pub const SEAL_GAP: f32 = 16.0;
pub const SEAL_GLOW: f32 = 1.5;
pub const SEAL_TYPE: f32 = 14.0;
pub const SEAL_BAND: f32 = 48.0;
/// A capital's mean width against its type's size.
pub const CAPS_WIDTH: f32 = 0.68;
/// The dot in the paint of the color a choice names, and the room between it and its words.
pub const DOT: f32 = 10.0;
pub const DOT_GAP: f32 = 6.0;
/// The crest: how tall; its middle on the frame's top edge, or the look's `crest_rise` above it.
pub const CREST: f32 = 40.0;
/// How far a ledge of the look's own comes down over the bar's top edge (its feet on it), and
/// the room between a plain ledge and the bar.
pub const LEDGE_OVER: f32 = 8.0;
pub const OVER_BAR: f32 = 8.0;
/// The radius of a tile's corners (its glow's and its light's), and how far its light spills;
/// how large the halo round the crest's eye is, and how far it spreads.
pub const TILE_RADIUS: f32 = 10.0;
pub const EYE_HALO: f32 = 26.0;
pub const HALO: f32 = 12.0;
pub const LIGHT_OUT: f32 = 10.0;
/// The glow round a tile under the pointer: how far it reaches out before it fades, and how
/// softly it fades. **A `BoxShadow`'s blur is the Gaussian's sigma**, not a blur radius: its
/// light goes on about twice that past its spread (`glow_reach`), so this one is gone before
/// the tile beside it (`GAP` away) and hugs its own. The halo round the crest's eye (`HALO`,
/// read the same way) is gone some 25 px past its core: a soft light round the crest's disc.
pub const GLOW_SPREAD: f32 = 1.0;
pub const GLOW_BLUR: f32 = 4.0;
/// How softly the seal's glow fades where the look draws none of its own: it is gone before
/// the tile before it (`SEAL_GAP` away).
pub const SEAL_BLUR: f32 = 7.0;
const _: () = assert!(
    glow_reach(GLOW_SPREAD, GLOW_BLUR) < GAP && glow_reach(0.0, SEAL_BLUR) < SEAL_GAP,
    "a glow reaches the tile beside it"
);
/// The type's mean width against its size: what a label's width is reckoned by.
pub const MEAN_WIDTH: f32 = 0.5;

/// What a tile is: a picture of the look's, a piece's own picture, words (with a mark beside
/// them), or the seal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Icon,
    Portrait,
    Words,
    Marked,
    Seal,
}

impl Kind {
    /// What `slot` is drawn as, with `mark` beside its words where it has one.
    pub fn of(slot: &Slot, mark: Option<&str>) -> Self {
        match (&slot.key, &slot.picture) {
            (Key::Submit | Key::End, _) => Kind::Seal,
            (_, Some(_)) if slot.portrait => Kind::Portrait,
            (_, Some(_)) => Kind::Icon,
            (_, None) if mark.is_some() => Kind::Marked,
            (_, None) => Kind::Words,
        }
    }
}

/// The mark beside a choice's words, where the look has one for it: only a tile of words has
/// one.
pub fn mark_of<'a>(slot: &Slot, marks: &'a BTreeMap<String, String>) -> Option<&'a str> {
    match (&slot.key, &slot.picture) {
        (Key::Choice(value), None) => marks.get(value).map(String::as_str),
        _ => None,
    }
}

/// How wide a line of `words` is in type `size` large, reckoned by the type's mean width.
pub fn words_width(words: &str, size: f32) -> f32 {
    words.chars().count() as f32 * size * MEAN_WIDTH
}

/// How wide a tile is at scale 1: a picture's square (wider with its label under it, up to
/// `WIDEST_LABELLED`), words in up to two lines (`WIDEST_WORDS` at the most), the seal.
pub fn width(kind: Kind, label: &str, labels: bool) -> f32 {
    match kind {
        Kind::Seal => SEAL,
        Kind::Icon | Kind::Portrait if !labels => TILE,
        Kind::Icon | Kind::Portrait => {
            (words_width(label, LABEL_TYPE) + 2.0 * LABEL_PAD).clamp(TILE, WIDEST_LABELLED)
        }
        Kind::Words => {
            let line = words_width(label, WORDS_TYPE);
            let lines = if line + 2.0 * WORDS_PAD > WIDEST_WORDS {
                2.0
            } else {
                1.0
            };
            (line / lines + 2.0 * WORDS_PAD).clamp(TILE, WIDEST_WORDS)
        }
        Kind::Marked => {
            let beside = MARK_IN + MARK + MARK_GAP + WORDS_PAD;
            let line = words_width(label, WORDS_TYPE);
            let lines = if line + beside > WIDEST_MARKED {
                2.0
            } else {
                1.0
            };
            (line / lines + beside).clamp(TILE, WIDEST_MARKED)
        }
    }
}

/// How wide a tile is in the bar's row, at scale 1: one that stands apart ([`apart`]) has more
/// room before it.
pub fn room_of(kind: Kind, label: &str, labels: bool, apart: bool) -> f32 {
    width(kind, label, labels) + if apart { SEAL_GAP - GAP } else { 0.0 }
}

/// Whether the bar's slot `i` of `slots` stands apart from the choices before it, with more
/// room before it: *Back* (its pair, the seal, then close beside it), else the first seal.
pub fn apart(slots: &[Slot], i: usize) -> bool {
    match slots.get(i).map(|s| &s.key) {
        Some(Key::Back) => true,
        Some(Key::Submit) => i == 0 || slots[i - 1].key != Key::Back,
        _ => false,
    }
}

/// Where the ledge's left edge is in the bar's frame, `frame` wide: its middle over `middle`
/// (the middle of the tile that opened it), kept within the frame, or centred on it where it
/// is the wider.
pub fn ledge_left(middle: f32, ledge: f32, frame: f32) -> f32 {
    if ledge >= frame {
        return (frame - ledge) / 2.0;
    }
    (middle - ledge / 2.0).clamp(0.0, frame - ledge)
}

/// How wide the row of choices is where its tiles, `widths` wide and `gap` apart, do not fit `room` in one line:
/// the narrowest that takes no more lines than `room` would, so the lines are about as long as
/// each other. None where they fit.
pub fn wrapped(widths: &[f32], gap: f32, room: f32) -> Option<f32> {
    let lines = |across: f32| {
        let mut lines = 1;
        let mut x = 0.0;
        for w in widths {
            if x > 0.0 && x + gap + w > across {
                lines += 1;
                x = 0.0;
            }
            x += if x > 0.0 { gap + w } else { *w };
        }
        lines
    };
    let least = lines(room);
    if least == 1 {
        return None;
    }
    let widest = widths.iter().copied().fold(0.0, f32::max);
    let mut across = widest;
    while across < room && lines(across) > least {
        across += gap.max(1.0);
    }
    Some(across.min(room).max(widest))
}

/// A seal's words as they are lettered: in capitals, two words in two lines.
pub fn seal_lines(label: &str) -> String {
    let words: Vec<String> = label.split_whitespace().map(str::to_uppercase).collect();
    words.join(if words.len() == 2 { "\n" } else { " " })
}

/// How large the seal's word is lettered at scale 1, in capitals: smaller for a long word, so
/// that it fits the seal's band.
pub fn seal_type(word: &str) -> f32 {
    let lines = seal_lines(word);
    let longest = lines.lines().map(|l| l.chars().count()).max();
    let wide = longest.unwrap_or(0) as f32 * SEAL_TYPE * CAPS_WIDTH;
    if wide <= SEAL_BAND {
        SEAL_TYPE
    } else {
        (SEAL_TYPE * SEAL_BAND / wide).max(SEAL_TYPE * 0.6)
    }
}

/// How tall the tiles are at scale 1: a square, or taller with labels under their pictures.
pub fn tile_height(labels: bool) -> f32 {
    if labels { LABELLED } else { TILE }
}

/// The scale at a window 1080 pixels tall is 1; it follows the window's height between these
/// (the status board's), and goes down to the least where the tiles do not fit in one line.
pub const SMALLEST: f32 = crate::status_board::SMALLEST;
pub const LARGEST: f32 = crate::status_board::LARGEST;
pub const TIGHTEST: f32 = crate::status_board::TIGHTEST;

/// The scale the bar is drawn at in a window `height` tall where it has `room` across (none
/// known: all it wants), its tiles being `widths` wide at scale 1: the window's own, or
/// smaller where the bar would not fit, down to `TIGHTEST` (then its tiles wrap). In steps of a
/// fortieth, so it is not built again for every pixel a window is dragged.
pub fn fit(height: f32, room: f32, widths: &[f32]) -> f32 {
    let step = |s: f32| (s * 40.0).floor() / 40.0;
    let scale = step((height / 1080.0).clamp(SMALLEST, LARGEST));
    if in_one_line(scale, room, widths) {
        return scale;
    }
    step(room / full(widths)).clamp(TIGHTEST, scale)
}

/// How wide the bar is at scale 1 with its tiles in one line.
fn full(widths: &[f32]) -> f32 {
    let gaps = GAP * widths.len().saturating_sub(1) as f32;
    2.0 * PAD_X + widths.iter().sum::<f32>() + gaps
}

/// Whether the bar's tiles have room in one line at a scale: they may not wrap then. The bar is as wide
/// as they are, and where that is a fraction of a pixel (a desktop at 125 %), the last was held to have no
/// room by a hair's breadth and stood under the bar, off the window.
fn in_one_line(scale: f32, room: f32, widths: &[f32]) -> bool {
    room <= 0.0 || full(widths) * scale <= room
}

/// The order tiles stand in: those shown now in their order, each that is leaving after the
/// one it stood after (so it fades where it was), or first.
pub fn order<T: PartialEq + Clone>(was: &[T], now: &[T]) -> Vec<T> {
    let mut out = now.to_vec();
    for (i, key) in was.iter().enumerate() {
        if now.contains(key) {
            continue;
        }
        let after = was[..i]
            .iter()
            .rev()
            .find_map(|before| out.iter().position(|o| o == before));
        match after {
            Some(at) => out.insert(at + 1, key.clone()),
            None => out.insert(0, key.clone()),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Motion: no Bevy systems.

/// How long a tile takes to arrive and to leave, how far apart several arriving (or waking)
/// at once begin, and how far it slides up as it arrives, in seconds and pixels at scale 1.
pub const ARRIVE: f32 = 0.24;
pub const LEAVE: f32 = 0.18;
pub const STAGGER: f32 = 0.04;
pub const SLIDE: f32 = 14.0;
/// How quickly a tile follows what it is, as rates (the share of the way left it goes in a
/// second): lit as it may be chosen, pointed at, pressed, chosen. Hover and press are there in
/// well under 150 ms.
pub const LIVE_RATE: f32 = 12.0;
pub const HOVER_RATE: f32 = 30.0;
pub const PRESS_RATE: f32 = 45.0;
pub const ON_RATE: f32 = 10.0;
/// How far a tile pointed at lifts and grows, and how far one pressed sinks and shrinks.
pub const LIFT: f32 = 4.0;
pub const HOVER_GROW: f32 = 0.04;
pub const SINK: f32 = 2.0;
pub const PRESS_SHRINK: f32 = 0.05;
/// A tile chosen pops: how long, and how much it grows at most.
pub const POP: f32 = 0.3;
pub const POP_GROW: f32 = 0.1;
/// The seal's flash as the move goes, and its breath while the move may be sent.
pub const FLASH: f32 = 0.5;
pub const BREATH: f32 = 2.4;
/// How far the bar settles while another seat plays, and how quickly it rises and settles;
/// how quickly the crest's eye opens and shuts, and the ledge rises and sinks.
pub const SETTLE: f32 = 10.0;
pub const RAISE_RATE: f32 = 6.0;
pub const EYE_RATE: f32 = 7.0;
pub const LEDGE_RATE: f32 = 14.0;
/// How far the ledge rises as it comes, at scale 1.
pub const LEDGE_RISE: f32 = 14.0;

/// `now` moved towards `to` for `dt` seconds at `rate`: most of the way quickly, the rest
/// slower, at it once within a thousandth.
pub fn approach(now: f32, to: f32, rate: f32, dt: f32) -> f32 {
    let next = to + (now - to) * (-rate * dt.max(0.0)).exp();
    if (next - to).abs() < 0.001 { to } else { next }
}

/// What a tile is now, which its motion follows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct State {
    /// It may be chosen.
    pub live: bool,
    /// Chosen: its row open, its positions lit, its choice made.
    pub on: bool,
    pub hovered: bool,
    pub pressed: bool,
}

/// Where a tile is in each of its motions.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Motion {
    /// 0 to 1 as it arrives, back to 0 as it leaves.
    pub shown: f32,
    pub leaving: bool,
    /// Seconds before it begins to arrive, or to light as it may now be chosen.
    pub wait: f32,
    /// How lit it is, as it may be chosen (1) or not (0).
    pub live: f32,
    pub hover: f32,
    pub press: f32,
    /// How far the light round it is up, as it is chosen.
    pub on: f32,
    /// Seconds since it was chosen, while it pops; since it was pressed, while the seal
    /// flashes.
    pub pop: Option<f32>,
    pub flash: Option<f32>,
    /// Whether its line opens for it as it arrives: it came among tiles standing. One of a line
    /// new as a whole (the bar shown, a row opened) arrives in its place.
    pub opens: bool,
}

impl Motion {
    /// A tile new to the bar, which begins to arrive after `wait` seconds, its line opening
    /// for it.
    pub fn arriving(wait: f32, state: State) -> Self {
        Motion {
            shown: 0.0,
            leaving: false,
            wait,
            live: if state.live { 1.0 } else { 0.0 },
            hover: 0.0,
            press: 0.0,
            on: if state.on { 1.0 } else { 0.0 },
            pop: None,
            flash: None,
            opens: true,
        }
    }

    /// The same, arriving in its place: its line is new.
    pub fn in_place(self) -> Self {
        Motion {
            opens: false,
            ..self
        }
    }
}

/// Moves a tile's motion on by `dt` seconds towards what it is.
pub fn step(m: &mut Motion, state: State, dt: f32) {
    let waiting = m.wait > 0.0;
    if waiting {
        m.wait = (m.wait - dt).max(0.0);
    }
    if m.leaving {
        m.shown = (m.shown - dt / LEAVE).max(0.0);
    } else if !waiting {
        m.shown = (m.shown + dt / ARRIVE).min(1.0);
    }
    let live = if state.live { 1.0 } else { 0.0 };
    // What may now be chosen lights after its turn among those lighting with it; what may not
    // goes dim at once.
    if !(waiting && live > m.live) {
        m.live = approach(m.live, live, LIVE_RATE, dt);
    }
    let hover = if state.hovered && state.live {
        1.0
    } else {
        0.0
    };
    m.hover = approach(m.hover, hover, HOVER_RATE, dt);
    let press = if state.pressed && state.live {
        1.0
    } else {
        0.0
    };
    m.press = approach(m.press, press, PRESS_RATE, dt);
    m.on = approach(m.on, if state.on { 1.0 } else { 0.0 }, ON_RATE, dt);
    m.pop = m.pop.map(|t| t + dt).filter(|t| *t < POP);
    m.flash = m.flash.map(|t| t + dt).filter(|t| *t < FLASH);
}

/// How a tile is drawn, from its motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    /// How shown the whole of it is (0 to 1).
    pub alpha: f32,
    /// The share of its width it takes in its row: less as it arrives or leaves.
    pub room: f32,
    /// How far up it is lifted, in pixels at scale 1 (down below nothing), and how large.
    pub lift: f32,
    pub scale: f32,
    /// How bright its stone is, and its picture, and how cold (0 not at all, 1 blue-grey).
    pub stone: f32,
    pub picture: f32,
    pub cold: f32,
    /// How strong its paint layer is, its glow round it, and the light running round it.
    pub paint: f32,
    pub glow: f32,
    pub light: f32,
}

/// How much larger a tile is `t` seconds after it was chosen: it grows quickly, a little past
/// its most, and settles.
pub fn pop(t: f32) -> f32 {
    if !(0.0..POP).contains(&t) {
        return 0.0;
    }
    let x = t / POP;
    let up = 0.3;
    let grown = if x < up {
        ease_out(x / up)
    } else {
        let back = (x - up) / (1.0 - up);
        (1.0 - back) * (1.0 - back) * (1.0 + 0.5 * (back * PI).sin())
    };
    POP_GROW * grown
}

/// How a tile is drawn, from its motion, while the bar is `raised` (0 settled while another
/// seat plays, 1 risen on the player's turn); the seal also by its `breath` (0 to 1, as it
/// breathes) while it may be pressed.
pub fn drawn(m: &Motion, kind: Kind, raised: f32, breath: f32) -> Drawn {
    let shown = ease_out(m.shown);
    // Its room in the row eases both ways, so the tiles beside it move smoothly; one arriving
    // in its place has it all from the start.
    let room = if m.opens || m.leaving {
        m.shown * m.shown * (3.0 - 2.0 * m.shown)
    } else {
        1.0
    };
    let flash = m.flash.map_or(0.0, |t| 1.0 - t / FLASH);
    let resting = 0.78 + 0.22 * raised;
    let mut d = Drawn {
        alpha: shown,
        room,
        lift: -SLIDE * (1.0 - shown) + LIFT * m.hover - SINK * m.press,
        scale: 1.0 + HOVER_GROW * m.hover - PRESS_SHRINK * m.press + m.pop.map_or(0.0, pop),
        stone: (0.55 + 0.45 * m.live) * (1.0 - 0.12 * m.press) * resting + 0.25 * flash,
        picture: (0.36 + 0.64 * m.live) * resting + 0.3 * flash,
        cold: 1.0 - m.live,
        paint: ((0.5 * m.live + 0.5 * m.hover).max(m.on) * (0.6 + 0.4 * raised)).min(1.0),
        glow: m.hover,
        light: m.on,
    };
    if kind == Kind::Seal {
        // Its glow breathes while the move may be sent, and blazes as it goes.
        let breathing = 0.5 + 0.3 * (breath * TAU).sin();
        d.glow = (m.live * (breathing + 0.2 * m.hover) + flash).min(1.0);
        d.scale += 0.02 * m.live * (breath * TAU).sin();
        d.light = 0.0;
    }
    d
}

/// How far past a node's edge a `BoxShadow` of this `spread` and `blur` (Bevy's: the Gaussian's
/// sigma) still lights: where its light falls under a fiftieth of its strength.
pub const fn glow_reach(spread: f32, blur: f32) -> f32 {
    spread + 2.054 * blur
}

/// The margins (left, right) that give a tile `wide` across only `room` of its share of its
/// line (itself and the `gap` after it, and `before` it): the line closes up over it. The first
/// of its line gives up its room on its right, so that it never stands out past the line's
/// start; any other on its left, over the one before it.
pub fn room_margins(room: f32, wide: f32, gap: f32, before: f32, first: bool) -> (f32, f32) {
    let short = (1.0 - room.clamp(0.0, 1.0)) * (wide + gap + before);
    if first {
        (before, -short)
    } else {
        (before - short, 0.0)
    }
}

/// The cold a tile that may not be chosen is drawn in: blue-grey.
const COLD: Vec3 = Vec3::new(0.58, 0.68, 0.86);

/// A color `bright` as bright, `cold` as cold and `alpha` shown: what a picture is multiplied
/// by.
pub fn tone(bright: f32, cold: f32, alpha: f32) -> Color {
    let tint = Vec3::ONE.lerp(COLD, cold.clamp(0.0, 1.0)) * bright.max(0.0);
    Color::linear_rgba(tint.x, tint.y, tint.z, alpha.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------------------------
// The bar in the window.

/// The room the bar has across, between the game's panel and the column on the right, and the
/// window's height (`action_panel::place`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Room {
    pub width: f32,
    pub height: f32,
}

/// The bar's own motion: how far it is risen, its crest's eye open and the ledge up.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct BarMotion {
    pub raised: f32,
    pub eye: f32,
    pub ledge: f32,
}

/// The bar's root: a strip across the window's bottom, its ledge and frame centred in it.
#[derive(Component)]
pub struct BarRoot;

/// The bar's frame, which the tiles stand in, and the ledge the row of choices stands on.
#[derive(Component)]
pub struct Frame;

#[derive(Component)]
pub struct Ledge;

/// The crest over the frame's top edge, its eye, and the halo round the eye.
#[derive(Component)]
pub struct Crest;

#[derive(Component)]
pub struct Halo;

#[derive(Component)]
pub struct Eye;

/// A tile of the bar or of the row: what it is for, and what its parts were made for.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Tile {
    pub key: Key,
    /// On the ledge, in the row of choices.
    pub row: bool,
    pub kind: Kind,
    /// Its width at scale 1, reckoned: what the bar closes up by as it leaves, before it is
    /// laid out.
    pub width: f32,
    /// It stands apart from the tiles before it, with more room before it ([`apart`]).
    pub apart: bool,
    /// What its parts were made of: they are made again when it changes.
    made: Made,
    /// The paint of the seat it is played for.
    paint: Color,
}

/// What a tile's parts are made of.
#[derive(Debug, Clone, PartialEq)]
struct Made {
    picture: Option<String>,
    mark: Option<String>,
    label: String,
    badge: Option<i64>,
    dot: Option<Color>,
    pips: Option<Pips>,
}

impl Made {
    fn of(slot: &Slot, mark: Option<&str>) -> Self {
        Made {
            picture: slot.picture.clone(),
            mark: mark.map(String::from),
            label: slot.label.clone(),
            badge: slot.badge(),
            dot: slot.paint,
            pips: slot.pips,
        }
    }
}

/// A part of a tile, drawn as the tile is: which part, and whose.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The tile's stone (on the tile itself), the seal's picture, a ring, a coin.
    Stone,
    /// The tile's paint layer.
    Paint,
    /// Its picture.
    Picture,
    /// Its label, its words, a coin's figure, the seal's word.
    Words,
    /// The seal's glow.
    Glow,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartOf(pub Entity);

/// The light round a tile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightOf(pub Entity);

/// How a tile is drawn this frame, which its parts read.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Look(pub Drawn);

/// What the bar was last built for, and its frame and ledge.
#[derive(Resource, Debug, Default)]
pub struct Built {
    shape: Option<(BarLook, u32)>,
    frame: Option<Entity>,
    ledge: Option<Entity>,
    crest: Option<Entity>,
    /// The scale it is drawn at.
    pub scale: f32,
}

/// A plain stone, and a plain coin, where the look has no picture for them.
const PLAIN_STONE: Color = Color::srgb(0.13, 0.13, 0.15);
const PLAIN_COIN: Color = Color::srgb(0.42, 0.31, 0.16);

/// The color a plain part is drawn in, which its tile's tone darkens or cools.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Base(pub Color);

/// What dims as the bar settles while another seat plays: its frame and its crest.
#[derive(Component)]
pub struct Dims;

pub(super) fn spawn_root(mut commands: Commands) {
    commands.spawn((
        Name::new("Action bar"),
        BarRoot,
        crate::login::MainOnly,
        // The strip itself is no target: the table is clicked through it beside the bar.
        Pickable::IGNORE,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(super::LEFT),
            right: px(crate::game_panel::MARGIN),
            bottom: px(super::BOTTOM),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(OVER_BAR),
            ..default()
        },
        UiTransform::default(),
    ));
}

/// The slots the bar shows: the panel's, and the seals last (*Submit*, and *End Turn* where the
/// look has one), each quiet while it may not be pressed, with one word whether it may or not
/// (`Showing::seal`, `Showing::end`).
pub(crate) fn bar_slots(showing: &Showing) -> Vec<Slot> {
    let mut slots = showing.shown.slots.clone();
    let seals = [
        (Key::Submit, Some(&showing.seal)),
        (Key::End, showing.end.as_ref()),
    ];
    for (key, words) in seals {
        let Some((label, hint)) = words else {
            continue;
        };
        let at = slots.iter().position(|s| s.key == key);
        let mut seal = at.map(|i| slots.remove(i)).unwrap_or_else(|| Slot {
            key,
            picture: None,
            portrait: false,
            label: String::new(),
            hint: hint.clone(),
            press: Press::Nothing,
            on: false,
            aims: Default::default(),
            piece: None,
            cost: None,
            note: String::new(),
            paint: None,
            pips: None,
            order: Vec::new(),
        });
        seal.label = label.clone();
        slots.push(seal);
    }
    slots
}

/// What a tile shows now, for its motion.
fn state_of(slot: &Slot) -> State {
    State {
        live: slot.press != Press::Nothing,
        on: slot.on,
        hovered: false,
        pressed: false,
    }
}

/// What a tile is made with: the look's pictures and lettering, the bar's scale and the seat's
/// paint.
struct Making<'a> {
    look: &'a BarLook,
    marks: &'a BTreeMap<String, String>,
    fonts: &'a UiFonts,
    s: f32,
    paint: Color,
    picture: &'a mut dyn FnMut(&str) -> Handle<Image>,
    lights: Option<&'a mut Assets<RunningLight>>,
}

impl Making<'_> {
    fn font(&self, size: f32) -> TextFont {
        match self.look.face {
            Face::Serif => self.fonts.serif(size * self.s),
            Face::Sans => self.fonts.semibold(size * self.s),
        }
    }

    fn shadow(&self) -> TextShadow {
        TextShadow {
            offset: Vec2::splat(1.2 * self.s),
            color: INK,
        }
    }
}

/// Builds the bar again when its look or its scale changed, and brings its tiles up to what
/// the panel shows; hides it while the panel is drawn plain, or shows nothing.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn build(
    mut commands: Commands,
    now: Res<Now>,
    room: Res<Room>,
    fonts: Option<Res<UiFonts>>,
    server: Option<Res<AssetServer>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut pictures: ResMut<Pictures>,
    mut lights: Option<ResMut<Assets<RunningLight>>>,
    mut built: ResMut<Built>,
    root: Single<(Entity, &mut Node), With<BarRoot>>,
    children: Query<&Children>,
    mut tiles: Query<(&mut Tile, &mut Motion, Option<&SlotOf>)>,
) {
    let (root, mut node) = root.into_inner();
    let showing = now.0.as_ref().filter(|s| s.bar.is_some());
    let (Some(showing), Some(fonts)) = (showing, fonts) else {
        if node.display != Display::None || built.shape.is_some() {
            node.display = Display::None;
            commands.entity(root).despawn_related::<Children>();
            *built = Built::default();
        }
        return;
    };
    if built.shape.is_some() && !now.is_changed() && !room.is_changed() {
        return;
    }
    let Some(look) = showing.bar.as_ref() else {
        return;
    };
    let slots = bar_slots(showing);
    let marks = &showing.marks;
    let widths: Vec<f32> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let kind = Kind::of(s, mark_of(s, marks));
            room_of(kind, &s.label, look.labels, apart(&slots, i))
        })
        .collect();
    let height = match room.height {
        h if h > 0.0 => h,
        _ => windows.single().map_or(1080.0, |w| w.height()),
    };
    let s = fit(height, room.width, &widths);
    let wraps = if in_one_line(s, room.width, &widths) {
        FlexWrap::NoWrap
    } else {
        FlexWrap::Wrap
    };
    let shape = (look.clone(), (s * 1000.0).round() as u32);
    let server = server.as_deref();
    let mut picture = |file: &str| pictures.get(server, file);
    let mut making = Making {
        look,
        marks,
        fonts: &fonts,
        s,
        paint: showing.paint,
        picture: &mut picture,
        lights: lights.as_deref_mut(),
    };
    if built.shape.as_ref() != Some(&shape) {
        // Built again at another size, or for another look: what was there is drawn again as
        // it was, and only what is new arrives; all of it, the first time it shows.
        let mut was: HashMap<(bool, Key), Motion> = HashMap::new();
        let mut stood = standing(built.frame, &children, &tiles);
        stood.extend(standing(built.ledge, &children, &tiles));
        for e in stood {
            if let Ok((tile, motion, of)) = tiles.get(e)
                && of.is_some()
            {
                was.insert((tile.row, tile.key.clone()), motion.clone());
            }
        }
        node.display = Display::Flex;
        commands.entity(root).despawn_related::<Children>();
        let (frame, ledge, crest) = skeleton(&mut commands, root, &mut making);
        wrap(&mut commands, frame, wraps);
        let mut n = 0;
        let stood_in = |row: bool| was.keys().any(|(r, _)| *r == row);
        let (bar_stood, row_stood) = (stood_in(false), stood_in(true));
        let mut motion_of = |row: bool, slot: &Slot| match was.get(&(row, slot.key.clone())) {
            Some(m) => m.clone(),
            None => {
                n += 1;
                let m = Motion::arriving(STAGGER * (n - 1) as f32, state_of(slot));
                // A line new as a whole arrives in its place, the frame or ledge at full width.
                if (row && row_stood) || (!row && bar_stood) {
                    m
                } else {
                    m.in_place()
                }
            }
        };
        let mut bar = Vec::new();
        for (i, slot) in slots.iter().enumerate() {
            let m = motion_of(false, slot);
            let e = spawn_tile(&mut commands, &mut making, slot, false, m);
            commands.entity(e).entry::<Tile>().and_modify({
                let apart = apart(&slots, i);
                move |mut t| t.apart = apart
            });
            bar.push(e);
        }
        commands.entity(frame).add_children(&bar);
        let mut row = Vec::new();
        for slot in &showing.shown.row {
            let m = motion_of(true, slot);
            row.push(spawn_tile(&mut commands, &mut making, slot, true, m));
        }
        commands.entity(ledge).add_children(&row);
        *built = Built {
            shape: Some(shape),
            frame: Some(frame),
            ledge: Some(ledge),
            crest: Some(crest),
            scale: s,
        };
        return;
    }
    let (Some(frame), Some(ledge), Some(crest)) = (built.frame, built.ledge, built.crest) else {
        return;
    };
    wrap(&mut commands, frame, wraps);
    if !now.is_changed() {
        return;
    }
    let mut arriving = 0;
    for (parent, row, wanted) in [(frame, false, &slots), (ledge, true, &showing.shown.row)] {
        let stood = standing(Some(parent), &children, &tiles);
        let keys_was: Vec<Key> = stood
            .iter()
            .filter_map(|e| tiles.get(*e).ok())
            .map(|(t, ..)| t.key.clone())
            .collect();
        // The row closing sinks into the bar whole: its tiles stay as they are until it has,
        // and may no longer be chosen.
        if row && wanted.is_empty() {
            for e in &stood {
                if tiles.get(*e).is_ok_and(|(_, _, of)| of.is_some()) {
                    commands
                        .entity(*e)
                        .remove::<SlotOf>()
                        .insert((InteractionDisabled, Pickable::IGNORE));
                }
            }
            continue;
        }
        let keys_now: Vec<Key> = wanted.iter().map(|s| s.key.clone()).collect();
        let mut entities: HashMap<Key, Entity> = HashMap::new();
        let mut waking = 0;
        // A line new as a whole (a row opening) has its tiles arrive in their places.
        let new_line = stood.is_empty();
        for (i, slot) in wanted.iter().enumerate() {
            let stands_apart = !row && apart(wanted, i);
            let found = stood
                .iter()
                .copied()
                .find(|e| tiles.get(*e).is_ok_and(|(t, ..)| t.key == slot.key));
            let Some(e) = found else {
                let m = Motion::arriving(STAGGER * arriving as f32, state_of(slot));
                let m = if new_line { m.in_place() } else { m };
                arriving += 1;
                let e = spawn_tile(&mut commands, &mut making, slot, row, m);
                commands
                    .entity(e)
                    .entry::<Tile>()
                    .and_modify(move |mut t| t.apart = stands_apart);
                entities.insert(slot.key.clone(), e);
                continue;
            };
            let Ok((mut tile, mut motion, of)) = tiles.get_mut(e) else {
                continue;
            };
            if tile.apart != stands_apart {
                tile.apart = stands_apart;
            }
            let of_now = SlotOf::of(slot, showing.paint);
            let state = state_of(slot);
            // Chosen, it pops; may now be chosen, it lights after those before it.
            if of.is_some_and(|o| !o.on) && slot.on {
                motion.pop = Some(0.0);
            }
            if state.live && !of.is_some_and(SlotOf::live) && motion.live < 0.5 {
                motion.wait = STAGGER * waking as f32;
                waking += 1;
            }
            if of.is_none() {
                // Leaving, or in a row closing: back.
                motion.leaving = false;
                commands.entity(e).remove::<Pickable>();
            }
            if of != Some(&of_now) {
                commands.entity(e).insert(of_now);
            }
            if state.live {
                commands.entity(e).remove::<InteractionDisabled>();
            } else {
                commands.entity(e).insert(InteractionDisabled);
            }
            let mark = mark_of(slot, marks);
            let kind = Kind::of(slot, mark);
            let made = Made::of(slot, mark);
            if tile.made != made || tile.kind != kind || tile.paint != showing.paint {
                tile.made = made;
                tile.kind = kind;
                tile.paint = showing.paint;
                tile.width = width(kind, &slot.label, look.labels);
                commands
                    .entity(e)
                    .despawn_related::<Children>()
                    .insert(tile_node(kind, row, look.labels, s));
                fill_tile(&mut commands, e, &mut making, slot, kind, row);
            }
            entities.insert(slot.key.clone(), e);
        }
        // What is no longer shown leaves where it stands.
        for e in &stood {
            let Ok((tile, mut motion, of)) = tiles.get_mut(*e) else {
                continue;
            };
            if keys_now.contains(&tile.key) {
                continue;
            }
            if !motion.leaving {
                motion.leaving = true;
                motion.wait = 0.0;
            }
            if of.is_some() {
                commands
                    .entity(*e)
                    .remove::<SlotOf>()
                    .insert((InteractionDisabled, Pickable::IGNORE));
            }
            entities.insert(tile.key.clone(), *e);
        }
        // The ledge and the crest stand in the frame, over its tiles.
        let mut ordered: Vec<Entity> = if row { Vec::new() } else { vec![ledge, crest] };
        ordered.extend(
            order(&keys_was, &keys_now)
                .iter()
                .filter_map(|k| entities.get(k).copied()),
        );
        commands.entity(parent).replace_children(&ordered);
    }
}

/// Has the bar's tiles wrap or stand in one line ([`in_one_line`]).
fn wrap(commands: &mut Commands, frame: Entity, wraps: FlexWrap) {
    commands
        .entity(frame)
        .entry::<Node>()
        .and_modify(move |mut node| {
            if node.flex_wrap != wraps {
                node.flex_wrap = wraps;
            }
        });
}

/// The tiles standing in a row, in their order.
fn standing(
    parent: Option<Entity>,
    children: &Query<&Children>,
    tiles: &Query<(&mut Tile, &mut Motion, Option<&SlotOf>)>,
) -> Vec<Entity> {
    parent
        .and_then(|p| children.get(p).ok())
        .map(|c| c.iter().filter(|e| tiles.contains(*e)).collect())
        .unwrap_or_default()
}

/// The bar's frame under its root, and in the frame, over its tiles, the ledge the row of
/// choices stands on and the crest.
fn skeleton(commands: &mut Commands, root: Entity, m: &mut Making) -> (Entity, Entity, Entity) {
    let s = m.s;
    let look = m.look;
    let mut frame = commands.spawn((
        Name::new("Action bar's frame"),
        Frame,
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(GAP * s),
            row_gap: px(GAP * s),
            padding: UiRect::axes(px(PAD_X * s), px(PAD_Y * s)),
            border_radius: BorderRadius::all(px(14.0 * s)),
            ..default()
        },
        ChildOf(root),
    ));
    match &look.frame {
        Some(file) => {
            frame.insert((
                sliced((m.picture)(file), look.frame_cut, s, Color::WHITE),
                Dims,
            ));
        }
        None => {
            frame.insert((
                BackgroundColor(colors::PANEL),
                BorderColor::all(colors::BORDER),
            ));
            frame
                .entry::<Node>()
                .and_modify(|mut n| n.border = UiRect::all(px(1)));
        }
    }
    let frame = frame.id();
    // The ledge stands on the frame's top edge, a ledge of the look's own with its feet on it,
    // over the tile that opened its row (`place_ledge`).
    let [left, top, right, bottom] = look.ledge_inset.map(|v| px(v * s));
    let mut ledge = commands.spawn((
        Name::new("Action bar's ledge"),
        Ledge,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            bottom: percent(100),
            left: px(0),
            margin: UiRect::bottom(px(if look.ledge.is_some() {
                -LEDGE_OVER * s
            } else {
                OVER_BAR * s
            })),
            box_sizing: BoxSizing::ContentBox,
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(GAP * s),
            row_gap: px(GAP * s),
            padding: UiRect::new(left, right, top, bottom),
            border_radius: BorderRadius::all(px(12.0 * s)),
            ..default()
        },
        UiTransform::default(),
        ZIndex(2),
        ChildOf(frame),
    ));
    match &look.ledge {
        Some(file) => {
            ledge.insert(sliced((m.picture)(file), look.ledge_cut, s, Color::WHITE));
        }
        None => {
            ledge.insert(BackgroundColor(colors::PANEL));
        }
    }
    let ledge = ledge.id();
    // The crest over the middle of the frame's top edge, its eye over it: over the frame, under
    // the tiles (a coin reaching up into the band is over it) and the ledge's row.
    let crest = commands
        .spawn((
            Name::new("Action bar's crest"),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(-(CREST / 2.0 + look.crest_rise) * s),
                height: px(CREST * s),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ZIndex(-1),
            Pickable::IGNORE,
            ChildOf(frame),
        ))
        .id();
    if let Some(file) = &look.crest {
        commands.entity(crest).insert(crate::crest_wait::Crest {
            middle: CREST / 2.0 * s,
            scale: s,
        });
        // The crest and its eye in one cell, one over the other: each a picture as tall as the
        // crest and as wide as its own shape (a picture with children would not be measured).
        let stack = commands
            .spawn((
                Node {
                    display: Display::Grid,
                    grid_template_columns: vec![GridTrack::auto()],
                    grid_template_rows: vec![GridTrack::auto()],
                    justify_items: JustifyItems::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(crest),
            ))
            .id();
        let cell = || Node {
            height: px(CREST * s),
            grid_row: GridPlacement::start(1),
            grid_column: GridPlacement::start(1),
            ..default()
        };
        // Under them, a halo round the eye in the paint made light while it is open.
        let halo = EYE_HALO * s;
        commands.spawn((
            Halo,
            Node {
                width: px(halo),
                height: px(halo),
                border_radius: BorderRadius::all(px(halo / 2.0)),
                ..cell()
            },
            BoxShadow::new(Color::NONE, px(0), px(0), px(0), px(HALO * s)),
            Pickable::IGNORE,
            ChildOf(stack),
        ));
        commands.spawn((
            Crest,
            Dims,
            cell(),
            ImageNode::new((m.picture)(file)),
            Pickable::IGNORE,
            ChildOf(stack),
        ));
        if let Some(eye) = &look.crest_eye {
            commands.spawn((
                Eye,
                cell(),
                ImageNode::new((m.picture)(eye)).with_color(made_light_color(m.paint)),
                UiTransform::from_scale(Vec2::new(1.0, 0.0)),
                Visibility::Hidden,
                Pickable::IGNORE,
                ChildOf(stack),
            ));
        }
    }
    (frame, ledge, crest)
}

/// A tile's node: its size, as its kind and the look's labels say.
fn tile_node(kind: Kind, row: bool, labels: bool, s: f32) -> Node {
    let tall = tile_height(labels);
    let mut node = Node {
        height: px(tall * s),
        min_width: px(TILE * s),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border_radius: BorderRadius::all(px(TILE_RADIUS * s)),
        ..default()
    };
    match kind {
        Kind::Seal => {
            node.width = px(SEAL * s);
            node.min_width = px(SEAL * s);
            node.height = px(SEAL * s);
            node.border_radius = BorderRadius::all(px(SEAL / 2.0 * s));
        }
        Kind::Portrait if row => {
            // On the ledge a portrait is its ring alone.
            let ring = PORTRAIT * RING * s;
            node.width = px(ring);
            node.min_width = px(ring);
            node.height = px(ring);
            node.border_radius = BorderRadius::all(px(ring / 2.0));
        }
        Kind::Icon | Kind::Portrait if !labels => {
            node.width = px(TILE * s);
        }
        Kind::Icon | Kind::Portrait => {
            node.max_width = px(WIDEST_LABELLED * s);
            node.padding = UiRect::new(
                px(LABEL_PAD * s),
                px(LABEL_PAD * s),
                px(ICON_TOP * s),
                px(0),
            );
            node.justify_content = JustifyContent::Start;
        }
        Kind::Words => {
            node.max_width = px(WIDEST_WORDS * s);
            node.padding = UiRect::axes(px(WORDS_PAD * s), px(4.0 * s));
        }
        Kind::Marked => {
            node.max_width = px(WIDEST_MARKED * s);
            node.flex_direction = FlexDirection::Row;
            node.justify_content = JustifyContent::Start;
            node.column_gap = px(MARK_GAP * s);
            node.padding =
                UiRect::new(px(MARK_IN * s), px(WORDS_PAD * s), px(4.0 * s), px(4.0 * s));
        }
    }
    node
}

/// A tile, with its parts, under nothing yet: its caller puts it in its row.
fn spawn_tile(
    commands: &mut Commands,
    m: &mut Making,
    slot: &Slot,
    row: bool,
    motion: Motion,
) -> Entity {
    let mark = mark_of(slot, m.marks);
    let kind = Kind::of(slot, mark);
    let of = SlotOf::of(slot, m.paint);
    let live = of.live();
    let mut tile = commands.spawn((
        Name::new(format!("Action: {}", slot.label)),
        Tile {
            key: slot.key.clone(),
            row,
            kind,
            width: width(kind, &slot.label, m.look.labels),
            apart: !row && kind == Kind::Seal,
            made: Made::of(slot, mark),
            paint: m.paint,
        },
        Look(drawn(&motion, kind, 0.0, 0.0)),
        motion,
        of,
        Hovered::default(),
        tile_node(kind, row, m.look.labels, m.s),
        UiTransform::default(),
        ZIndex(0),
        BoxShadow::new(
            Color::NONE,
            px(0),
            px(0),
            px(GLOW_SPREAD * m.s),
            px(GLOW_BLUR * m.s),
        ),
        Button,
        observe(on_press),
    ));
    if !live {
        tile.insert(InteractionDisabled);
    }
    if kind == Kind::Seal {
        tile.observe(on_seal);
    }
    let e = tile.id();
    fill_tile(commands, e, m, slot, kind, row);
    e
}

/// A tile's parts: its stone, its paint, the light round it, its picture (or words), its label
/// and its coin.
fn fill_tile(
    commands: &mut Commands,
    e: Entity,
    m: &mut Making,
    slot: &Slot,
    kind: Kind,
    row: bool,
) {
    let s = m.s;
    let look = m.look;
    let full = || Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        top: px(0),
        bottom: px(0),
        ..default()
    };
    // The stone: on the tile itself, but for the seal and a portrait on the ledge.
    let stone_on_tile = !(kind == Kind::Seal || (row && kind == Kind::Portrait));
    if stone_on_tile {
        match &look.tile {
            Some(file) => {
                commands.entity(e).insert((
                    sliced((m.picture)(file), look.tile_cut, s, Color::WHITE),
                    Part::Stone,
                    PartOf(e),
                ));
                if let Some(paint) = &look.tile_paint {
                    commands.spawn((
                        full(),
                        sliced((m.picture)(paint), look.tile_cut, s, m.paint),
                        Part::Paint,
                        PartOf(e),
                        Pickable::IGNORE,
                        ChildOf(e),
                    ));
                }
            }
            None => {
                commands.entity(e).insert((
                    BackgroundColor(PLAIN_STONE),
                    Base(PLAIN_STONE),
                    Part::Stone,
                    PartOf(e),
                ));
                // A plain tile's paint is its edge.
                commands.spawn((
                    Node {
                        border: UiRect::all(px(1.5 * s)),
                        border_radius: BorderRadius::all(px(TILE_RADIUS * s)),
                        ..full()
                    },
                    BorderColor::all(m.paint),
                    Part::Paint,
                    PartOf(e),
                    Pickable::IGNORE,
                    ChildOf(e),
                ));
            }
        }
    }
    // The light round it, under its picture: chosen, it runs round it.
    if kind != Kind::Seal
        && let Some(lights) = m.lights.as_deref_mut()
    {
        let round = row && kind == Kind::Portrait;
        let radius = if round {
            PORTRAIT * RING / 2.0
        } else {
            TILE_RADIUS
        };
        let edge = Edge {
            out: LIGHT_OUT * s,
            radius: radius * s,
            line: 1.6 * s,
            reach: 5.0 * s,
            rounds: 0.35,
            tail: 0.22,
        };
        let light = lights.add(RunningLight {
            light: panel_art::light(m.paint, edge, false, 0.0),
        });
        commands.spawn((
            LightOf(e),
            Node {
                position_type: PositionType::Absolute,
                left: px(-LIGHT_OUT * s),
                right: px(-LIGHT_OUT * s),
                top: px(-LIGHT_OUT * s),
                bottom: px(-LIGHT_OUT * s),
                ..default()
            },
            MaterialNode(light),
            Visibility::Hidden,
            Pickable::IGNORE,
            ChildOf(e),
        ));
    }
    match kind {
        Kind::Seal => {
            let glow = SEAL * SEAL_GLOW * s;
            let off = (glow - SEAL * s) / 2.0;
            let mut behind = commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-off),
                    top: px(-off),
                    width: px(glow),
                    height: px(glow),
                    border_radius: BorderRadius::all(px(glow / 2.0)),
                    ..default()
                },
                Part::Glow,
                PartOf(e),
                Pickable::IGNORE,
                ChildOf(e),
            ));
            match &look.seal_glow {
                Some(file) => {
                    behind.insert(ImageNode::new((m.picture)(file)).with_color(Color::NONE));
                }
                None => {
                    // The seal's own circle, its light fading out past it.
                    behind.insert(BoxShadow::new(
                        Color::NONE,
                        px(0),
                        px(0),
                        px(-off),
                        px(SEAL_BLUR * s),
                    ));
                }
            }
            let mut seal =
                commands.spawn((full(), Part::Stone, PartOf(e), Pickable::IGNORE, ChildOf(e)));
            let picture = match slot.key {
                Key::End => look.end_seal.as_ref().or(look.seal.as_ref()),
                _ => look.seal.as_ref(),
            };
            match picture {
                Some(file) => {
                    seal.insert(ImageNode::new((m.picture)(file)));
                }
                None => {
                    seal.insert((
                        BackgroundColor(PLAIN_STONE),
                        Base(PLAIN_STONE),
                        BorderColor::all(m.paint),
                    ));
                    seal.entry::<Node>().and_modify(move |mut n| {
                        n.border = UiRect::all(px(3.0 * s));
                        n.border_radius = BorderRadius::all(px(SEAL / 2.0 * s));
                    });
                }
            }
            commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px(0),
                    bottom: px(0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(e),
                children![(
                    Text::new(seal_lines(&slot.label)),
                    m.font(seal_type(&slot.label)),
                    TextColor(BONE),
                    TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                    bevy::text::LetterSpacing::Px(1.0 * s),
                    m.shadow(),
                    Part::Words,
                    PartOf(e),
                    Pickable::IGNORE,
                )],
            ));
        }
        Kind::Icon | Kind::Portrait => {
            let file = slot.picture.as_deref().unwrap_or_default();
            if kind == Kind::Icon {
                commands.spawn((
                    Node {
                        width: px(ICON * s),
                        height: px(ICON * s),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode::new((m.picture)(file)),
                    Part::Picture,
                    PartOf(e),
                    Pickable::IGNORE,
                    ChildOf(e),
                ));
            } else {
                let size = PORTRAIT * s;
                let ring = PORTRAIT * RING * s;
                let out = (ring - size) / 2.0;
                let mut portrait = commands.spawn((
                    Node {
                        width: px(size),
                        height: px(size),
                        flex_shrink: 0.0,
                        margin: UiRect::vertical(px((ICON - PORTRAIT) / 2.0 * s)),
                        border_radius: BorderRadius::all(px(size / 2.0)),
                        ..default()
                    },
                    ImageNode::new((m.picture)(file)),
                    Part::Picture,
                    PartOf(e),
                    Pickable::IGNORE,
                    ChildOf(e),
                ));
                if row {
                    portrait
                        .entry::<Node>()
                        .and_modify(|mut n| n.margin = UiRect::ZERO);
                }
                let portrait = portrait.id();
                let mut edge = commands.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-out),
                        top: px(-out),
                        width: px(ring),
                        height: px(ring),
                        border_radius: BorderRadius::all(px(ring / 2.0)),
                        ..default()
                    },
                    Part::Stone,
                    PartOf(e),
                    Pickable::IGNORE,
                    ChildOf(portrait),
                ));
                match &look.ring {
                    Some(file) => {
                        edge.insert(ImageNode::new((m.picture)(file)));
                    }
                    None => {
                        edge.insert(BorderColor::all(Color::srgb(0.55, 0.45, 0.28)));
                        edge.entry::<Node>()
                            .and_modify(move |mut n| n.border = UiRect::all(px(2.0 * s)));
                    }
                }
            }
            if look.labels && !row {
                let room = WIDEST_LABELLED - 2.0 * LABEL_PAD;
                commands.spawn((
                    Node {
                        margin: UiRect::top(px(3.0 * s)),
                        ..default()
                    },
                    Text::new(crate::status_board::shortened(
                        &slot.label,
                        room,
                        LABEL_TYPE,
                    )),
                    m.font(LABEL_TYPE),
                    TextColor(BONE),
                    TextLayout::no_wrap(),
                    m.shadow(),
                    Part::Words,
                    PartOf(e),
                    Pickable::IGNORE,
                    ChildOf(e),
                ));
            }
        }
        Kind::Words | Kind::Marked => {
            let mut room = 2.0 * (WIDEST_WORDS - 2.0 * WORDS_PAD);
            let mut justify = Justify::Center;
            if let Some(paint) = slot.paint {
                // The color the choice names, a dot before its words.
                let dot = DOT * s;
                commands.entity(e).entry::<Node>().and_modify(move |mut n| {
                    n.flex_direction = FlexDirection::Row;
                    n.column_gap = px(DOT_GAP * s);
                });
                commands.spawn((
                    Node {
                        width: px(dot),
                        height: px(dot),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.0 * s)),
                        border_radius: BorderRadius::all(px(dot / 2.0)),
                        ..default()
                    },
                    BackgroundColor(paint),
                    BorderColor::all(INK),
                    Pickable::IGNORE,
                    ChildOf(e),
                ));
                room -= 2.0 * (DOT + DOT_GAP);
            }
            if let Some(file) = mark_of(slot, m.marks) {
                commands.spawn((
                    Node {
                        width: px(MARK * s),
                        height: px(MARK * s),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode::new((m.picture)(file)),
                    Part::Picture,
                    PartOf(e),
                    Pickable::IGNORE,
                    ChildOf(e),
                ));
                room = 2.0 * (WIDEST_MARKED - MARK_IN - MARK - MARK_GAP - WORDS_PAD);
                justify = Justify::Left;
            }
            commands.spawn((
                Text::new(crate::status_board::shortened(
                    &slot.label,
                    room,
                    WORDS_TYPE,
                )),
                m.font(WORDS_TYPE),
                TextColor(BONE),
                TextLayout::new(justify, LineBreak::WordBoundary),
                m.shadow(),
                Part::Words,
                PartOf(e),
                Pickable::IGNORE,
                ChildOf(e),
            ));
        }
    }
    // What it costs, on a coin over its top right corner.
    if let Some(cost) = slot.badge() {
        let size = COIN * s;
        let at = -(COIN / 2.0 - COIN_IN) * s;
        let mut coin = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(at),
                right: px(at),
                width: px(size),
                height: px(size),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(size / 2.0)),
                ..default()
            },
            Part::Stone,
            PartOf(e),
            Pickable::IGNORE,
            ChildOf(e),
        ));
        match &look.coin {
            Some(file) => {
                coin.insert(ImageNode::new((m.picture)(file)));
            }
            None => {
                coin.insert((
                    BackgroundColor(PLAIN_COIN),
                    Base(PLAIN_COIN),
                    BorderColor::all(Color::srgb(0.85, 0.7, 0.4)),
                ));
                coin.entry::<Node>()
                    .and_modify(move |mut n| n.border = UiRect::all(px(1.5 * s)));
            }
        }
        let coin = coin.id();
        commands.spawn((
            Text::new(cost.to_string()),
            m.font(COIN_TYPE),
            TextColor(BONE),
            m.shadow(),
            Part::Words,
            PartOf(e),
            Pickable::IGNORE,
            ChildOf(coin),
        ));
    }
    // How many of its piece are out and left, over the foot of its picture.
    if let Some(pips) = slot.pips {
        let light = made_light_color(m.paint);
        let figures = (pips.all() as usize > 2 * PIPS_ACROSS).then(|| {
            (
                Text::new(format!("{} of {}", pips.out, pips.all())),
                m.font(PIPS_TYPE),
                TextColor(BONE),
                Pickable::IGNORE,
            )
        });
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-PIPS_OUT * s),
                    right: px(-PIPS_OUT * s),
                    bottom: px(-PIPS_UNDER * s),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(e),
            ))
            .with_children(|foot| {
                foot.spawn((
                    PipsOn(pips),
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(3.0 * s),
                        padding: UiRect::axes(px(5.0 * s), px(3.5 * s)),
                        border: UiRect::all(px(1.0 * s)),
                        border_radius: BorderRadius::all(px(8.0 * s)),
                        ..default()
                    },
                    BackgroundColor(PLAIN_STONE),
                    BorderColor::all(Color::srgb(0.42, 0.35, 0.22)),
                    Pickable::IGNORE,
                ))
                .with_children(|plate| match figures {
                    Some(figures) => {
                        plate.spawn(figures);
                    }
                    None => spawn_pips(plate, pips, light, s, PIPS_ACROSS),
                });
            });
    }
}

/// The plate of pips on a tile, and what they count.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipsOn(pub Pips);

/// The seal pressed: it flashes as the move goes.
fn on_seal(activate: On<Activate>, mut tiles: Query<(&mut Motion, &SlotOf)>) {
    if let Ok((mut motion, of)) = tiles.get_mut(activate.entity)
        && matches!(of.press, Press::Submit | Press::End)
    {
        motion.flash = Some(0.0);
    }
}

/// Moves the bar: risen on the player's turn and settled while another plays, the crest's eye
/// open or shut, the ledge up while the row of choices shows. The halo round the eye waits for
/// the crest's picture, so that it never glows alone while the pictures load.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn move_bar(
    time: Res<Time>,
    now: Res<Now>,
    built: Res<Built>,
    images: Option<Res<Assets<Image>>>,
    mut bar: ResMut<BarMotion>,
    mut root: Query<&mut UiTransform, (With<BarRoot>, Without<Eye>, Without<Ledge>)>,
    mut dims: Query<(&mut ImageNode, Has<Crest>), (With<Dims>, Without<Eye>, Without<Ledge>)>,
    mut halos: Query<&mut BoxShadow, With<Halo>>,
    mut eyes: Query<(&mut UiTransform, &mut ImageNode, &mut Visibility), With<Eye>>,
    mut ledges: Query<
        (
            &mut Node,
            &mut UiTransform,
            Option<&mut ImageNode>,
            Option<&mut BackgroundColor>,
        ),
        (With<Ledge>, Without<Eye>, Without<BarRoot>),
    >,
) {
    let Some(showing) = now.0.as_ref().filter(|s| s.bar.is_some()) else {
        bar.set_if_neq(BarMotion::default());
        return;
    };
    let dt = time.delta_secs();
    let playing = if showing.playing { 1.0 } else { 0.0 };
    let row = if showing.shown.row.is_empty() {
        0.0
    } else {
        1.0
    };
    let next = BarMotion {
        raised: approach(bar.raised, playing, RAISE_RATE, dt),
        eye: approach(bar.eye, playing, EYE_RATE, dt),
        ledge: approach(bar.ledge, row, LEDGE_RATE, dt),
    };
    bar.set_if_neq(next);
    let s = built.scale.max(0.1);
    let raised = ease_out(bar.raised);
    for mut transform in &mut root {
        let want = Val2::px(0.0, (1.0 - raised) * SETTLE * s);
        if transform.translation != want {
            transform.translation = want;
        }
    }
    let shade = 0.72 + 0.28 * raised;
    let mut crest_drawn = false;
    for (mut image, crest) in &mut dims {
        let want = Color::linear_rgb(shade, shade, shade);
        if image.color != want {
            image.color = want;
        }
        crest_drawn |= crest
            && images
                .as_ref()
                .is_some_and(|i| i.contains(image.image.id()));
    }
    // The eye opens about its middle, from a slit, and lights.
    let open = ease_out(bar.eye);
    for (mut transform, mut image, mut visibility) in &mut eyes {
        let scale = Vec2::new(1.0, open);
        if transform.scale != scale {
            transform.scale = scale;
        }
        let light = made_light_color(showing.paint).with_alpha((open * 1.4).min(1.0));
        if image.color != light {
            image.color = light;
        }
        visibility.set_if_neq(if open > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let halo_strength = if crest_drawn { 0.55 * open } else { 0.0 };
    for mut halo in &mut halos {
        let want = made_light_color(showing.paint).with_alpha(halo_strength);
        if let Some(first) = halo.0.first_mut()
            && first.color != want
        {
            first.color = want;
        }
    }
    let up = ease_out(bar.ledge);
    for (mut node, mut transform, image, background) in &mut ledges {
        let display = if bar.ledge > 0.01 {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let want = Val2::px(0.0, (1.0 - up) * LEDGE_RISE * s);
        if transform.translation != want {
            transform.translation = want;
        }
        if let Some(mut image) = image {
            let want = Color::WHITE.with_alpha(up);
            if image.color != want {
                image.color = want;
            }
        } else if let Some(mut background) = background {
            let want = colors::PANEL.with_alpha(up);
            if background.0 != want {
                background.0 = want;
            }
        }
    }
}

/// Puts the ledge over the tile that opened its row, within the bar, as wide as its tiles in one
/// line, or in as many as the bar's room asks for ([`wrapped`]) (from how they were laid out the
/// frame before).
pub(super) fn place_ledge(
    opened: Res<Opened>,
    (built, room): (Res<Built>, Res<Room>),
    tiles: Query<(&Tile, &UiGlobalTransform, &ComputedNode, Has<SlotOf>)>,
    frames: Query<(&ComputedNode, &UiGlobalTransform), With<Frame>>,
    mut ledges: Query<(&mut Node, &ComputedNode), With<Ledge>>,
) {
    let Some(icon) = opened.icon else {
        return;
    };
    let (Ok((frame, frame_at)), Ok((mut node, ledge))) = (frames.single(), ledges.single_mut())
    else {
        return;
    };
    let Some((_, tile_at, ..)) = tiles
        .iter()
        .find(|(t, ..)| !t.row && t.key == Key::Icon(icon))
    else {
        return;
    };
    let inverse = frame.inverse_scale_factor();
    let gap = GAP * built.scale;
    let widths: Vec<f32> = tiles
        .iter()
        .filter(|(t, .., stays)| t.row && *stays)
        // Not `size`: what a tile is rounded to follows from where the ledge stands, and where it
        // stands from this, so the row would shift to and fro by a pixel at every frame.
        .map(|(_, _, laid, _)| laid.unrounded_size().x * inverse)
        .collect();
    // Before they are laid out they have no width.
    if !widths.is_empty() && widths.iter().all(|w| *w > 0.0) {
        let line = widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32;
        let insets = ledge.padding.min_inset.x + ledge.padding.max_inset.x;
        let across = (room.width > 0.0)
            .then_some(room.width - insets * inverse)
            .and_then(|room| wrapped(&widths, gap, room))
            .unwrap_or(line);
        // A little over, for the pixels its tiles are rounded to.
        let want = px(across.ceil() + 2.0);
        if node.width != want {
            node.width = want;
        }
    }
    let frame_left = frame_at.translation.x - frame.unrounded_size().x / 2.0;
    let left = ledge_left(
        (tile_at.translation.x - frame_left) * inverse,
        ledge.unrounded_size().x * inverse,
        frame.unrounded_size().x * inverse,
    );
    let want = px(left.round());
    if node.left != want {
        node.left = want;
    }
}

type TileMoving<'w> = (
    Entity,
    &'w Tile,
    &'w mut Motion,
    Option<&'w SlotOf>,
    &'w Hovered,
    Has<Pressed>,
    &'w ComputedNode,
    &'w mut Node,
    &'w mut UiTransform,
    &'w mut ZIndex,
    &'w mut BoxShadow,
    &'w mut Look,
);

/// Moves each tile on and sets how it is drawn; a tile that has left goes.
pub(super) fn move_tiles(
    mut commands: Commands,
    time: Res<Time>,
    bar: Res<BarMotion>,
    built: Res<Built>,
    lines: Query<&Children>,
    is_tile: Query<(), With<Tile>>,
    mut tiles: Query<TileMoving>,
) {
    let dt = time.delta_secs();
    let s = built.scale.max(0.1);
    let breath = (time.elapsed_secs() / BREATH).fract();
    // The first tile of the bar's line and of the row's (the ledge and crest are not in them).
    let firsts: Vec<Entity> = [built.frame, built.ledge]
        .into_iter()
        .flatten()
        .filter_map(|line| lines.get(line).ok())
        .filter_map(|children| children.iter().find(|c| is_tile.contains(*c)))
        .collect();
    for (
        e,
        tile,
        mut motion,
        of,
        hovered,
        pressed,
        computed,
        mut node,
        mut transform,
        mut z,
        mut glow,
        mut look,
    ) in &mut tiles
    {
        let state = State {
            live: of.is_some_and(SlotOf::live),
            on: of.is_some_and(|o| o.on),
            hovered: hovered.get(),
            pressed,
        };
        step(&mut motion, state, dt);
        // A row closing takes its tiles with it once the ledge is down.
        let gone = (motion.leaving && motion.shown <= 0.0)
            || (tile.row && of.is_none() && bar.ledge <= 0.01);
        if gone {
            commands.entity(e).despawn();
            continue;
        }
        let mut d = drawn(&motion, tile.kind, bar.raised, breath);
        if tile.row {
            d.alpha *= ease_out(bar.ledge);
        }
        if *look != Look(d) {
            *look = Look(d);
        }
        // Its room in the row: as it arrives or leaves, the bar opens or closes up by it.
        let wide = match computed.size().x * computed.inverse_scale_factor() {
            w if w > 1.0 => w,
            _ => tile.width * s,
        };
        // Back and the seal stand apart, with more room before them.
        let before = if tile.apart && !tile.row {
            (SEAL_GAP - GAP) * s
        } else {
            0.0
        };
        let (left, right) = room_margins(d.room, wide, GAP * s, before, firsts.contains(&e));
        let (left, right) = (px(left), px(right));
        if node.margin.left != left {
            node.margin.left = left;
        }
        if node.margin.right != right {
            node.margin.right = right;
        }
        let want = UiTransform {
            translation: Val2::px(0.0, -d.lift * s),
            scale: Vec2::splat(d.scale),
            ..default()
        };
        if *transform != want {
            *transform = want;
        }
        // What is lifted or lit is drawn over its neighbours, its glow too.
        let over = ZIndex(i32::from(d.glow > 0.01 || d.light > 0.01 || d.scale > 1.0));
        if *z != over {
            *z = over;
        }
        if tile.kind != Kind::Seal
            && let Some(first) = glow.0.first_mut()
        {
            let want = made_light_color(tile.paint).with_alpha(0.8 * d.glow * d.alpha);
            if first.color != want {
                first.color = want;
            }
        }
    }
}

type PartDrawing<'w> = (
    &'w Part,
    &'w PartOf,
    Option<&'w Base>,
    Option<&'w mut ImageNode>,
    Option<&'w mut BackgroundColor>,
    Option<&'w mut BorderColor>,
    Option<&'w mut TextColor>,
    Option<&'w mut TextShadow>,
    Option<&'w mut BoxShadow>,
);

/// Draws each part of a tile as its tile is drawn: its stone and picture bright or dim, its
/// paint as strong as it is lit, its words, the seal's glow.
pub(super) fn paint_parts(
    tiles: Query<(&Tile, &Look)>,
    mut parts: Query<PartDrawing, Without<LightOf>>,
) {
    for (part, of, base, image, background, border, text, shadow, boxed) in &mut parts {
        let Ok((tile, look)) = tiles.get(of.0) else {
            continue;
        };
        let d = look.0;
        match part {
            Part::Stone => {
                let tint = tone(d.stone, d.cold, d.alpha);
                if let Some(mut image) = image {
                    if image.color != tint {
                        image.color = tint;
                    }
                } else if let Some(mut background) = background {
                    let plain = base.map_or(PLAIN_STONE, |b| b.0).to_linear();
                    let t = tint.to_linear();
                    let want = Color::linear_rgba(
                        plain.red * t.red,
                        plain.green * t.green,
                        plain.blue * t.blue,
                        d.alpha,
                    );
                    if background.0 != want {
                        background.0 = want;
                    }
                }
            }
            Part::Paint => {
                let want = tile.paint.with_alpha(d.paint * d.alpha);
                if let Some(mut image) = image {
                    if image.color != want {
                        image.color = want;
                    }
                } else if let Some(mut border) = border {
                    let edge = BorderColor::all(want);
                    if *border != edge {
                        *border = edge;
                    }
                }
            }
            Part::Picture => {
                if let Some(mut image) = image {
                    let want = tone(d.picture, d.cold, d.alpha);
                    if image.color != want {
                        image.color = want;
                    }
                }
            }
            Part::Words => {
                if let Some(mut text) = text {
                    let t = tone(0.55 + 0.45 * (1.0 - d.cold), d.cold, d.alpha).to_linear();
                    let bone = BONE.to_linear();
                    let want = Color::linear_rgba(
                        bone.red * t.red,
                        bone.green * t.green,
                        bone.blue * t.blue,
                        d.alpha,
                    );
                    if text.0 != want {
                        text.0 = want;
                    }
                }
                if let Some(mut shadow) = shadow {
                    let want = INK.with_alpha(0.9 * d.alpha);
                    if shadow.color != want {
                        shadow.color = want;
                    }
                }
            }
            Part::Glow => {
                let want = tile.paint.with_alpha(d.glow * d.alpha);
                if let Some(mut image) = image {
                    if image.color != want {
                        image.color = want;
                    }
                } else if let Some(mut boxed) = boxed
                    && let Some(first) = boxed.0.first_mut()
                {
                    let light = made_light_color(tile.paint).with_alpha(0.8 * d.glow * d.alpha);
                    if first.color != light {
                        first.color = light;
                    }
                }
            }
        }
    }
}

/// The light round each tile chosen, as strong as its motion says.
pub(super) fn light_tiles(
    tiles: Query<&Look>,
    mut lights: Query<(&LightOf, &MaterialNode<RunningLight>, &mut Visibility)>,
    materials: Option<ResMut<Assets<RunningLight>>>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    for (of, node, mut visibility) in &mut lights {
        let Ok(look) = tiles.get(of.0) else {
            continue;
        };
        let strength = look.0.light * look.0.alpha;
        visibility.set_if_neq(if strength > 0.01 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let Some(material) = materials.get(&node.0) else {
            continue;
        };
        if (material.light.motion.w - strength).abs() > 0.005
            && let Some(mut material) = materials.get_mut(&node.0)
        {
            material.light.motion.w = strength;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(m: &mut Motion, state: State, seconds: f32) {
        for _ in 0..(seconds / DT).round() as usize {
            step(m, state, DT);
        }
    }

    fn live() -> State {
        State {
            live: true,
            ..State::default()
        }
    }

    /// A picture's tile is square, or as wide as its label lettered under it (up to the
    /// widest); words take a line, or two once they are long; the seal is its own size.
    #[test]
    fn a_tile_is_as_wide_as_what_it_shows() {
        assert_eq!(width(Kind::Icon, "Go somewhere far away", false), TILE);
        assert_eq!(width(Kind::Portrait, "Go", true), TILE);
        assert_eq!(
            width(Kind::Icon, "Go somewhere very far away indeed", true),
            WIDEST_LABELLED
        );
        let middling = width(Kind::Icon, "Build a Tower Here", true);
        assert!(middling > TILE && middling < WIDEST_LABELLED, "{middling}");
        assert_eq!(width(Kind::Words, "Pass", false), TILE);
        let one = width(Kind::Words, "Call a Beast", false);
        let two = width(Kind::Words, "Call a Beast to the den of the hills", false);
        assert!(one > TILE && one < WIDEST_WORDS, "{one}");
        assert!(two <= WIDEST_WORDS && two > one, "in two lines: {two}");
        assert_eq!(width(Kind::Seal, "Submit", true), SEAL);
        assert_eq!(tile_height(true), LABELLED);
        assert_eq!(tile_height(false), TILE);
    }

    fn slot(key: Key, picture: Option<&str>) -> Slot {
        Slot {
            key,
            picture: picture.map(String::from),
            portrait: false,
            label: "Chant a long song".into(),
            hint: String::new(),
            press: Press::Nothing,
            on: false,
            aims: Default::default(),
            piece: None,
            cost: None,
            note: String::new(),
            paint: None,
            pips: None,
            order: Vec::new(),
        }
    }

    /// A choice the look marks keeps its words, the mark beside them; a choice with a picture,
    /// an icon or the seal has none. The seal has more room before it than a tile.
    #[test]
    fn a_marked_tile_has_its_mark_beside_its_words() {
        let marks: BTreeMap<String, String> = [("chant".to_string(), "scroll.png".to_string())]
            .into_iter()
            .collect();
        let chant = slot(Key::Choice("chant".into()), None);
        assert_eq!(mark_of(&chant, &marks), Some("scroll.png"));
        assert_eq!(Kind::of(&chant, mark_of(&chant, &marks)), Kind::Marked);
        let pictured = slot(Key::Choice("chant".into()), Some("chant.png"));
        assert_eq!(mark_of(&pictured, &marks), None, "a picture wins");
        assert_eq!(Kind::of(&pictured, None), Kind::Icon);
        assert_eq!(mark_of(&slot(Key::Icon(0), None), &marks), None);
        assert_eq!(Kind::of(&slot(Key::Submit, None), None), Kind::Seal);
        let words = width(Kind::Words, &chant.label, false);
        let marked = width(Kind::Marked, &chant.label, false);
        assert!(
            marked > words && marked <= WIDEST_MARKED,
            "{words} {marked}"
        );
        assert_eq!(
            width(Kind::Marked, "Go", false),
            MARK_IN + MARK + MARK_GAP + WORDS_PAD + words_width("Go", WORDS_TYPE),
            "the mark and the words beside it"
        );
        assert_eq!(
            room_of(Kind::Seal, "Done", false, true),
            SEAL + SEAL_GAP - GAP
        );
        assert_eq!(room_of(Kind::Icon, "Go", false, false), TILE);
    }

    /// Back stands apart from the choices before it, beside the seal; without it, the seal does.
    #[test]
    fn back_stands_apart_beside_the_seal() {
        let go = slot(Key::Choice("go".into()), None);
        let back = slot(Key::Back, None);
        let seal = slot(Key::Submit, None);
        let with = [go.clone(), back.clone(), seal.clone()];
        assert_eq!(
            (0..3).map(|i| apart(&with, i)).collect::<Vec<_>>(),
            [false, true, false]
        );
        let without = [go, seal];
        assert_eq!(
            (0..2).map(|i| apart(&without, i)).collect::<Vec<_>>(),
            [false, true]
        );
        assert!(apart(&[back], 0));
    }

    /// A tile arriving among others opens its line as it comes; one of a line new as a whole
    /// stands in its place from the start, only showing as it comes; both close up leaving.
    #[test]
    fn a_new_line_arrives_in_place() {
        let mut among = Motion::arriving(0.0, State::default());
        let mut alone = Motion::arriving(0.0, State::default()).in_place();
        step(&mut among, State::default(), ARRIVE / 2.0);
        step(&mut alone, State::default(), ARRIVE / 2.0);
        let (a, b) = (
            drawn(&among, Kind::Icon, 1.0, 0.0),
            drawn(&alone, Kind::Icon, 1.0, 0.0),
        );
        assert!(a.room > 0.2 && a.room < 0.8, "{}", a.room);
        assert_eq!(b.room, 1.0);
        assert_eq!(a.alpha, b.alpha, "both show alike");
        alone.leaving = true;
        step(&mut alone, State::default(), LEAVE / 2.0);
        assert!(
            drawn(&alone, Kind::Icon, 1.0, 0.0).room < 1.0,
            "it closes up as it leaves"
        );
    }

    /// The glow round a tile under the pointer is gone before the tile beside it, and so is the
    /// seal's where the look draws none; each still reaches out a little past its own.
    #[test]
    fn a_glow_hugs_its_tile() {
        let glow = glow_reach(GLOW_SPREAD, GLOW_BLUR);
        assert!(glow > 4.0 && glow < GAP, "{glow}");
        let seal = glow_reach(0.0, SEAL_BLUR);
        assert!(seal > 8.0 && seal < SEAL_GAP, "{seal}");
        // As Bevy reads it: a sigma of 16 lit the tiles beside it.
        assert!(glow_reach(2.0, 16.0) > 3.0 * GAP);
    }

    /// A tile with no room takes none of its line, the line's first never standing out past
    /// its start.
    #[test]
    fn a_row_too_long_for_the_bars_room_takes_lines_about_as_long_as_each_other() {
        let words = [200.0; 9];
        assert_eq!(wrapped(&words[..5], 10.0, 1100.0), None, "all in one line");
        // Nine at five to a line: five and four, no wider than five.
        let across = wrapped(&words, 10.0, 1200.0).unwrap();
        assert!((1040.0..1060.0).contains(&across), "{across}");
        // Six at five to a line: three and three.
        let across = wrapped(&words[..6], 10.0, 1100.0).unwrap();
        assert!((620.0..640.0).contains(&across), "{across}");
        assert_eq!(wrapped(&[300.0, 300.0], 10.0, 100.0), Some(300.0));
    }

    #[test]
    fn a_tile_gives_up_its_room_within_its_line() {
        assert_eq!(room_margins(1.0, 76.0, 10.0, 0.0, false), (0.0, 0.0));
        assert_eq!(room_margins(1.0, 88.0, 10.0, 6.0, false), (6.0, 0.0));
        assert_eq!(room_margins(0.0, 76.0, 10.0, 0.0, false), (-86.0, 0.0));
        assert_eq!(room_margins(0.0, 76.0, 10.0, 0.0, true), (0.0, -86.0));
        let (left, right) = room_margins(0.5, 76.0, 10.0, 0.0, true);
        assert_eq!((left, right), (0.0, -43.0));
    }

    /// The seal is last, quiet while nothing may be sent, and has one word in every state.
    #[test]
    fn the_seal_is_last_with_one_word() {
        let mut showing = Showing {
            shown: super::super::Shown {
                slots: vec![slot(Key::Icon(0), Some("go.png"))],
                row: vec![],
            },
            paint: Color::WHITE,
            bar: Some(BarLook::default()),
            marks: BTreeMap::new(),
            playing: true,
            seal: ("Done".into(), "Ends the turn.".into()),
            end: None,
        };
        let quiet = bar_slots(&showing);
        let seal = quiet.last().unwrap();
        assert_eq!((&seal.key, seal.label.as_str()), (&Key::Submit, "Done"));
        assert_eq!(seal.press, Press::Nothing);
        let mut submit = slot(Key::Submit, None);
        submit.label = "Submit".into();
        submit.press = Press::Submit;
        showing.shown.slots.push(submit);
        let ready = bar_slots(&showing);
        assert_eq!(ready.len(), 2);
        let seal = ready.last().unwrap();
        assert_eq!((seal.label.as_str(), &seal.press), ("Done", &Press::Submit));
        // With another that ends the turn, that is the last, and both are always there.
        showing.end = Some(("End Turn".into(), "Ends the turn.".into()));
        let two = |showing: &Showing| -> Vec<(Key, Press)> {
            let slots = bar_slots(showing).into_iter().skip(1);
            slots.map(|s| (s.key, s.press)).collect()
        };
        assert_eq!(
            two(&showing),
            [(Key::Submit, Press::Submit), (Key::End, Press::Nothing)]
        );
        let mut end = slot(Key::End, None);
        end.press = Press::End;
        showing.shown.slots[1] = end;
        assert_eq!(
            two(&showing),
            [(Key::Submit, Press::Nothing), (Key::End, Press::End)]
        );
        let slots = bar_slots(&showing);
        assert_eq!(Kind::of(&slots[2], None), Kind::Seal);
        assert_eq!([apart(&slots, 1), apart(&slots, 2)], [true, false]);
    }

    /// The seal's word is lettered as large as its band lets it be.
    #[test]
    fn the_seals_word_fits_its_band() {
        assert_eq!(seal_type("Done"), SEAL_TYPE);
        let long = seal_type("Submit");
        assert!(
            long < SEAL_TYPE && 6.0 * long * CAPS_WIDTH <= SEAL_BAND + 0.01,
            "{long}"
        );
        assert_eq!(seal_type("End Turn"), SEAL_TYPE, "in two lines");
        assert_eq!(seal_lines("End Turn"), "END\nTURN");
        assert_eq!(
            seal_type("A very long word"),
            SEAL_TYPE * 0.6,
            "never smaller than this"
        );
    }

    /// The ledge stands over the middle of the tile that opened it, kept within the bar, or
    /// centred on the bar where it is the wider.
    #[test]
    fn the_ledge_stands_over_the_tile_that_opened_it() {
        assert_eq!(ledge_left(300.0, 200.0, 1000.0), 200.0);
        assert_eq!(ledge_left(50.0, 200.0, 1000.0), 0.0);
        assert_eq!(ledge_left(950.0, 200.0, 1000.0), 800.0);
        assert_eq!(ledge_left(500.0, 1200.0, 1000.0), -100.0);
    }

    /// The bar is the window's height's size, as the status board is, and smaller where its
    /// tiles would not fit their room in one line, but never below the tightest.
    #[test]
    fn the_bar_follows_the_window_and_shrinks_to_fit_its_room() {
        let tiles = [TILE, TILE, TILE, SEAL];
        assert_eq!(fit(1080.0, 0.0, &tiles), 1.0);
        assert_eq!(fit(1080.0, 1600.0, &tiles), 1.0);
        assert_eq!(fit(720.0, 1000.0, &tiles), SMALLEST);
        assert_eq!(fit(2160.0, 4000.0, &tiles), LARGEST);
        let full = 2.0 * PAD_X + 3.0 * TILE + SEAL + 3.0 * GAP;
        let tight = fit(1080.0, full * 0.8, &tiles);
        assert!((TIGHTEST..1.0).contains(&tight), "{tight}");
        assert!(full * tight <= full * 0.8 + 0.01, "it fits");
        assert_eq!(fit(1080.0, 50.0, &tiles), TIGHTEST, "then it wraps");
        let stepped = fit(1000.0, 0.0, &tiles) * 40.0;
        assert!(
            (stepped - stepped.round()).abs() < 1e-4,
            "in steps of a fortieth"
        );
    }

    /// A tile leaving fades where it stood: after the one it stood after, or first.
    #[test]
    fn a_tile_leaving_stays_where_it_stood_until_it_has_gone() {
        assert_eq!(order(&[1, 2, 3], &[1, 3]), [1, 2, 3]);
        assert_eq!(order(&[1, 2, 3], &[2, 3]), [1, 2, 3]);
        assert_eq!(order(&[1, 2, 3], &[3, 4]), [1, 2, 3, 4]);
        assert_eq!(order(&[1, 2], &[5, 2, 6]), [1, 5, 2, 6]);
        assert_eq!(order(&[1, 2, 3], &[]), [1, 2, 3]);
        assert_eq!(order::<u8>(&[], &[7, 8]), [7, 8]);
    }

    /// A tile arrives after its turn, fading and sliding up as the bar opens for it, and
    /// leaves fading as the bar closes up after it.
    #[test]
    fn a_tile_arrives_in_its_turn_and_leaves() {
        let mut m = Motion::arriving(STAGGER * 2.0, live());
        let d = drawn(&m, Kind::Icon, 1.0, 0.0);
        assert_eq!((d.alpha, d.room), (0.0, 0.0));
        assert!(d.lift < 0.0, "below where it stands: {}", d.lift);
        run(&mut m, live(), STAGGER * 2.0);
        assert_eq!(m.shown, 0.0, "it waits its turn");
        run(&mut m, live(), ARRIVE / 2.0);
        let d = drawn(&m, Kind::Icon, 1.0, 0.0);
        assert!(d.alpha > 0.5 && d.room > 0.3 && d.room < 0.9, "{d:?}");
        run(&mut m, live(), ARRIVE);
        let d = drawn(&m, Kind::Icon, 1.0, 0.0);
        assert_eq!((d.alpha, d.room, d.lift, d.scale), (1.0, 1.0, 0.0, 1.0));
        m.leaving = true;
        run(&mut m, live(), LEAVE / 2.0);
        assert!(m.shown > 0.0 && m.shown < 1.0);
        run(&mut m, live(), LEAVE);
        assert_eq!(drawn(&m, Kind::Icon, 1.0, 0.0).room, 0.0);
    }

    /// May be chosen: bright, in some of the seat's paint. May not: dim and cold, no paint and
    /// no glow, and the pointer over it changes nothing. Pointed at: lifted, larger, glowing
    /// in the seat's paint, within 150 ms. Pressed: sunk, within 100 ms. Chosen: it pops, and
    /// the light runs round it until it is no longer.
    #[test]
    fn each_state_of_a_tile_is_drawn_its_own_way_and_quickly() {
        let mut lit = Motion::arriving(0.0, live());
        run(&mut lit, live(), 1.0);
        let bright = drawn(&lit, Kind::Icon, 1.0, 0.0);
        let mut dim = Motion::arriving(0.0, State::default());
        let hovered_dim = State {
            hovered: true,
            ..State::default()
        };
        run(&mut dim, hovered_dim, 1.0);
        let faint = drawn(&dim, Kind::Icon, 1.0, 0.0);
        assert!(bright.stone > faint.stone && bright.picture > faint.picture);
        assert_eq!((bright.cold, faint.cold), (0.0, 1.0));
        assert!(bright.paint > 0.0);
        assert_eq!((faint.paint, faint.glow, faint.lift), (0.0, 0.0, 0.0));

        let hovered = State {
            hovered: true,
            ..live()
        };
        let mut pointed = lit.clone();
        run(&mut pointed, hovered, 0.15);
        let up = drawn(&pointed, Kind::Icon, 1.0, 0.0);
        assert!(
            up.glow > 0.95 && up.lift > LIFT * 0.95 && up.scale > 1.0,
            "{up:?}"
        );
        assert!(up.paint > bright.paint);

        let pressed = State {
            pressed: true,
            ..hovered
        };
        run(&mut pointed, pressed, 0.1);
        let down = drawn(&pointed, Kind::Icon, 1.0, 0.0);
        assert!(
            down.lift < up.lift - SINK * 0.9 && down.scale < up.scale,
            "{down:?}"
        );

        let chosen = State { on: true, ..live() };
        let mut on = lit.clone();
        on.pop = Some(0.0);
        run(&mut on, chosen, POP / 3.0);
        assert!(drawn(&on, Kind::Icon, 1.0, 0.0).scale > 1.0, "it pops");
        run(&mut on, chosen, 1.0);
        let d = drawn(&on, Kind::Icon, 1.0, 0.0);
        assert!(d.light > 0.99 && d.paint > 0.99 && d.scale == 1.0, "{d:?}");
        run(&mut on, live(), 1.0);
        assert_eq!(drawn(&on, Kind::Icon, 1.0, 0.0).light, 0.0);
    }

    /// While another seat plays the bar is settled: its tiles dimmer and their paint fainter.
    #[test]
    fn a_settled_bar_is_dimmer() {
        let mut m = Motion::arriving(0.0, live());
        run(&mut m, live(), 1.0);
        let risen = drawn(&m, Kind::Icon, 1.0, 0.0);
        let settled = drawn(&m, Kind::Icon, 0.0, 0.0);
        assert!(settled.stone < risen.stone && settled.paint < risen.paint);
        assert_eq!(settled.alpha, risen.alpha);
    }

    /// What may now be chosen lights after those lighting before it; what may no longer be
    /// dims at once.
    #[test]
    fn tiles_lighting_together_light_one_after_another() {
        let mut m = Motion::arriving(0.0, State::default());
        run(&mut m, State::default(), 1.0);
        m.wait = STAGGER * 2.0;
        run(&mut m, live(), STAGGER);
        assert_eq!(m.live, 0.0, "waits its turn");
        run(&mut m, live(), STAGGER * 2.0 + 1.0);
        assert_eq!(m.live, 1.0);
        let mut m = Motion::arriving(0.0, live());
        m.wait = 1.0;
        step(&mut m, State::default(), DT);
        assert!(m.live < 1.0, "dims at once");
    }

    /// The seal is quiet until the move may be sent; then it breathes in the seat's paint, and
    /// flashes as it is pressed.
    #[test]
    fn the_seal_breathes_once_the_move_may_be_sent() {
        let mut quiet = Motion::arriving(0.0, State::default());
        run(&mut quiet, State::default(), 1.0);
        assert_eq!(drawn(&quiet, Kind::Seal, 1.0, 0.25).glow, 0.0);
        let mut ready = Motion::arriving(0.0, live());
        run(&mut ready, live(), 1.0);
        let glows: Vec<f32> = (0..8)
            .map(|i| drawn(&ready, Kind::Seal, 1.0, i as f32 / 8.0).glow)
            .collect();
        let (least, most) = glows
            .iter()
            .fold((1.0_f32, 0.0_f32), |(l, m), g| (l.min(*g), m.max(*g)));
        assert!(least > 0.1 && most > least + 0.3, "{glows:?}");
        assert_eq!(
            drawn(&ready, Kind::Seal, 1.0, 0.0).light,
            0.0,
            "no light runs round it"
        );
        let mut flashing = ready.clone();
        flashing.flash = Some(0.0);
        let d = drawn(&flashing, Kind::Seal, 1.0, 0.75);
        assert!(d.glow == 1.0 && d.stone > drawn(&ready, Kind::Seal, 1.0, 0.75).stone);
        run(&mut flashing, live(), FLASH + 0.05);
        assert_eq!(flashing.flash, None);
    }

    /// A pop grows quickly a tenth larger and settles back.
    #[test]
    fn a_pop_grows_and_settles() {
        assert_eq!(pop(0.0), 0.0);
        let most = (0..30).map(|i| pop(i as f32 / 100.0)).fold(0.0, f32::max);
        assert!(most > POP_GROW * 0.9 && most <= POP_GROW * 1.2, "{most}");
        assert!(pop(POP * 0.999) < 0.01);
        assert_eq!(pop(POP), 0.0);
        assert_eq!(approach(0.0, 1.0, 10.0, 10.0), 1.0);
        assert!(approach(0.0, 1.0, 10.0, 0.1) > 0.6);
    }

    /// A tile's picture is multiplied by its tone: as bright as it is, and bluer as it is cold.
    #[test]
    fn a_cold_tone_is_dim_and_blue() {
        let warm = tone(1.0, 0.0, 1.0).to_linear();
        assert_eq!(
            (warm.red, warm.green, warm.blue, warm.alpha),
            (1.0, 1.0, 1.0, 1.0)
        );
        let cold = tone(0.5, 1.0, 0.5).to_linear();
        assert!(cold.blue > cold.red && cold.red < 0.5 && cold.alpha == 0.5);
    }
}
