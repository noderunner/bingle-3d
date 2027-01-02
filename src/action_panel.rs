//! The action panel: a card along the window's bottom with an icon for each of the actions a
//! seat may take, for a game whose look has `[action_panel]` (look format 16; its costs and
//! facts, 17). Nothing here names a game: the look says which picture stands for which of the
//! game's actions (by a selection's `action`), and the server, as ever, what may be selected and
//! what each action is called.
//!
//! - **An icon** stands for the selections of its actions that the gestures made so far could
//!   still become (`Turn::next_gestures`). What a click on it does depends on what comes next
//!   towards them: one choice, which it makes (build a tower); several, which it shows in a row
//!   over the panel, each the picture of the piece it stands for (call which beast); or a
//!   click on the board (move: where from), whose positions it lights. With none of its
//!   selections open it is faint, and a click does nothing.
//! - **What is done with a piece where it stands** (a menu's `stays`, format 70) is an entry of
//!   its icon's row: a click on it makes the pieces it may be done with glow, and a click on one
//!   does it (`picks.rs`). Such a menu is on the panel whether anything of it is open or not, and
//!   its row shows all it has, what is not open faint.
//! - **An icon with no picture** is the choices themselves, side by side on the panel, each the
//!   picture of the piece it stands for (`ActionIcon::pieces` where its selections name none).
//!   So is a menu that folds (`folds`, format 108) while all its choices are of one piece.
//! - **Any other choice open** that no icon stands for (an ability of a card, Pass) is a tile with
//!   the action's label, even where a click on the board would make it for the player.
//! - **Submit**, last, is the one way a move is sent, as Enter is: a tile there whenever the
//!   move may be sent as it is, or ended by one choice (`Turn::can_play`, *Play*). That choice
//!   may be one the look says ends the turn (`[action_panel] submit`: Done), which is then no
//!   tile of its own: *Submit* makes it, called as the game calls it, and sends the move once
//!   the server says it is whole.
//! - **The pointer over an icon** rims it in the paint of the seat being played and lights, on
//!   the board, the positions its selections go to next ([`PanelAim`], which `board.rs` lights);
//!   the card of words beside the pointer says the action's label and what it does (its
//!   `hint`). An icon chosen (its row open, its positions lit, or its choice made) stays rimmed,
//!   and its positions lit, until the move goes on; it has no card where that would say its
//!   label alone.
//! - **What a choice costs now**, where the look names the view's map of it
//!   (`[action_panel.costs]`), is a number on a disc over its icon's corner: on one that stands
//!   for a piece whatever it is, on any other where it costs something. Its card says it too,
//!   then what the view says of the piece it stands for (`[action_panel.facts]`: a unit's
//!   strength).
//! - **A picture for any choice** (`[action_panel.pictures]`, format 47, by the choice's value):
//!   a tile that would show the choice's words shows the look's picture instead.
//! - It makes the sounds of the game's own: a soft tick as the pointer comes onto an icon that
//!   may be chosen, and a tock as one is (`sounds::Cue`).
//!
//! The game's panel then offers no button for an action, nor *Play* (`game_panel::your_turn`):
//! pieces, counts and *Back* stay there. [`shown`], what the panel shows of a turn, has no Bevy
//! in it.
//!
//! **Where the game's panel stands aside** while the game is played (`game_panel::Aside`: a
//! game whose look has a status board), the panel takes over what it said and offered of the
//! turn, with or without `[action_panel]` (the plain card then, its actions all tiles): a tile
//! for each choice the game's panel would have offered as a button (`game_panel::offered`: a
//! piece, by its picture where the look has one; a color, its paint beside its words), *Try
//! again* where the server could not say what may be played, and *Back*, beside *Submit*
//! ([`with_the_rest`]); and a plaque over it says what the turn asks (`plaque.rs`). It stands in
//! the room the game's panel leaves, centred under the board (`camera::Room`).
//!
//! **How it is drawn**: a plain dark card of square buttons, or, for a game whose look has
//! `[action_panel.bar]` (format 47), a bar in the look's own art that moves with the turn
//! (`bar.rs`). Both draw what [`Now`] says, and both are clicked, pointed at and explained the
//! same way, through [`SlotOf`].

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::appearance::{ActionIcon, ActionPanelLook, Appearances, BarLook};
use crate::browser::colors;
use crate::camera;
use crate::fonts::UiFonts;
use crate::game_panel::{self, choice_label};
use crate::moment::Waits;
use crate::net::api::{ActionDef, GameInfo, Gesture, LegalSelection, Position};
use crate::net::{Net, WatchStatus};
use crate::picks;
use crate::play::{self, Outcome, Stage, Turn};
use crate::sounds::Cue;
use crate::spread;
use crate::status_board::card_sheet::Pips;
use crate::words_card::{Mark, Say, Saying, Words};

pub mod bar;
pub mod plaque;

pub struct ActionPanelPlugin;

impl Plugin for ActionPanelPlugin {
    fn build(&self, app: &mut App) {
        crate::panel_art::add_to(app);
        app.add_plugins(ActionPanelSystems);
    }
}

/// The systems alone, without the light's shader and its renderer: what a test with no window
/// adds.
pub struct ActionPanelSystems;

/// The systems that say what the panel shows: what draws it elsewhere (`slab_buttons.rs`) runs after.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shows;

impl Plugin for ActionPanelSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<PanelAim>()
            .init_resource::<PointedElsewhere>()
            .init_resource::<Opened>()
            .init_resource::<Now>()
            .init_resource::<plaque::Asked>()
            .init_resource::<Pictures>()
            .init_resource::<Saying>()
            .init_resource::<spread::Open>()
            .init_resource::<bar::Room>()
            .init_resource::<bar::BarMotion>()
            .init_resource::<bar::Built>()
            .add_message::<Cue>()
            .add_systems(Startup, (spawn_bar, bar::spawn_root, plaque::spawn_root))
            .add_systems(
                Update,
                (
                    forget,
                    prefer,
                    read,
                    plaque::read,
                    rebuild,
                    bar::build,
                    plaque::build,
                    style,
                    tick,
                    bar::move_bar,
                    bar::place_ledge,
                    bar::move_tiles,
                    bar::paint_parts,
                    bar::light_tiles,
                    aim,
                    place,
                    plaque::fade,
                    plaque::place,
                )
                    .chain()
                    .in_set(Shows)
                    // What is chosen on wheels is known by then, and not offered here as well.
                    .after(spread::Waited)
                    .before(crate::cursor::Sense),
            )
            .add_systems(Update, explain.in_set(Say));
    }
}

/// Whether a game's look has an action panel.
pub fn has_panel(appearances: &Appearances, game: &str) -> bool {
    panel_of(appearances, game).is_some()
}

fn panel_of<'a>(appearances: &'a Appearances, game: &str) -> Option<&'a ActionPanelLook> {
    appearances
        .for_game(game)?
        .action_panel
        .as_ref()
        .filter(|p| !p.icons.is_empty())
}

/// The positions the panel points at on the board, lit there whether the player lights the
/// legal moves or not (`board::show_turn`).
#[derive(Resource, Debug, Default, PartialEq)]
pub struct PanelAim(pub Aims);

/// Positions some selections go to next on the board, each with the choices they are of: what is
/// chosen just before the click there (an action, by its value).
pub type Aims = BTreeMap<String, BTreeSet<String>>;

/// Where the selections of a slot pointed at elsewhere than in the window go next on the board: a
/// button lying on the board itself (`slab_buttons.rs`), which are lit as an icon's are.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct PointedElsewhere(pub Option<Aims>);

/// Which icon the player opened (its choices shown, or its positions lit) towards the selection
/// being made. Forgotten once a gesture is made, or the turn moves on.
#[derive(Resource, Debug, Default)]
pub struct Opened {
    at: Option<At>,
    icon: Option<usize>,
    /// Which of its `stays` is chosen.
    stay: Option<usize>,
}

impl Opened {
    /// The place of the icon opened in the look's list, if one is.
    pub fn icon(&self) -> Option<usize> {
        self.icon
    }

    /// Closes what is opened, and whether anything was: a controller's way back from it
    /// (`gamepad.rs`), where the mouse clicks the icon again.
    pub fn shut(&mut self) -> bool {
        self.stay = None;
        self.icon.take().is_some()
    }
}

/// Where a turn stands: its room, the move it began at, the selections made and the gestures
/// made towards the next.
type At = (String, u64, usize, usize);

/// What an icon or a tile is, for the hover card and the lit positions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    /// The look's icon of this place in its list.
    Icon(usize),
    /// A choice, by its value: one of an icon's, or a tile.
    Choice(String),
    /// What the look's icon of the first place offers in the second of its `stays`.
    Stay(usize, usize),
    /// *Try again*.
    Again,
    /// *Back*.
    Back,
    /// *Submit*.
    Submit,
    /// *End Turn* (`[action_panel.end]`).
    End,
}

/// What a click on an icon or a tile does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Press {
    /// Nothing: none of its selections is open.
    Nothing,
    /// This gesture, made.
    Make(Gesture),
    /// The icon's choices, shown over the panel (or hidden again).
    Open(usize),
    /// The positions its selections start from, lit (or not).
    Aim(usize),
    /// The pieces that may do this of an icon's `stays` where they stand, lit (or not).
    Stay(usize, usize),
    /// What was chosen last, taken back (as Backspace does).
    Back,
    /// The server asked again what may be played, where it could not say.
    Again,
    /// The move, sent as it is, or ended by the one choice that ends it (*Play*).
    Submit,
    /// The seat's turn, ended (`play::end_turn`).
    End,
}

/// An icon or a tile, as the panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub key: Key,
    /// Its picture's file; a tile has none, and shows its label.
    pub picture: Option<String>,
    /// Whether its picture is the piece's own (a portrait), not an icon of the look's.
    pub portrait: bool,
    pub label: String,
    /// What it does, for the hover card.
    pub hint: String,
    pub press: Press,
    /// Chosen: its choices shown, its positions lit, or its choice made.
    pub on: bool,
    /// Where its selections go next on the board, lit while it is pointed at (or on).
    pub aims: Aims,
    /// The piece it stands for, if it stands for one (its picture's).
    pub piece: Option<String>,
    /// What its choice costs now, where the view says (`priced`): drawn on it.
    pub cost: Option<i64>,
    /// More for its card, under the hint: its cost, and what the view says of its piece.
    pub note: String,
    /// The paint of the color its choice names, a dot beside its words (`game_panel::offered`).
    pub paint: Option<Color>,
    /// How many of its piece the seat has out, lost and left (`stocked`), a pip for each on it.
    pub pips: Option<Pips>,
    /// The seats in the order its choice has them play (`ordered`), for its card.
    pub order: Vec<Emblem>,
}

/// A seat by its emblem: the picture's file, or, where the look has none, a dot of its paint.
#[derive(Debug, Clone, PartialEq)]
pub struct Emblem {
    pub picture: Option<String>,
    pub paint: Color,
}

impl Slot {
    /// The number drawn on it: what it costs, on one that stands for a piece whatever it is,
    /// and on any other only where it costs something.
    pub fn badge(&self) -> Option<i64> {
        self.cost.filter(|c| self.piece.is_some() || *c != 0)
    }
}

/// What the panel shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shown {
    pub slots: Vec<Slot>,
    /// The choices of the icon opened, in a row over the panel.
    pub row: Vec<Slot>,
}

/// What the panel shows of `turn` (none: nobody's turn here, and every icon is faint): `look`'s
/// icons, each for the next gestures its actions stand for, then a tile for each choice the
/// game's panel would have offered as a button that no icon stands for. `open` is the icon the
/// player opened, and `stay`, which of its `stays` they chose; `picture`, a piece's picture file; `words`, the view's words for a choice.
pub fn shown(
    look: &ActionPanelLook,
    info: &GameInfo,
    turn: Option<&Turn>,
    (open, stay): (Option<usize>, Option<usize>),
    picture: &dyn Fn(&str) -> Option<String>,
    words: &dyn Fn(&str) -> Option<String>,
) -> Shown {
    let next = turn.map(Turn::next_gestures).unwrap_or_default();
    let n = turn.map_or(0, |t| t.gestures.len());
    let started = n > 0;
    let last_action = turn.and_then(|t| t.gestures.iter().rev().find(|g| g.kind == "action"));
    // The selection made and shown, waiting for the player to play it: its icon stays chosen.
    let waiting = turn
        .filter(|t| t.stage == Stage::Ready)
        .and_then(|t| t.made.last());
    let mut claimed: Vec<Vec<(&LegalSelection, &Gesture)>> = vec![Vec::new(); look.icons.len()];
    let mut rest: Vec<(&LegalSelection, &Gesture)> = Vec::new();
    for (o, g) in &next {
        // The choice it is made by: this one, else the last made towards it, else its first.
        let choice = Some(*g)
            .into_iter()
            .chain(o.gestures.iter().take(n).rev())
            .chain(&o.gestures)
            .find(|g| g.kind == "action")
            .map(|g| g.value.as_str());
        let by_choice = |i: &ActionIcon| choice.is_some_and(|c| i.stands_for(c));
        let in_place = !started && o.stays();
        let by_stay = |i: &ActionIcon| in_place && i.stays.iter().any(|s| s.action == o.action);
        let place = |is: &dyn Fn(&ActionIcon) -> bool| look.icons.iter().position(is);
        match place(&by_stay)
            .or_else(|| place(&by_choice))
            .or_else(|| place(&|i| i.actions.contains(&o.action)))
        {
            Some(i) => claimed[i].push((o, g)),
            None => rest.push((o, g)),
        }
    }
    let mut out = Shown::default();
    for (i, icon) in look.icons.iter().enumerate() {
        let mine = &claimed[i];
        let choices = distinct(mine.iter().map(|(_, g)| *g).filter(|g| g.kind == "action"));
        // Every selection still open is one of its own, and a gesture towards them is made:
        // its choice was made here, or a click on the board began one of its selections.
        let made = started && !mine.is_empty() && mine.len() == next.len();
        let ready = waiting.filter(|w| {
            icon.actions.contains(&w.action)
                || w.gestures
                    .iter()
                    .any(|g| g.kind == "action" && icon.stands_for(&g.value))
                || w.stays() && icon.stays.iter().any(|s| s.action == w.action)
        });
        if icon.menu.is_some() && icon.stays.is_empty() && mine.is_empty() && ready.is_none() {
            continue;
        }
        let aims = aims(n, mine.iter().map(|(o, _)| *o));
        let member = |g: &Gesture, on: bool| {
            let piece = icon.pieces.get(&g.value).cloned().or_else(|| {
                // Its selections' piece: those it leads to, or, once it is made, those left.
                let pieces = distinct(
                    mine.iter()
                        .filter(|(_, h)| on || *h == g)
                        .filter_map(|(o, _)| o.piece.as_ref()),
                );
                (pieces.len() == 1).then(|| pieces[0].clone())
            });
            let (label, hint) = said(info, &g.value, || {
                words(&g.value).unwrap_or_else(|| choice_label(info, g))
            });
            let portrait = piece.as_deref().and_then(picture);
            // What a menu's selections call a piece may be no piece at all.
            let piece = piece.filter(|_| icon.menu.is_none() || icon.folds || portrait.is_some());
            Slot {
                key: Key::Choice(g.value.clone()),
                portrait: portrait.is_some(),
                picture: portrait.or_else(|| look.pictures.get(&g.value).cloned()),
                label,
                hint,
                press: if on {
                    Press::Nothing
                } else {
                    Press::Make(g.clone())
                },
                on,
                aims: self::aims(n, mine.iter().filter(|(_, h)| *h == g).map(|(o, _)| *o)),
                piece,
                cost: None,
                note: String::new(),
                paint: None,
                pips: None,
                order: Vec::new(),
            }
        };
        let folded = !icon.folds || choices.len() > 1 && several_pieces(icon, mine);
        let Some(file) = icon.picture.as_ref().filter(|_| folded) else {
            // Its choices themselves, side by side; the one made stays, chosen.
            for g in &choices {
                out.slots.push(member(g, false));
            }
            if made
                && choices.is_empty()
                && let Some(g) = last_action
            {
                let mut slot = member(g, true);
                slot.aims = aims.clone();
                out.slots.push(slot);
            }
            if let Some(w) = ready
                && let Some(g) = w.gestures.iter().find(|g| g.kind == "action")
            {
                let mut slot = member(g, true);
                if !slot.portrait {
                    if let Some(own) = w.piece.as_deref().and_then(picture) {
                        slot.picture = Some(own);
                        slot.portrait = true;
                    }
                    slot.piece = slot.piece.take().or_else(|| w.piece.clone());
                }
                out.slots.push(slot);
            }
            continue;
        };
        let clicks = mine.iter().any(|(_, g)| g.is_pos());
        let press = if made || mine.is_empty() {
            Press::Nothing
        } else if choices.len() == 1 && !clicks && icon.menu.is_none() {
            Press::Make(choices[0].clone())
        } else if !choices.is_empty() || !icon.stays.is_empty() {
            Press::Open(i)
        } else if clicks {
            Press::Aim(i)
        } else {
            Press::Nothing
        };
        let opened = open == Some(i) && matches!(press, Press::Open(_) | Press::Aim(_));
        if opened && matches!(press, Press::Open(_)) {
            out.row = choices.iter().map(|g| member(g, false)).collect();
            if !icon.stays.is_empty() {
                out.row.extend(closed(look, info, icon, &choices));
            }
            for (k, s) in icon.stays.iter().enumerate() {
                let its = |o: &LegalSelection| o.stays() && o.action == s.action;
                let its = mine.iter().map(|(o, _)| *o).filter(|o| its(o));
                let aims = self::aims(n, its);
                out.row.push(Slot {
                    key: Key::Stay(i, k),
                    picture: s.picture.clone(),
                    portrait: false,
                    label: s.label.clone(),
                    hint: s.hint.clone(),
                    press: if aims.is_empty() {
                        Press::Nothing
                    } else {
                        Press::Stay(i, k)
                    },
                    on: stay == Some(k) && !aims.is_empty(),
                    aims,
                    piece: None,
                    cost: None,
                    note: String::new(),
                    paint: None,
                    pips: None,
                    order: Vec::new(),
                });
            }
        }
        let first = icon.actions.first().map_or("", String::as_str);
        let (label, hint) = match &icon.menu {
            Some(menu) => (menu.label.clone(), menu.hint.clone()),
            None => said(info, first, || capital(first)),
        };
        out.slots.push(Slot {
            key: Key::Icon(i),
            picture: Some(file.clone()),
            portrait: false,
            label,
            hint,
            press,
            on: made || opened || ready.is_some(),
            aims,
            piece: None,
            cost: None,
            note: String::new(),
            paint: None,
            pips: None,
            order: Vec::new(),
        });
    }
    // Every action open that no icon stands for, even where a click on the board would make it
    // (an ability whose places are all its own): what may be done is on the panel. Not the one
    // *Submit* makes.
    let ending = turn.and_then(Turn::ending_choice);
    let tiles = distinct(
        rest.iter()
            .map(|(_, g)| *g)
            .filter(|g| g.kind == "action" && Some(*g) != ending.as_ref()),
    );
    for g in tiles {
        let (label, hint) = said(info, &g.value, || {
            words(&g.value).unwrap_or_else(|| choice_label(info, g))
        });
        out.slots.push(Slot {
            key: Key::Choice(g.value.clone()),
            picture: look.pictures.get(&g.value).cloned(),
            portrait: false,
            label,
            hint,
            press: Press::Make(g.clone()),
            on: false,
            aims: aims(n, rest.iter().filter(|(_, h)| *h == g).map(|(o, _)| *o)),
            piece: None,
            cost: None,
            note: String::new(),
            paint: None,
            pips: None,
            order: Vec::new(),
        });
    }
    let sealed = |key: Key, press: Press, (label, hint): (String, String)| Slot {
        key,
        picture: None,
        portrait: false,
        label,
        hint,
        press,
        on: false,
        aims: Aims::new(),
        piece: None,
        cost: None,
        note: String::new(),
        paint: None,
        pips: None,
        order: Vec::new(),
    };
    if let Some(turn) = turn.filter(|t| t.may_submit()) {
        // What the choice that ends the move does, where there is one (Done): in the game's
        // words, and called by them where no other tile ends the turn.
        let choice = turn
            .ending_choice()
            .filter(|g| !turn.can_send() && turn.submit.contains(&g.value))
            .map(|g| said(info, &g.value, || capital(&g.value)));
        let words = match (choice, &look.end) {
            (None, None) => (SUBMIT.into(), SUBMIT_HINT.into()),
            (Some(words), None) => words,
            (None, Some(_)) => (SUBMIT.into(), SEND_HINT.into()),
            (Some((_, hint)), Some(_)) => (SUBMIT.into(), hint),
        };
        out.slots.push(sealed(Key::Submit, Press::Submit, words));
    }
    if let Some(end) = &look.end
        && turn.is_some_and(Turn::may_end_turn)
    {
        let words = (end.label.clone(), end.hint.clone());
        out.slots.push(sealed(Key::End, Press::End, words));
    }
    out
}

/// Whether the choices `mine` of an icon are of more than one piece: the one a choice's selections
/// name, else the one the look says it stands for; a choice of neither is one by itself.
fn several_pieces(icon: &ActionIcon, mine: &[(&LegalSelection, &Gesture)]) -> bool {
    let choices = mine.iter().filter(|(_, g)| g.kind == "action");
    let pieces = choices.map(|(o, g)| {
        let piece = o.piece.as_ref().or_else(|| icon.pieces.get(&g.value));
        piece.unwrap_or(&g.value)
    });
    distinct(pieces).len() > 1
}

/// The actions of a menu that shows all it has, of which none is among the `open` choices: each
/// faint, named as the game names it.
fn closed(
    look: &ActionPanelLook,
    info: &GameInfo,
    icon: &ActionIcon,
    open: &[&Gesture],
) -> Vec<Slot> {
    let shut = |a: &&String| !open.iter().any(|g| g.value == **a);
    let slot = |action: &String| {
        let (label, hint) = said(info, action, || capital(action));
        Slot {
            key: Key::Choice(action.clone()),
            picture: look.pictures.get(action).cloned(),
            portrait: false,
            label,
            hint,
            press: Press::Nothing,
            on: false,
            aims: Aims::new(),
            piece: None,
            cost: None,
            note: String::new(),
            paint: None,
            pips: None,
            order: Vec::new(),
        }
    };
    icon.actions.iter().filter(shut).map(slot).collect()
}

/// A choice the game's panel would have offered as a button (`game_panel::offered`): what it
/// says, its piece's picture where the look has one, and the paint of the color it names.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    pub choice: Gesture,
    pub label: String,
    pub picture: Option<String>,
    pub paint: Option<Color>,
}

/// What the panel shows besides where the game's panel stands aside, before *Submit*: a tile
/// for each choice of `offered` that no slot shows yet (where it leads lit on the board as the
/// pointer is over it), *Try again* where the server could not say what may be played, and
/// *Back* (with `back`, the look's picture for it), which takes back what was chosen last and
/// may not be chosen while nothing was (or while another seat plays: `turn` none).
pub fn with_the_rest(
    shown: &mut Shown,
    turn: Option<&Turn>,
    offered: Vec<Offered>,
    back: Option<&str>,
) {
    let next = turn.map(Turn::next_gestures).unwrap_or_default();
    let n = turn.map_or(0, |t| t.gestures.len());
    let mut rest: Vec<Slot> = Vec::new();
    for o in offered {
        let key = Key::Choice(o.choice.value.clone());
        if shown.slots.iter().chain(&rest).any(|s| s.key == key) {
            continue;
        }
        let leads = next
            .iter()
            .filter(|(_, g)| **g == o.choice)
            .map(|(s, _)| *s);
        let aims = aims(n, leads);
        rest.push(Slot {
            key,
            portrait: o.picture.is_some(),
            picture: o.picture,
            label: o.label,
            hint: String::new(),
            press: Press::Make(o.choice),
            on: false,
            aims,
            piece: None,
            cost: None,
            note: String::new(),
            paint: o.paint,
            pips: None,
            order: Vec::new(),
        });
    }
    let plain = |key: Key, label: &str, hint: &str, press: Press| Slot {
        key,
        picture: None,
        portrait: false,
        label: label.into(),
        hint: hint.into(),
        press,
        on: false,
        aims: Aims::new(),
        piece: None,
        cost: None,
        note: String::new(),
        paint: None,
        pips: None,
        order: Vec::new(),
    };
    if turn.is_some_and(|t| t.stage == Stage::Failed) {
        rest.push(plain(Key::Again, AGAIN, AGAIN_HINT, Press::Again));
    }
    let may_go_back = turn.is_some_and(Turn::can_go_back);
    let press = if may_go_back {
        Press::Back
    } else {
        Press::Nothing
    };
    rest.push(Slot {
        picture: back.map(String::from),
        ..plain(Key::Back, BACK, BACK_HINT, press)
    });
    let at = shown
        .slots
        .iter()
        .position(|s| matches!(s.key, Key::Submit | Key::End))
        .unwrap_or(shown.slots.len());
    shown.slots.splice(at..at, rest);
}

/// *Back* and *Try again*, and what their cards say.
pub const BACK: &str = "Back";
const BACK_HINT: &str = "Takes back what you chose last (Backspace, or a right-click).";
pub const AGAIN: &str = "Try again";
const AGAIN_HINT: &str = "Asks the server again what you may play.";

/// The tile that sends the move, and what its card says.
pub const SUBMIT: &str = "Submit";
const SUBMIT_HINT: &str = "Ends your turn and sends your move (Enter).";
/// The same, where another tile ends the turn (`[action_panel.end]`).
const SEND_HINT: &str = "Sends your move (Enter).";

/// The position the panel reads its choices' words and costs from: the server's preview of the
/// move being built once something is chosen (a cost paid, a phase begun), else the game's.
fn read_from<'a>(game: &'a Position, turn: Option<&'a Turn>) -> &'a Position {
    turn.and_then(Turn::preview).unwrap_or(game)
}

/// Gives each slot shown what its choice costs now (`cost`, by the choice's value: a choice's
/// own, or the one an icon makes by itself) and its card's note: the cost in `cost_words`
/// (`{}` the number), then what the view says of the piece it stands for (`facts`), each a
/// line.
pub fn priced(
    shown: &mut Shown,
    cost: &dyn Fn(&str) -> Option<i64>,
    cost_words: Option<&str>,
    facts: &dyn Fn(&str) -> Vec<String>,
) {
    for slot in shown.slots.iter_mut().chain(shown.row.iter_mut()) {
        let value = match (&slot.key, &slot.press) {
            (Key::Choice(value), _) => Some(value.as_str()),
            (Key::Icon(_), Press::Make(g)) => Some(g.value.as_str()),
            _ => None,
        };
        slot.cost = value.and_then(cost);
        let mut lines: Vec<String> = Vec::new();
        if let (Some(c), Some(words)) = (slot.cost, cost_words) {
            lines.push(words.replace("{}", &c.to_string()));
        }
        if let Some(piece) = &slot.piece {
            lines.extend(facts(piece));
        }
        slot.note = lines.join("\n");
    }
}

/// Gives each piece in the row of an icon's choices how many of it the seat has out, lost and
/// left, by its id.
pub fn stocked(shown: &mut Shown, pips: &dyn Fn(&str) -> Option<Pips>) {
    for slot in &mut shown.row {
        slot.pips = slot.piece.as_deref().and_then(pips);
    }
}

/// Gives each choice of an order of play that order, by its value: the seats, first to last.
pub fn ordered(shown: &mut Shown, order: &dyn Fn(&str) -> Vec<Emblem>) {
    for slot in shown.slots.iter_mut().chain(shown.row.iter_mut()) {
        if let Key::Choice(value) = &slot.key {
            slot.order = order(value);
        }
    }
}

/// Each one once, in the order first met.
fn distinct<'a, T: PartialEq + 'a>(all: impl Iterator<Item = &'a T>) -> Vec<&'a T> {
    let mut out: Vec<&T> = Vec::new();
    for t in all {
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// Where these selections go next on the board, after the `n` gestures made: the first click
/// on a position each still wants.
fn aims<'a>(n: usize, of: impl Iterator<Item = &'a LegalSelection>) -> Aims {
    let mut out = Aims::new();
    for o in of {
        let Some(at) = (n..o.gestures.len()).find(|i| o.gestures[*i].is_pos()) else {
            continue;
        };
        let choices = out.entry(o.gestures[at].value.clone()).or_default();
        let before = at.checked_sub(1).map(|i| &o.gestures[i]);
        choices.extend(before.filter(|g| !g.is_pos()).map(|g| g.value.clone()));
    }
    out
}

/// An action's label and what it does, as the game says (by its id), or `otherwise` and
/// nothing.
fn said(info: &GameInfo, id: &str, otherwise: impl FnOnce() -> String) -> (String, String) {
    match info.actions.iter().find(|a: &&ActionDef| a.id == id) {
        Some(a) => (a.label.clone(), a.hint.clone()),
        None => (otherwise(), String::new()),
    }
}

/// A word with its first letter a capital.
fn capital(word: &str) -> String {
    let mut c = word.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// How large an icon is, how far apart, and the room round them, in logical pixels.
const ICON: f32 = 64.0;
/// How wide the disc its cost is drawn on is.
const BADGE: f32 = 22.0;
const GAP: f32 = 8.0;
const PAD: f32 = 8.0;
/// How far over the window's bottom the panel stands.
const BOTTOM: f32 = game_panel::MARGIN;

/// The panel: a strip across the window, holding the row of an icon's choices and the card of
/// icons, centred in the room the game's panel leaves.
#[derive(Component)]
struct ActionBar;

/// An icon or a tile on the panel, and how it is drawn: on the plain card or the bar.
#[derive(Component, Debug, Clone, PartialEq)]
struct SlotOf {
    label: String,
    hint: String,
    note: String,
    press: Press,
    on: bool,
    aims: Aims,
    order: Vec<Emblem>,
    /// The paint of the seat being played, in which it is rimmed.
    paint: Color,
}

impl SlotOf {
    fn of(slot: &Slot, paint: Color) -> Self {
        SlotOf {
            label: slot.label.clone(),
            hint: slot.hint.clone(),
            note: slot.note.clone(),
            press: slot.press.clone(),
            on: slot.on,
            aims: slot.aims.clone(),
            order: slot.order.clone(),
            paint,
        }
    }

    fn live(&self) -> bool {
        self.press != Press::Nothing
    }
}

/// An icon or a tile of the plain card.
#[derive(Component)]
struct Plain;

/// The icons' pictures, by file, each loaded once.
#[derive(Resource, Default)]
pub(crate) struct Pictures(HashMap<String, Handle<Image>>);

impl Pictures {
    /// The picture of file `file`; none to draw where nothing loads pictures (a test).
    pub(crate) fn get(&mut self, server: Option<&AssetServer>, file: &str) -> Handle<Image> {
        let Some(server) = server else {
            return Handle::default();
        };
        self.0
            .entry(file.to_string())
            .or_insert_with(|| server.load(crate::assets::path(file)))
            .clone()
    }
}

fn spawn_bar(mut commands: Commands) {
    commands.spawn((
        Name::new("Action panel"),
        ActionBar,
        crate::login::MainOnly,
        // The strip itself is no target: the table is clicked through it beside the cards.
        Pickable::IGNORE,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(LEFT),
            right: px(game_panel::MARGIN),
            bottom: px(BOTTOM),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(GAP),
            ..default()
        },
    ));
}

/// Forgets the icon opened once a gesture is made or the turn moves on.
fn forget(watching: Res<WatchStatus>, mut opened: ResMut<Opened>) {
    let at = watching
        .table
        .as_ref()
        .zip(watching.turn.as_ref())
        .map(|(t, turn)| {
            (
                t.room_code.clone(),
                turn.asked_at,
                turn.made.len(),
                turn.gestures.len(),
            )
        });
    if opened.at != at {
        opened.at = at;
        opened.icon = None;
        opened.stay = None;
    }
}

/// Tells the turn which actions the icon opened stands for, so that a click on the board that
/// could begin several selections begins one of theirs (move chosen, a click on an area where a
/// tower could also be built moves from it). The board lights again by it (`PanelAim`): with
/// moves chosen, the pieces they move glow in place of where they stand (`picks.rs`).
fn prefer(
    mut watching: ResMut<WatchStatus>,
    opened: Res<Opened>,
    appearances: Res<Appearances>,
    mut lit: ResMut<PanelAim>,
) {
    let (wanted, in_place) = (|| {
        let table = watching.table.as_ref()?;
        let look = panel_of(&appearances, &table.info.id)?;
        let icon = look.icons.get(opened.icon?)?;
        if let Some(stay) = opened.stay {
            return Some((vec![icon.stays.get(stay)?.action.clone()], true));
        }
        // A menu of several things to do is no choice of one yet.
        let actions = if icon.stays.is_empty() {
            icon.actions.clone()
        } else {
            Vec::new()
        };
        Some((actions, false))
    })()
    .unwrap_or_default();
    // The turn reads it on the next click; the board, by what it lights.
    if let Some(turn) = watching.bypass_change_detection().turn.as_mut()
        && (turn.prefer != wanted || turn.in_place != in_place)
    {
        turn.prefer = wanted;
        turn.in_place = in_place;
        lit.set_changed();
    }
}

/// What the panel shows now: nothing while this client plays no seat of a game not yet over
/// whose look has a panel, or while a choice is spread over the window.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Now(pub Option<Showing>);

/// What the panel shows, and how.
#[derive(Debug, Clone, PartialEq)]
pub struct Showing {
    pub shown: Shown,
    /// The paint of the seat being played.
    pub paint: Color,
    /// The look's bar, where it has one: the panel is drawn as it (`bar.rs`).
    pub bar: Option<BarLook>,
    /// The look's marks beside a tile's words, by the choice's value.
    pub marks: BTreeMap<String, String>,
    /// Whether the game waits for this seat now: its turn.
    pub playing: bool,
    /// The word on the seal that sends the move, in every state, and its card while nothing may
    /// be sent yet.
    pub seal: (String, String),
    /// The same of the seal that ends the turn, where the look has one.
    pub end: Option<(String, String)>,
}

/// The one word on the bar's seal, whether the move may be sent or not, and its card: the
/// first of the look's choices that end a turn which the game names, in the game's words (Done),
/// else the look's first; *Submit* only for a look that names none, or that has another tile
/// to end the turn by.
pub fn seal_words(look: &ActionPanelLook, info: &GameInfo) -> (String, String) {
    if look.end.is_some() {
        return (SUBMIT.into(), SEND_HINT.into());
    }
    let named = look
        .submit
        .iter()
        .find(|id| info.actions.iter().any(|a| a.id == **id));
    let Some(id) = named.or(look.submit.first()) else {
        return (SUBMIT.into(), SUBMIT_HINT.into());
    };
    let (label, hint) = said(info, id, || capital(id));
    let hint = if hint.is_empty() {
        SUBMIT_HINT.into()
    } else {
        hint
    };
    (label, hint)
}

/// Reads what the panel shows from the table and the turn being played.
fn read(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    opened: Res<Opened>,
    (spread, wheels): (Res<spread::Open>, crate::wheels::Choosing),
    library: Option<Res<crate::codex::Library>>,
    waits: Waits,
    mut now: ResMut<Now>,
) {
    // The turn is the player's once the move shown last has been seen: the bar rests till then.
    let waits = waits.now().panel_waits();
    let next = (|| {
        // What is spread over the darkened window (the wheels of a choice) is the choice:
        // the same again here, behind it or before it comes, would only be in its way.
        let spread = spread.darkens() || wheels.coming();
        if !watching.is_watching() || spread {
            return None;
        }
        let appearances = appearances.as_deref()?;
        let table = watching.table.as_ref()?;
        // Where the game's panel stands aside, this offers what it would have, with or without
        // icons of the look's.
        let aside = game_panel::stands_aside(&watching, appearances);
        let plain = ActionPanelLook::default();
        let look = match panel_of(appearances, &table.info.id) {
            Some(look) => look,
            None if aside => appearances
                .for_game(&table.info.id)
                .and_then(|l| l.action_panel.as_ref())
                .unwrap_or(&plain),
            None => return None,
        };
        let seat = table.yours().filter(|_| !table.finished())?;
        let game = &table.info.id;
        let color = seat.color.clone();
        let paint = appearances.seat_paint(game, &color, seat.seat);
        let turn = watching.turn.as_ref().filter(|_| !waits);
        let picture = |piece: &str| {
            appearances
                .piece_picture(game, piece, &color)
                .map(str::to_string)
        };
        let position = read_from(&table.state.state, turn);
        let words = |value: &str| position.choice_words(value).map(str::to_string);
        let mut shown = shown(
            look,
            &table.info,
            turn,
            (opened.icon, opened.stay),
            &picture,
            &words,
        );
        let cost = |value: &str| {
            let map = &look.costs.as_ref()?.view;
            position.view_number(map, value)
        };
        let facts = |piece: &str| -> Vec<String> {
            let Some(facts) = &look.facts else {
                return Vec::new();
            };
            facts
                .words
                .iter()
                .filter_map(|(field, words)| {
                    let value = position.view_piece_fact(seat.seat, &facts.view, piece, field)?;
                    Some(words.replace("{}", &value))
                })
                .collect()
        };
        let cost_words = look.costs.as_ref().map(|c| c.words.as_str());
        priced(&mut shown, &cost, cost_words, &facts);
        let whole = appearances.for_game(game);
        let status = whole.and_then(|l| l.status.as_ref());
        // As the seat's card counts them, which its book says how to.
        let book = status
            .and_then(|s| s.card.codex.as_ref())
            .and_then(|file| library.as_ref()?.of(game, file));
        stocked(&mut shown, &|piece| {
            let live = position.view_piece(seat.seat, &look.facts.as_ref()?.view, piece)?;
            Pips::of(book?, live)
        });
        ordered(&mut shown, &|value| {
            let Some(wheels) = whole
                .and_then(|l| l.wheels.as_ref())
                .filter(|w| w.choices.contains_key(value))
            else {
                return Vec::new();
            };
            let seats = position.view_seats(&wheels.order, value);
            let seats = seats
                .iter()
                .filter_map(|n| table.info.seats.iter().find(|s| s.seat == *n));
            seats
                .map(|s| Emblem {
                    picture: status.and_then(|l| l.emblems.get(&s.color)).cloned(),
                    paint: appearances.seat_paint(game, &s.color, s.seat),
                })
                .collect()
        });
        // A piece given up is chosen by a click on it, not on the panel, and so is one the look
        // says is.
        let on_board: Vec<Gesture> = turn
            .into_iter()
            .flat_map(|t| {
                let mut on = picks::given_on_board(t, look, &color, &table.state.state);
                on.extend(picks::named_on_board(t, look, &color, position));
                on
            })
            .collect();
        // And what is chosen on the wheels' slate in the air (`wheel_slate.rs`) is chosen there alone.
        let on_slate = wheels.on_slate();
        let on_panel =
            |g: &Gesture| !on_board.contains(g) && !on_slate.iter().any(|w| w.choice == *g);
        shown
            .slots
            .retain(|s| !matches!(&s.press, Press::Make(g) if !on_panel(g)));
        if aside {
            let offered = turn
                .map(|t| game_panel::offered(table, t, appearances))
                .unwrap_or_default()
                .into_iter()
                .filter(on_panel)
                .map(|choice| Offered {
                    label: game_panel::offered_label(table, &choice),
                    // A piece's own picture: the one it names, or the one the selections it
                    // leads to all name.
                    picture: (choice.kind == "piece")
                        .then(|| {
                            picture(&choice.value).or_else(|| {
                                let next = turn.map(Turn::next_gestures).unwrap_or_default();
                                let pieces = distinct(
                                    next.iter()
                                        .filter(|(_, g)| **g == choice)
                                        .filter_map(|(o, _)| o.piece.as_ref()),
                                );
                                (pieces.len() == 1).then(|| picture(pieces[0])).flatten()
                            })
                        })
                        .flatten(),
                    paint: game_panel::choice_paint(table, appearances, &choice),
                    choice,
                })
                .collect();
            let back = look.bar.as_ref().and_then(|b| b.back.as_deref());
            with_the_rest(&mut shown, turn, offered, back);
        }
        Some(Showing {
            shown,
            paint,
            bar: look.bar.clone(),
            marks: look.marks.clone(),
            playing: turn.is_some(),
            seal: seal_words(look, &table.info),
            end: (look.end.as_ref()).map(|e| (e.label.clone(), e.hint.clone())),
        })
    })();
    if now.0 != next {
        now.0 = next;
    }
}

/// Draws the plain card again when what it shows changed; hides it while the bar of a look's
/// own is drawn instead, or nothing is shown.
fn rebuild(
    mut commands: Commands,
    now: Res<Now>,
    fonts: Option<Res<UiFonts>>,
    server: Option<Res<AssetServer>>,
    mut pictures: ResMut<Pictures>,
    bar: Single<(Entity, &mut Node), With<ActionBar>>,
) {
    if !now.is_changed() {
        return;
    }
    let (bar, mut node) = bar.into_inner();
    let plain = now.0.as_ref().filter(|s| s.bar.is_none());
    let display = if plain.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    let Some(f) = fonts.as_deref() else {
        return;
    };
    let server = server.as_deref();
    let mut picture = |file: &str| pictures.get(server, file);
    commands
        .entity(bar)
        .despawn_related::<Children>()
        .with_children(|p| {
            let Some(Showing { shown, paint, .. }) = plain else {
                return;
            };
            for row in [&shown.row, &shown.slots] {
                if row.is_empty() {
                    continue;
                }
                p.spawn((
                    Node {
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        column_gap: px(GAP),
                        row_gap: px(GAP),
                        padding: UiRect::all(px(PAD)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                    BackgroundColor(colors::PANEL),
                ))
                .with_children(|card| {
                    for slot in row {
                        spawn_slot(card, f, slot, *paint, &mut picture);
                    }
                });
            }
        });
}

/// An icon (its picture) or a tile (its label in a box as tall as an icon).
fn spawn_slot(
    card: &mut ChildSpawnerCommands,
    f: &UiFonts,
    slot: &Slot,
    paint: Color,
    picture: &mut dyn FnMut(&str) -> Handle<Image>,
) {
    let of = SlotOf::of(slot, paint);
    let live = of.live();
    let (border, background, shadow) = looks(&of, false);
    let mut node = Node {
        height: px(ICON),
        min_width: px(ICON),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::all(px(10)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    if slot.picture.is_some() {
        node.width = px(ICON);
    } else {
        node.max_width = px(ICON * 2.5);
        node.padding = UiRect::axes(px(10), px(4));
    }
    let mut e = card.spawn((
        Name::new(format!("Action: {}", slot.label)),
        of,
        Plain,
        Hovered::default(),
        node,
        BorderColor::all(border),
        BackgroundColor(background),
        shadow,
    ));
    if live {
        e.insert((Button, observe(on_press)));
    }
    e.with_children(|s| match &slot.picture {
        Some(file) => {
            s.spawn((
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ImageNode::new(picture(file))
                    .with_color(Color::WHITE.with_alpha(if live || slot.on { 1.0 } else { 0.3 })),
                Pickable::IGNORE,
            ));
        }
        None => {
            if let Some(paint) = slot.paint {
                s.spawn((
                    Node {
                        width: px(10),
                        height: px(10),
                        margin: UiRect::right(px(6)),
                        flex_shrink: 0.0,
                        border_radius: BorderRadius::all(px(5)),
                        ..default()
                    },
                    BackgroundColor(paint),
                    Pickable::IGNORE,
                ));
            }
            s.spawn((
                Text::new(slot.label.clone()),
                f.semibold(13.0),
                TextColor(if live { colors::TEXT } else { colors::MUTED }),
                TextLayout::justify(Justify::Center),
                Pickable::IGNORE,
            ));
        }
    });
    // What it costs, on a disc over its top right corner, rimmed in the seat's paint.
    if let Some(cost) = slot.badge() {
        e.with_children(|s| {
            s.spawn((
                Name::new("Cost"),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-BADGE / 3.0),
                    right: px(-BADGE / 3.0),
                    width: px(BADGE),
                    height: px(BADGE),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(BADGE / 2.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(if live || slot.on {
                    paint
                } else {
                    colors::BORDER
                }),
                BackgroundColor(colors::PANEL),
                Pickable::IGNORE,
                children![(
                    Text::new(cost.to_string()),
                    f.semibold(12.0),
                    TextColor(if live || slot.on {
                        colors::TEXT
                    } else {
                        colors::MUTED
                    }),
                    Pickable::IGNORE,
                )],
            ));
        });
    }
}

/// How an icon is drawn: its rim, its ground and its glow. In the seat's paint when it is
/// pointed at and may be chosen, or chosen.
fn looks(of: &SlotOf, hovered: bool) -> (Color, Color, BoxShadow) {
    let lit = of.on || (hovered && of.live());
    let glow = if lit {
        of.paint.with_alpha(if of.on { 0.9 } else { 0.7 })
    } else {
        Color::NONE
    };
    let shadow = BoxShadow::new(glow, px(0), px(0), px(2), px(14));
    match (lit, of.live()) {
        (true, _) => (
            of.paint,
            of.paint.with_alpha(if of.on { 0.40 } else { 0.25 }),
            shadow,
        ),
        (false, true) => (colors::BORDER_HOVER, colors::CARD, shadow),
        (false, false) => (colors::BORDER, Color::NONE, shadow),
    }
}

type HoverChanged = (Or<(Changed<Hovered>, Added<SlotOf>)>, With<Plain>);
type Styled<'w> = (
    &'w SlotOf,
    &'w Hovered,
    &'w mut BorderColor,
    &'w mut BackgroundColor,
    &'w mut BoxShadow,
);

/// Draws an icon of the plain card pointed at.
fn style(mut slots: Query<Styled, HoverChanged>) {
    for (of, hovered, mut border, mut background, mut shadow) in &mut slots {
        let (b, g, s) = looks(of, hovered.get());
        *border = BorderColor::all(b);
        background.0 = g;
        *shadow = s;
    }
}

/// A soft tick as the pointer comes onto an icon or a tile that may be chosen.
fn tick(slots: Query<(&SlotOf, &Hovered), Changed<Hovered>>, mut cues: MessageWriter<Cue>) {
    for (of, hovered) in &slots {
        if hovered.get() && of.live() {
            cues.write(Cue::Point);
        }
    }
}

/// What the panel points at on the board: what the icon under the pointer would choose, else
/// what the icons chosen did.
fn aim(
    slots: Query<(&SlotOf, &Hovered)>,
    elsewhere: Res<PointedElsewhere>,
    mut lit: ResMut<PanelAim>,
) {
    let pointed = slots
        .iter()
        .find(|(of, hovered)| hovered.get() && of.live())
        .map(|(of, _)| of.aims.clone())
        .or_else(|| elsewhere.0.clone());
    let wanted = pointed.unwrap_or_else(|| {
        let mut all = Aims::new();
        for (of, _) in slots.iter().filter(|(of, _)| of.on) {
            for (at, choices) in &of.aims {
                all.entry(at.clone()).or_default().extend(choices.clone());
            }
        }
        all
    });
    lit.set_if_neq(PanelAim(wanted));
}

/// What the panel is made of, up to its top: the plain cards, or the bar's frame, its crest and
/// the ledge of a row open; and the plaque over them.
type PanelPart = Or<(
    With<ActionBar>,
    With<bar::Frame>,
    With<bar::Crest>,
    With<bar::Ledge>,
    With<plaque::Plaque>,
)>;

/// The card of words for the icon under the pointer: the action's label and what it does. It
/// stands over the whole panel, over the middle of the icon, so it covers none of the choices.
/// None for one that is chosen and has only its label to say: the plaque asks for what is next.
fn explain(
    slots: Query<(&SlotOf, &Hovered, &ComputedNode, &UiGlobalTransform)>,
    parts: Query<(&ComputedNode, &UiGlobalTransform), PanelPart>,
    (server, mut pictures): (Option<Res<AssetServer>>, ResMut<Pictures>),
    mut saying: ResMut<Saying>,
) {
    let Some((of, _, node, at)) = slots.iter().find(|(_, h, ..)| h.get()) else {
        return;
    };
    if of.on && of.hint.is_empty() && of.note.is_empty() && of.order.is_empty() {
        return;
    }
    let scale = node.inverse_scale_factor();
    // What is not shown has no size.
    let top = parts
        .iter()
        .filter(|(part, _)| part.size().y > 0.0)
        .map(|(part, at)| at.translation.y - part.size().y / 2.0)
        .min_by(f32::total_cmp);
    saying.0 = Some(Words {
        note: of.note.clone(),
        over: top.map(|top| Vec2::new(at.translation.x, top) * scale),
        order: of
            .order
            .iter()
            .map(|e| match &e.picture {
                Some(file) => Mark::Picture(pictures.get(server.as_deref(), file)),
                None => Mark::Dot(e.paint),
            })
            .collect(),
        ..Words::plain(of.label.clone(), of.hint.clone())
    });
}

/// The room the panel is centred in: right of the game's panel.
const LEFT: f32 = game_panel::WIDTH + 2.0 * game_panel::MARGIN;

type Roots = Or<(With<ActionBar>, With<bar::BarRoot>)>;

/// Where the panel's strip runs across the window, from its left edge and from its right: right
/// of the game's panel, and as far from the right edge as `right` says (`side::clear_of`: clear
/// of the column there, however wide a status board makes it); where the game's panel stands
/// aside, in the room it leaves (`camera::Room`: left of a status board), so the panel is
/// centred under the board.
pub fn strip(aside: bool, right: f32, room: camera::Room) -> (f32, f32) {
    if aside {
        (
            room.left + game_panel::MARGIN,
            right.max(room.right + game_panel::MARGIN),
        )
    } else {
        (LEFT, right)
    }
}

/// What the panel and its plaque cover along the window's bottom while the game's panel stands
/// aside, in logical pixels: the panel's margin, the bar's frame (at the window's scale, the
/// most it is drawn at) and what stands over it (its crest), or the plain card, for a seat this
/// client plays (`seated`); and a plaque of one line. The board is framed above it
/// (`camera::Floor`). It follows the window alone, not the turn's words nor a row of choices
/// opening, so the camera does not move with them.
pub fn floor(height: f32, look: Option<&BarLook>, seated: bool) -> f32 {
    let s = bar::fit(height, 0.0, &[]);
    let panel = match (seated, look) {
        (false, _) => 0.0,
        (true, Some(look)) => {
            let crest = if look.crest.is_some() {
                bar::CREST / 2.0 + look.crest_rise
            } else {
                0.0
            };
            (bar::tile_height(look.labels) + 2.0 * bar::PAD_Y + crest) * s
        }
        (true, None) => ICON + 2.0 * PAD,
    };
    BOTTOM + panel + (plaque::OVER + plaque::one_line(look)) * s
}

/// Keeps the panel between the game's panel and the column on the right (`side::clear_of`),
/// however wide a status board makes that, or in the room the game's panel leaves standing aside
/// ([`strip`]); tells the bar the room it has across there and the window's height, and says
/// what the panel covers while the game's panel stands aside ([`floor`]).
fn place(
    (column, collapsed): (
        Query<&ComputedNode, With<crate::side::SideColumn>>,
        Option<Res<crate::status_board::Collapsed>>,
    ),
    mut roots: Query<&mut Node, Roots>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    (aside, camera_room): (Option<Res<game_panel::Aside>>, Option<Res<camera::Room>>),
    (watching, appearances): (Res<WatchStatus>, Option<Res<Appearances>>),
    mut covered: Option<ResMut<camera::Floor>>,
    mut room: ResMut<bar::Room>,
) {
    let aside = aside.is_some_and(|a| a.0);
    let collapsed = collapsed.as_deref().copied().unwrap_or_default();
    let (left, right) = strip(
        aside,
        crate::side::clear_of(column.single().ok(), collapsed.slid()),
        camera_room.as_deref().copied().unwrap_or_default(),
    );
    for mut node in &mut roots {
        let (left, right) = (px(left), px(right));
        if node.left != left {
            node.left = left;
        }
        if node.right != right {
            node.right = right;
        }
    }
    let Ok(window) = windows.single() else {
        return;
    };
    // The strip goes along with a column on its way to the edge or back; the bar is made again for
    // its room only once that is there.
    if !collapsed.slides() {
        room.set_if_neq(bar::Room {
            width: (window.width() - left - right).max(0.0),
            height: window.height(),
        });
    }
    let below = match (&watching.table, appearances.as_deref()) {
        (Some(table), Some(appearances)) if aside => {
            let look = appearances
                .for_game(&table.info.id)
                .and_then(|l| l.action_panel.as_ref())
                .and_then(|p| p.bar.as_ref());
            let seated = table.yours().is_some();
            floor(window.height(), look, seated)
        }
        _ => 0.0,
    };
    if let Some(covered) = covered.as_mut() {
        covered.set_if_neq(camera::Floor(below));
    }
}

/// Does what a slot stands for, whoever shows it: the panel's icons and tiles, and the buttons
/// that lie on the board in a headset (`slab_buttons.rs`).
pub(crate) fn press(
    what: &Press,
    net: &Net,
    watching: &mut ResMut<WatchStatus>,
    opened: &mut Opened,
    cues: &mut MessageWriter<Cue>,
) {
    match what {
        Press::Make(g) => {
            if play::gesture(net, watching, g) == Outcome::Ignored {
                return;
            }
        }
        Press::Open(i) | Press::Aim(i) => {
            opened.icon = if opened.icon == Some(*i) {
                None
            } else {
                Some(*i)
            };
            opened.stay = None;
        }
        Press::Stay(i, k) => {
            opened.icon = Some(*i);
            opened.stay = (opened.stay != Some(*k)).then_some(*k);
        }
        Press::Submit => play::submit(net, watching),
        Press::End => play::end_turn(net, watching),
        Press::Back => play::back(watching),
        Press::Again => play::ask_again(net, watching),
        Press::Nothing => return,
    }
    cues.write(Cue::Choose);
}

fn on_press(
    activate: On<Activate>,
    slots: Query<&SlotOf>,
    net: Res<Net>,
    mut watching: ResMut<WatchStatus>,
    mut opened: ResMut<Opened>,
    mut cues: MessageWriter<Cue>,
) {
    if let Ok(of) = slots.get(activate.entity) {
        press(&of.press, &net, &mut watching, &mut opened, &mut cues);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{ActionIcon, EndingLook};
    use crate::net::api::Selections;

    fn act(value: &str) -> Gesture {
        Gesture {
            kind: "action".into(),
            value: value.into(),
        }
    }

    fn sel(action: &str, piece: Option<&str>, gestures: Vec<Gesture>) -> LegalSelection {
        LegalSelection {
            notation: format!("{action}{gestures:?}"),
            action: action.into(),
            piece: piece.map(String::from),
            gestures,
            ..Default::default()
        }
    }

    /// A game of areas: a unit moved from where it stands, a tower built, a beast called to a
    /// den, a worker hired, and a pass.
    fn turn() -> Turn {
        let pos = Gesture::pos;
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![
                sel(
                    "go",
                    Some("worker"),
                    vec![pos("a"), Gesture::piece("worker"), pos("b")],
                ),
                sel(
                    "go",
                    Some("worker"),
                    vec![pos("d"), Gesture::piece("worker"), pos("b")],
                ),
                sel("build", None, vec![act("build"), pos("a")]),
                sel("build", None, vec![act("build"), pos("c")]),
                sel("call", Some("imp"), vec![act("call-imp"), pos("g")]),
                sel("call", Some("ogre"), vec![act("call-ogre"), pos("g")]),
                sel("hire", None, vec![act("hire"), pos("a")]),
                sel("hire", Some("captain"), vec![act("hire-captain"), pos("a")]),
                sel("pass", None, vec![act("pass")]),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    fn look() -> ActionPanelLook {
        let icon = |actions: &[&str], picture: Option<&str>| ActionIcon {
            actions: actions.iter().map(|a| a.to_string()).collect(),
            picture: picture.map(String::from),
            ..Default::default()
        };
        let mut hire = icon(&["hire"], None);
        hire.pieces.insert("hire".into(), "worker".into());
        ActionPanelLook {
            icons: vec![
                icon(&["go"], Some("move.png")),
                hire,
                icon(&["call"], Some("call.png")),
                icon(&["build"], Some("tower.png")),
                icon(&["raid"], Some("raid.png")),
            ],
            ..Default::default()
        }
    }

    fn info() -> GameInfo {
        let mut info = GameInfo::default();
        let def = |id: &str, label: &str, hint: &str| ActionDef {
            id: id.into(),
            label: label.into(),
            kind: "ruleset".into(),
            hint: hint.into(),
            impulse: String::new(),
        };
        info.actions = vec![
            def("build", "Build a Tower", "Put up a tower."),
            def("call", "Call a Beast", ""),
            def("call-imp", "Call an Imp", "A small one."),
            def("pass", "Pass", "Do nothing."),
        ];
        info
    }

    fn show(turn: Option<&Turn>, open: Option<usize>) -> Shown {
        let picture = |piece: &str| Some(format!("{piece}.png"));
        shown(&look(), &info(), turn, (open, None), &picture, &|_| None)
    }

    fn labels(slots: &[Slot]) -> Vec<&str> {
        slots.iter().map(|s| s.label.as_str()).collect()
    }

    fn set(of: &[&str]) -> BTreeSet<String> {
        of.iter().map(|s| s.to_string()).collect()
    }

    /// Where a slot's selections go, whatever they are of.
    fn places(aims: &Aims) -> BTreeSet<String> {
        aims.keys().cloned().collect()
    }

    #[test]
    fn submit_is_last_whenever_the_move_may_be_sent_and_stands_for_the_choice_that_ends_the_turn() {
        // Nothing may be sent yet: no Submit, and Pass is a tile like any other.
        let mut turn = turn();
        let plain = show(Some(&turn), None);
        assert!(labels(&plain.slots).contains(&"Pass"));
        assert!(!labels(&plain.slots).contains(&SUBMIT));
        // The look says Pass ends the turn: it is Submit, last, called Pass, and no tile of
        // its own.
        turn.submit = vec!["pass".into()];
        let ending = show(Some(&turn), None);
        let named = labels(&ending.slots);
        assert_eq!(
            named.iter().filter(|l| **l == "Pass").count(),
            1,
            "{named:?}"
        );
        let last = ending.slots.last().unwrap();
        assert_eq!((last.label.as_str(), &last.press), ("Pass", &Press::Submit));
        assert_eq!(last.key, Key::Submit);
        // Nobody's turn here: no Submit.
        assert!(!labels(&show(None, None).slots).contains(&SUBMIT));
    }

    /// A look with a tile that ends the turn has it last, after *Submit*, each there only while
    /// it may be pressed; a part of the turn ended alone is *Submit*'s, whose card says what the
    /// game does of the choice it makes.
    #[test]
    fn a_turn_is_ended_by_a_tile_of_its_own() {
        let mut look = look();
        look.submit = vec!["pass".into()];
        look.end = Some(EndingLook {
            label: "End Turn".into(),
            hint: "Your turn is over.".into(),
            says: "ending".into(),
            whole: "turn".into(),
            part: "part".into(),
            ends: vec![],
        });
        let seals = |says: &str| {
            let view = serde_json::json!({"ext": {"view": {"ending": says}}});
            let position: Position = serde_json::from_value(view).unwrap();
            let mut turn = turn();
            turn.submit = look.submit.clone();
            turn.ending = play::Ending::of(look.end.as_ref().unwrap(), &position);
            let none = |_: &str| None;
            let mut now = shown(&look, &info(), Some(&turn), (None, None), &none, &|_| None);
            with_the_rest(&mut now, Some(&turn), vec![], None);
            let at = now.slots.iter().position(|s| s.key == Key::Back).unwrap();
            let seals = now.slots.split_off(at + 1);
            assert!(!labels(&now.slots).contains(&"Pass"), "no tile of its own");
            (seals.into_iter().map(|s| (s.label, s.hint, s.press))).collect::<Vec<_>>()
        };
        let end = || {
            let words = ("End Turn".to_string(), "Your turn is over.".to_string());
            (words.0, words.1, Press::End)
        };
        assert_eq!(seals("turn"), [end()]);
        let part = (SUBMIT.to_string(), "Do nothing.".to_string(), Press::Submit);
        assert_eq!(seals("part"), [part, end()]);
    }

    #[test]
    fn the_panel_reads_the_position_the_move_being_built_leaves_once_something_is_chosen() {
        let game: Position =
            serde_json::from_value(serde_json::json!({"ext": {"view": {"costs": {"x": 1}}}}))
                .unwrap();
        let preview: Position =
            serde_json::from_value(serde_json::json!({"ext": {"view": {"costs": {"x": 9}}}}))
                .unwrap();
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![
                sel("pay", None, vec![act("pay")]),
                sel("pass", None, vec![act("pass")]),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        assert!(std::ptr::eq(read_from(&game, Some(&turn)), &game));
        assert!(std::ptr::eq(read_from(&game, None), &game));
        turn.gesture(&act("pay"));
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec!["pay".into()],
            options: vec![sel("x", None, vec![act("x")])],
            complete: false,
            may_end: false,
            state: Some(preview),
        });
        let read = read_from(&game, Some(&turn));
        assert_eq!(read.view_number("costs", "x"), Some(9));
    }

    #[test]
    fn a_choice_that_costs_says_so_on_its_icon_and_its_card_with_its_pieces_facts() {
        let turn = turn();
        let mut shown = show(Some(&turn), Some(2));
        let cost = |value: &str| match value {
            "call-imp" => Some(2),
            "call-ogre" => Some(0),
            "hire" | "build" => Some(1),
            "pass" => Some(0),
            _ => None,
        };
        let facts = |piece: &str| match piece {
            "imp" => vec!["Strength: 1".to_string()],
            _ => Vec::new(),
        };
        priced(&mut shown, &cost, Some("Cost: {} gold"), &facts);
        let slot = |slots: &[Slot], key: Key| -> Slot {
            slots.iter().find(|s| s.key == key).cloned().unwrap()
        };
        let choice = |v: &str| Key::Choice(v.into());
        // The beasts the row offers, each with its cost on it, even one that costs nothing,
        // and on its card with what the view says of it.
        let imp = slot(&shown.row, choice("call-imp"));
        assert_eq!(
            (imp.badge(), imp.note.as_str()),
            (Some(2), "Cost: 2 gold\nStrength: 1")
        );
        let ogre = slot(&shown.row, choice("call-ogre"));
        assert_eq!(
            (ogre.badge(), ogre.note.as_str()),
            (Some(0), "Cost: 0 gold")
        );
        // A worker hired: the choice of an icon with no picture, its piece the look's.
        assert_eq!(slot(&shown.slots, choice("hire")).badge(), Some(1));
        // The icon that makes its one choice by itself costs what that does.
        let build = slot(&shown.slots, Key::Icon(3));
        assert_eq!(
            (build.badge(), build.note.as_str()),
            (Some(1), "Cost: 1 gold")
        );
        // A tile costing nothing has no number on it; one the view says nothing of, nothing.
        let pass = slot(&shown.slots, choice("pass"));
        assert_eq!((pass.cost, pass.badge()), (Some(0), None));
        assert_eq!(pass.note, "Cost: 0 gold");
        let captain = slot(&shown.slots, choice("hire-captain"));
        assert_eq!((captain.badge(), captain.note.as_str()), (None, ""));
        // An icon that opens a row is no one choice: its choices cost, not it.
        assert_eq!(slot(&shown.slots, Key::Icon(2)).cost, None);
    }

    /// A menu that folds is one icon while there are several pieces to choose between, and the
    /// choices themselves on the panel while there is one.
    #[test]
    fn a_menu_that_folds_is_one_only_while_its_choices_are_of_several_pieces() {
        let mut look = look();
        look.icons[2].menu = Some(crate::appearance::MenuWords {
            label: "Call".into(),
            hint: String::new(),
        });
        look.icons[2].folds = true;
        let picture = |piece: &str| Some(format!("{piece}.png"));
        let show = |turn: &Turn, open: Option<usize>| {
            shown(&look, &info(), Some(turn), (open, None), &picture, &|_| {
                None
            })
        };
        let choice = |v: &str| Key::Choice(v.into());
        let keys = |slots: &[Slot]| -> Vec<Key> { slots.iter().map(|s| s.key.clone()).collect() };
        // An imp or an ogre: one icon, which a click opens.
        let mut turn = turn();
        let now = show(&turn, None);
        let slot = now.slots.iter().find(|s| s.key == Key::Icon(2)).unwrap();
        assert_eq!(
            (slot.label.as_str(), slot.picture.as_deref(), &slot.press),
            ("Call", Some("call.png"), &Press::Open(2))
        );
        assert!(now.row.is_empty() && !keys(&now.slots).contains(&choice("call-imp")));
        let row = show(&turn, Some(2)).row;
        assert_eq!(keys(&row), [choice("call-imp"), choice("call-ogre")]);
        assert_eq!(row[0].picture.as_deref(), Some("imp.png"));
        // Once one is chosen it stands on the panel itself, chosen, in the menu's place.
        turn.gesture(&act("call-imp"));
        let now = show(&turn, None);
        let imp = now.slots.iter().find(|s| s.key == choice("call-imp"));
        assert!(imp.is_some_and(|s| s.on) && !keys(&now.slots).contains(&Key::Icon(2)));
        // An imp alone, though at two prices: each on the panel, and no menu.
        let call = |value: &str| sel("call", Some("imp"), vec![act(value), Gesture::pos("g")]);
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![call("call-imp"), call("call-imp-cheap")],
            complete: false,
            may_end: false,
            state: None,
        });
        let now = keys(&show(&turn, None).slots);
        assert!(now.contains(&choice("call-imp")) && now.contains(&choice("call-imp-cheap")));
        assert!(!now.contains(&Key::Icon(2)));
        // Nothing of it open: nothing on the panel, as of any menu.
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![sel("pass", None, vec![act("pass")])],
            complete: false,
            may_end: false,
            state: None,
        });
        assert!(!keys(&show(&turn, None).slots).contains(&Key::Icon(2)));
    }

    #[test]
    fn each_icon_stands_for_its_actions_and_the_rest_are_tiles() {
        let turn = turn();
        let shown = show(Some(&turn), None);
        assert_eq!(
            labels(&shown.slots),
            [
                "Go",
                "Hire",
                "Hire-captain",
                "Call a Beast",
                "Build a Tower",
                "Raid",
                "Pass"
            ]
        );
        let s = &shown.slots;
        // Moving: where from is a click on the board, so its icon lights where its units stand.
        assert_eq!(s[0].press, Press::Aim(0));
        assert_eq!(places(&s[0].aims), set(&["a", "d"]));
        // An icon with no picture is its choices, each the picture of its piece: the look's,
        // where the selections name none.
        assert_eq!(s[1].picture.as_deref(), Some("worker.png"));
        assert_eq!(s[1].press, Press::Make(act("hire")));
        assert_eq!(s[2].picture.as_deref(), Some("captain.png"));
        // Several choices are opened; one is made.
        assert_eq!(s[3].press, Press::Open(2));
        assert_eq!(s[4].press, Press::Make(act("build")));
        assert_eq!(places(&s[4].aims), set(&["a", "c"]));
        assert_eq!(s[4].hint, "Put up a tower.");
        // Nothing to raid: faint, and a click does nothing.
        assert_eq!(s[5].press, Press::Nothing);
        assert!(s[5].aims.is_empty());
        // A tile for what no icon stands for.
        assert_eq!(s[6].picture, None);
        assert_eq!(s[6].press, Press::Make(act("pass")));
        assert!(shown.row.is_empty());
        assert!(s.iter().all(|s| !s.on));
    }

    #[test]
    fn an_ability_whose_places_a_click_would_choose_is_still_a_tile() {
        // A storm may fall only where nothing else goes: a click there would make it, so the
        // game's panel offers no button for it, but the action panel shows it.
        let pos = Gesture::pos;
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![
                sel(
                    "go",
                    Some("worker"),
                    vec![pos("a"), Gesture::piece("worker"), pos("b")],
                ),
                sel("storm", None, vec![act("storm"), pos("e")]),
                sel("storm", None, vec![act("storm"), pos("f")]),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        assert!(!turn.panel_choices().contains(&act("storm")));
        let shown = show(Some(&turn), None);
        let storm = shown
            .slots
            .iter()
            .find(|s| s.key == Key::Choice("storm".into()))
            .expect("a tile for the storm");
        assert_eq!(storm.press, Press::Make(act("storm")));
        assert_eq!(places(&storm.aims), set(&["e", "f"]));
    }

    #[test]
    fn an_icon_opened_shows_its_choices_and_one_aimed_is_on() {
        let turn = turn();
        let shown = show(Some(&turn), Some(2));
        assert!(shown.slots[3].on);
        assert_eq!(labels(&shown.row), ["Call an Imp", "Call-ogre"]);
        assert_eq!(shown.row[0].picture.as_deref(), Some("imp.png"));
        assert_eq!(shown.row[0].press, Press::Make(act("call-imp")));
        assert_eq!(places(&shown.row[0].aims), set(&["g"]));
        let aimed = show(Some(&turn), Some(0));
        assert!(aimed.slots[0].on);
        assert!(aimed.row.is_empty(), "nothing to open for a move");
    }

    #[test]
    fn an_icon_whose_choice_is_made_stays_on_and_lights_where_it_goes() {
        let mut turn = turn();
        turn.gesture(&act("call-ogre"));
        let shown = show(Some(&turn), None);
        let call = shown.slots.iter().find(|s| s.key == Key::Icon(2)).unwrap();
        assert!(call.on);
        assert_eq!(call.press, Press::Nothing);
        assert_eq!(places(&call.aims), set(&["g"]));
        assert!(shown.slots.iter().filter(|s| s.on).count() == 1);

        // A choice of an icon with no picture stays, chosen, once made.
        let mut turn = self::turn();
        turn.gesture(&act("hire-captain"));
        let shown = show(Some(&turn), None);
        let made: Vec<&Slot> = shown.slots.iter().filter(|s| s.on).collect();
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].picture.as_deref(), Some("captain.png"));
        assert_eq!(places(&made[0].aims), set(&["a"]));

        // Made and waiting to be played, it stays chosen.
        let mut turn = self::turn();
        turn.gesture(&act("hire-captain"));
        turn.gesture(&Gesture::pos("a"));
        assert_eq!(
            turn.stage,
            Stage::Asking,
            "the server is asked what follows"
        );
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![turn.made[0].notation.clone()],
            options: vec![],
            complete: true,
            may_end: false,
            state: None,
        });
        assert_eq!(turn.stage, Stage::Ready);
        let shown = show(Some(&turn), None);
        let made: Vec<&Slot> = shown.slots.iter().filter(|s| s.on).collect();
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].picture.as_deref(), Some("captain.png"));
        assert_eq!(made[0].press, Press::Nothing);

        // A unit picked up on the board is a move begun: Move is on.
        let mut turn = self::turn();
        assert_eq!(turn.gesture(&Gesture::pos("d")), Outcome::Changed);
        let shown = show(Some(&turn), None);
        assert_eq!(shown.slots[0].key, Key::Icon(0));
        assert!(shown.slots[0].on);
        assert_eq!(places(&shown.slots[0].aims), set(&["b"]));
    }

    /// Moving chosen, a click on an area that could begin a move or a tower begins the move.
    #[test]
    fn a_click_that_could_begin_several_selections_begins_the_chosen_actions() {
        let mut turn = turn();
        let mut tried = turn.clone();
        assert_eq!(tried.gesture(&Gesture::pos("a")), Outcome::Ignored);
        turn.prefer = vec!["go".into()];
        assert_eq!(turn.gesture(&Gesture::pos("a")), Outcome::Changed);
        assert_eq!(turn.gestures[0], Gesture::pos("a"));
    }

    /// A choice the look gives a picture of its own is drawn as it, wherever it is; a piece's
    /// own picture is its portrait.
    #[test]
    fn a_choice_the_look_pictures_is_drawn_as_its_picture() {
        let mut look = look();
        look.pictures.insert("pass".into(), "pass.png".into());
        let turn = turn();
        let picture = |piece: &str| Some(format!("{piece}.png"));
        let pictured = shown(
            &look,
            &info(),
            Some(&turn),
            (Some(2), None),
            &picture,
            &|_| None,
        );
        let pass = |shown: &Shown| {
            let tile = shown
                .slots
                .iter()
                .find(|s| s.key == Key::Choice("pass".into()));
            tile.map(|s| (s.picture.clone(), s.portrait)).unwrap()
        };
        assert_eq!(pass(&pictured), (Some("pass.png".into()), false));
        assert!(
            pictured.row.iter().all(|s| s.portrait),
            "{:?}",
            pictured.row
        );
        assert!(!pictured.slots[0].portrait, "an icon is the look's");
        assert_eq!(pass(&show(Some(&turn), None)), (None, false), "else words");
    }

    /// The bar's seal says the look's choice that ends a turn as the game calls it, else the
    /// choice's own id; *Submit* only for a look that names none.
    #[test]
    fn the_seal_has_one_word() {
        let mut look = look();
        assert_eq!(seal_words(&look, &info()).0, SUBMIT);
        look.submit = vec!["pass".into(), "skip".into()];
        assert_eq!(
            seal_words(&look, &info()),
            ("Pass".into(), "Do nothing.".into())
        );
        look.submit = vec!["skip".into(), "pass".into()];
        assert_eq!(
            seal_words(&look, &info()).0,
            "Pass",
            "the first the game names"
        );
        look.submit = vec!["end".into()];
        assert_eq!(
            seal_words(&look, &info()),
            ("End".into(), SUBMIT_HINT.into())
        );
        // With another tile to end the turn by, this one only sends the move.
        look.end = Some(EndingLook::default());
        assert_eq!(
            seal_words(&look, &info()),
            (SUBMIT.into(), SEND_HINT.into())
        );
    }

    const PANEL: &str = r#"
        games = ["g"]
        [action_panel]
        submit = ["pass"]
        [[action_panel.icons]]
        actions = ["go"]
        picture = "move.png"
        [[action_panel.icons]]
        actions = ["call"]
        picture = "call.png"
        [[action_panel.icons]]
        actions = ["build"]
        picture = "tower.png"
    "#;

    const BAR: &str = r#"
        [action_panel.bar]
        labels = true
        tile = "tile.png"
        tile_paint = "paint.png"
        crest = "crest.png"
        crest_eye = "eye.png"
    "#;

    /// The game of areas, its first seat played here and on impulse.
    fn table() -> crate::table::Table {
        let seat = |seat: u32, color: &str, label: &str| crate::net::api::SeatDef {
            seat,
            color: color.into(),
            label: label.into(),
            colors: vec![],
        };
        let mut info = info();
        info.id = "g".into();
        info.seats = vec![seat(1, "n", "North"), seat(2, "s", "South")];
        crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info,
            game: serde_json::from_str(
                r#"{"game_def_id":"g","status":"active","seats":[
                    {"seat":1,"color":"n","name":"Ann","yours":true},
                    {"seat":2,"color":"s","bot":"b1"}]}"#,
            )
            .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{}},"status":"active","move_seq":4,"impulse_seat":1}"#,
            )
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        })
    }

    fn panel_app(look: &str) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(20),
            ))
            .insert_resource(UiFonts::for_test())
            .insert_resource(Appearances(vec![
                crate::appearance::Appearance::parse(look).unwrap(),
            ]))
            .init_resource::<WatchStatus>()
            .add_plugins(ActionPanelSystems);
        let mut watching = app.world_mut().resource_mut::<WatchStatus>();
        watching.target = Some(crate::net::Target::Room("AB12CD".into()));
        watching.table = Some(table());
        watching.turn = Some(turn());
        app
    }

    fn shows<T: Component>(app: &mut App) -> bool {
        let mut root = app.world_mut().query_filtered::<&Node, With<T>>();
        root.single(app.world()).unwrap().display != Display::None
    }

    /// The bar's tiles in their order, each its key, and whether it may be chosen.
    fn bar_tiles(app: &mut App, row: bool) -> Vec<(Entity, Key, bool)> {
        let parent = {
            let mut frames = app
                .world_mut()
                .query_filtered::<Entity, Or<(With<bar::Frame>, With<bar::Ledge>)>>();
            let mut is_ledge = app.world_mut().query::<&bar::Ledge>();
            let all: Vec<Entity> = frames.iter(app.world()).collect();
            all.into_iter()
                .find(|e| is_ledge.get(app.world(), *e).is_ok() == row)
                .unwrap()
        };
        let children: Vec<Entity> = app
            .world()
            .get::<Children>(parent)
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        let mut tiles = app.world_mut().query::<(
            &bar::Tile,
            Option<&SlotOf>,
            Has<bevy::ui::InteractionDisabled>,
        )>();
        children
            .into_iter()
            .filter_map(|e| {
                let (tile, of, disabled) = tiles.get(app.world(), e).ok()?;
                Some((e, tile.key.clone(), of.is_some() && !disabled))
            })
            .collect()
    }

    /// The bar's tiles laid out by Bevy itself, in windows of every height and on a desktop at each scale:
    /// all in one line while they have room for it. The bar is as wide as its tiles, and at 125 % the last
    /// of them was held to have no room by a fraction of a pixel, and stood under the bar.
    #[test]
    fn the_bars_tiles_stand_in_one_line_at_every_scale_of_the_desktop() {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo, Viewport};
        use bevy::ui::update::propagate_ui_target_cameras;
        use bevy::ui::{
            ComputedUiRenderTargetInfo, ComputedUiTargetCamera, ui_layout_system,
            ui_surface::UiSurface,
        };
        let mut app = panel_app(&format!("{PANEL}{BAR}"));
        app.add_plugins((
            bevy::app::HierarchyPropagatePlugin::<ComputedUiTargetCamera>::new(PostUpdate),
            bevy::app::HierarchyPropagatePlugin::<ComputedUiRenderTargetInfo>::new(PostUpdate),
        ))
        .init_resource::<UiScale>()
        .init_resource::<UiSurface>()
        .init_resource::<bevy::text::TextPipeline>()
        .init_resource::<bevy::text::FontCx>()
        .init_resource::<bevy::text::RemSize>()
        .init_resource::<bevy::text::ScaleCx>()
        .add_systems(
            PostUpdate,
            (propagate_ui_target_cameras, ui_layout_system).chain(),
        )
        .configure_sets(
            PostUpdate,
            (
                bevy::app::PropagateSet::<ComputedUiTargetCamera>::default(),
                bevy::app::PropagateSet::<ComputedUiRenderTargetInfo>::default(),
            )
                .after(propagate_ui_target_cameras)
                .before(ui_layout_system),
        );
        let camera = app.world_mut().spawn(Camera2d).id();
        // They come one after another, each rising to its place.
        (0..100).for_each(|_| app.update());
        let mut under = vec![];
        for percent in [100, 125, 133, 150, 175] {
            for height in (500..1500).step_by(50) {
                let scale_factor = percent as f32 / 100.0;
                let physical_size = UVec2::new(2400 * percent / 100, height * percent / 100);
                app.world_mut().entity_mut(camera).insert(Camera {
                    computed: ComputedCameraValues {
                        target_info: Some(RenderTargetInfo {
                            physical_size,
                            scale_factor,
                        }),
                        ..default()
                    },
                    viewport: Some(Viewport {
                        physical_size,
                        ..default()
                    }),
                    ..default()
                });
                app.insert_resource(bar::Room {
                    width: 2400.0,
                    height: height as f32,
                });
                app.update();
                app.update();
                let tiles = bar_tiles(&mut app, false);
                assert!(tiles.len() > 3);
                let middles: Vec<f32> = tiles
                    .iter()
                    .map(|(tile, ..)| {
                        let world = app.world();
                        assert!(world.get::<ComputedNode>(*tile).unwrap().size().x > 0.0);
                        world.get::<UiGlobalTransform>(*tile).unwrap().translation.y
                    })
                    .collect();
                if middles.iter().any(|y| (y - middles[0]).abs() > 1.0) {
                    under.push((percent, height));
                }
            }
        }
        assert!(under.is_empty(), "under the bar at {under:?}");
    }

    /// A look without a bar of its own draws the panel as it always has: a plain card of icons
    /// and tiles. With one, the bar is drawn in its place: a tile for each, kept as the turn
    /// goes on, the row of choices an icon opens on the ledge over it, and the seal last,
    /// quiet while nothing may be sent.
    #[test]
    fn a_look_without_a_bar_draws_the_plain_card_and_with_one_its_bar() {
        let mut plain = panel_app(PANEL);
        plain.update();
        let wanted = plain.world().resource::<Now>().0.clone().unwrap();
        assert!(wanted.bar.is_none());
        let mut slots = plain.world_mut().query_filtered::<&SlotOf, With<Plain>>();
        let labels: Vec<String> = slots.iter(plain.world()).map(|s| s.label.clone()).collect();
        assert_eq!(labels, self::labels(&wanted.shown.slots));
        assert!(shows::<ActionBar>(&mut plain));
        assert!(!shows::<bar::BarRoot>(&mut plain));
        let mut tiles = plain.world_mut().query::<&bar::Tile>();
        assert_eq!(tiles.iter(plain.world()).count(), 0);

        let mut app = panel_app(&format!("{PANEL}{BAR}"));
        app.update();
        assert!(!shows::<ActionBar>(&mut app));
        assert!(shows::<bar::BarRoot>(&mut app));
        let mut slots = app.world_mut().query_filtered::<&SlotOf, With<Plain>>();
        assert_eq!(slots.iter(app.world()).count(), 0, "no plain card");
        let now = app.world().resource::<Now>().0.clone().unwrap();
        let tiles = bar_tiles(&mut app, false);
        let keys: Vec<Key> = tiles.iter().map(|(_, k, _)| k.clone()).collect();
        let mut wanted: Vec<Key> = now.shown.slots.iter().map(|s| s.key.clone()).collect();
        wanted.push(Key::Submit);
        assert_eq!(keys, wanted, "the seal last");
        assert!(!tiles.last().unwrap().2, "quiet: nothing may be sent");
        assert_eq!(
            now.seal.0, "Pass",
            "called as the game calls what ends a turn"
        );
        assert!(bar_tiles(&mut app, true).is_empty());

        // An icon opened: its row stands on the ledge; the bar's tiles are those that were.
        app.world_mut().resource_mut::<Opened>().icon = Some(1);
        app.update();
        let after = bar_tiles(&mut app, false);
        assert_eq!(
            after.iter().map(|t| t.0).collect::<Vec<_>>(),
            tiles.iter().map(|t| t.0).collect::<Vec<_>>(),
            "kept, not made again"
        );
        let call = after[1].0;
        assert!(app.world().get::<SlotOf>(call).unwrap().on);
        assert!(
            app.world().get::<bar::Motion>(call).unwrap().pop.is_some(),
            "it pops"
        );
        let row = bar_tiles(&mut app, true);
        assert_eq!(row.len(), 2, "{row:?}");
        assert!(row.iter().all(|t| t.2));
        for _ in 0..60 {
            app.update();
        }
        assert!(shows::<bar::Ledge>(&mut app));
        let bar = *app.world().resource::<bar::BarMotion>();
        assert!(
            bar.raised > 0.99 && bar.eye > 0.99 && bar.ledge > 0.99,
            "{bar:?}"
        );

        // Pointed at, a tile that may be chosen lifts.
        let go = after[0].0;
        app.world_mut().entity_mut(go).insert(Hovered(true));
        for _ in 0..10 {
            app.update();
        }
        let lifted = app.world().get::<UiTransform>(go).unwrap().translation.y;
        assert!(matches!(lifted, Val::Px(y) if y < -3.0), "{lifted:?}");
        // Its glow is lit, and gone before the tile beside it: Bevy's blur is a sigma.
        let glow = app.world().get::<BoxShadow>(go).unwrap().0[0];
        assert!(glow.color.alpha() > 0.5, "{glow:?}");
        let s = app.world().resource::<bar::Built>().scale;
        let (Val::Px(spread), Val::Px(blur)) = (glow.spread_radius, glow.blur_radius) else {
            panic!("{glow:?}");
        };
        assert!(
            blur > 0.0 && bar::glow_reach(spread, blur) < bar::GAP * s,
            "{glow:?} at {s}"
        );

        // Closed, the row may no longer be chosen, and goes once the ledge has sunk.
        app.world_mut().resource_mut::<Opened>().icon = None;
        app.update();
        assert!(bar_tiles(&mut app, true).iter().all(|t| !t.2));
        for _ in 0..30 {
            app.update();
        }
        assert!(bar_tiles(&mut app, true).is_empty());
        assert!(!shows::<bar::Ledge>(&mut app));

        // Another seat's turn: the bar settles, its eye shut, nothing may be chosen.
        app.world_mut().resource_mut::<WatchStatus>().turn = None;
        for _ in 0..60 {
            app.update();
        }
        let bar = *app.world().resource::<bar::BarMotion>();
        assert!(bar.raised < 0.01 && bar.eye < 0.01, "{bar:?}");
        assert!(bar_tiles(&mut app, false).iter().all(|t| !t.2));
    }

    /// A turn of choices of pieces (whom to hire, then where), a stone of the first seat's
    /// color to swap to, and a pass.
    fn hiring() -> Turn {
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![
                sel(
                    "hire",
                    Some("worker"),
                    vec![Gesture::piece("worker"), Gesture::pos("a")],
                ),
                // Both go to the same position, so no click on the board makes either.
                sel(
                    "hire",
                    Some("captain"),
                    vec![Gesture::piece("captain"), Gesture::pos("a")],
                ),
                sel("swap", None, vec![Gesture::piece("n")]),
                sel("pass", None, vec![act("pass")]),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    /// A look with a status board, and nothing for the action panel.
    const BOARDED: &str = "games = [\"g\"]\n[status]\n";

    /// The plain card's tile labelled `label`.
    fn plain_slot(app: &mut App, label: &str) -> Entity {
        let mut slots = app
            .world_mut()
            .query_filtered::<(Entity, &SlotOf), With<Plain>>();
        slots
            .iter(app.world())
            .find(|(_, s)| s.label == label)
            .map(|(e, _)| e)
            .unwrap_or_else(|| panic!("no tile {label}"))
    }

    /// Each piece in the row an icon opens has how many of it the seat has out, lost and left, as
    /// the seat's card counts them; the tiles of the bar itself have none.
    #[test]
    fn the_pieces_an_icon_offers_say_how_many_are_out_and_left() {
        let look = format!(
            "{PANEL}{BAR}[action_panel.facts]\nview = \"units\"\nwords = []\n\
             [status.card]\ncodex = \"book.json\"\n"
        );
        let mut app = panel_app(&look);
        let book = serde_json::json!({"facts": [
            {"key": "pool", "of": "total", "is": "stock"},
            {"key": "held", "is": "lost"},
        ]});
        let mut library = crate::codex::Library::default();
        library.shelve("g", "book.json", serde_json::from_value(book).unwrap());
        app.insert_resource(library);
        let mut watching = app.world_mut().resource_mut::<WatchStatus>();
        let state = &mut watching.table.as_mut().unwrap().state.state;
        state.ext = serde_json::json!({"view": {"seats": {"1": {"units": [
            {"id": "imp", "total": 6, "pool": 3, "held": 1},
            {"id": "worker", "total": 6, "pool": 2},
        ]}}}});
        app.update();
        app.world_mut().resource_mut::<Opened>().icon = Some(1);
        app.update();
        let pips = |app: &mut App, row: bool| -> Vec<(Key, Option<Pips>)> {
            let tiles = bar_tiles(app, row);
            let mut on = app.world_mut().query::<(Entity, &bar::PipsOn)>();
            let on: Vec<_> = on.iter(app.world()).map(|(e, p)| (e, p.0)).collect();
            let world = app.world();
            let tile_of = |plate: Entity| {
                let foot = world.get::<ChildOf>(plate).unwrap().parent();
                world.get::<ChildOf>(foot).unwrap().parent()
            };
            tiles
                .into_iter()
                .map(|(e, key, _)| {
                    let pips = on.iter().find(|(p, _)| tile_of(*p) == e);
                    (key, pips.map(|(_, p)| *p))
                })
                .collect()
        };
        let imp = Pips {
            out: 2,
            lost: 1,
            left: 3,
        };
        assert_eq!(
            pips(&mut app, true),
            [
                (Key::Choice("call-imp".into()), Some(imp)),
                (Key::Choice("call-ogre".into()), None),
            ],
            "none for a piece the position does not count"
        );
        assert!(pips(&mut app, false).iter().all(|(_, p)| p.is_none()));
        // One more called up: the tile says so.
        let mut watching = app.world_mut().resource_mut::<WatchStatus>();
        let state = &mut watching.table.as_mut().unwrap().state.state;
        state.ext["view"]["seats"]["1"]["units"][0]["pool"] = 2.into();
        app.update();
        let imp = Pips {
            out: 3,
            lost: 1,
            left: 2,
        };
        assert_eq!(pips(&mut app, true)[0].1, Some(imp));
    }

    /// The card of a choice of the order of play has the seats in that order, by their emblems:
    /// a dot of its paint for a seat whose emblem the look does not draw.
    #[test]
    fn a_choice_of_the_order_of_play_shows_the_seats_in_that_order() {
        let look = format!(
            "{PANEL}{BAR}[status.emblems]\nn = \"north.png\"\n\
             [wheels]\norder = \"order\"\nradius = 0.01\n\
             [wheels.choices.pass]\nbase = \"wheel\"\n"
        );
        let mut app = panel_app(&look);
        let mut watching = app.world_mut().resource_mut::<WatchStatus>();
        let state = &mut watching.table.as_mut().unwrap().state.state;
        state.ext = serde_json::json!({"view": {"order": {"pass": [2, 1]}}});
        app.update();
        let now = app.world().resource::<Now>().0.clone().unwrap();
        let ordered: Vec<_> = (now.shown.slots.iter())
            .filter(|s| !s.order.is_empty())
            .collect();
        assert_eq!(ordered.len(), 1);
        assert_eq!(ordered[0].key, Key::Choice("pass".into()));
        let pictures: Vec<_> = ordered[0].order.iter().map(|e| e.picture.clone()).collect();
        assert_eq!(pictures, [None, Some("north.png".into())]);
        let tile = bar_tiles(&mut app, false)
            .into_iter()
            .find(|(_, key, _)| *key == Key::Choice("pass".into()))
            .unwrap()
            .0;
        app.world_mut().entity_mut(tile).insert(Hovered(true));
        bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), explain).unwrap();
        let said = app.world().resource::<Saying>().0.clone().unwrap();
        assert!(
            matches!(said.order[..], [Mark::Dot(_), Mark::Picture(_)]),
            "{:?}",
            said.order
        );
    }

    /// An icon without a hint says what it is called, and once it is chosen nothing more: the
    /// plaque asks what is next.
    #[test]
    fn an_icon_chosen_with_only_its_label_to_say_has_no_card() {
        let mut app = panel_app(&format!("{PANEL}{BAR}"));
        app.update();
        let tile = bar_tiles(&mut app, false)[0].0;
        app.world_mut().entity_mut(tile).insert(Hovered(true));
        let mut said = |on: bool, hint: &str| {
            let mut slot = app.world_mut().get_mut::<SlotOf>(tile).unwrap();
            (slot.on, slot.hint, slot.note) = (on, hint.into(), String::new());
            app.world_mut().resource_mut::<Saying>().0 = None;
            bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), explain).unwrap();
            app.world().resource::<Saying>().0.is_some()
        };
        assert!(said(false, "") && said(false, "More.") && said(true, "More."));
        assert!(!said(true, ""));
    }

    /// What is chosen on the slate of the wheels in the air is not offered here as well, and the rest of the
    /// panel is as it was.
    #[test]
    fn a_choice_made_on_the_wheels_slate_is_not_on_the_panel() {
        use crate::wheels::{OnSlate, Shown as Wheels, Wheel};
        let mut app = panel_app(&format!("{PANEL}{BAR}"));
        app.update();
        let keys = |app: &App| -> Vec<Key> {
            let now = app.world().resource::<Now>().0.clone().unwrap();
            now.shown.slots.iter().map(|s| s.key.clone()).collect()
        };
        let before = keys(&app);
        let pass = Key::Choice("pass".into());
        assert!(before.contains(&pass));
        app.insert_resource(Wheels(vec![Wheel {
            choice: Gesture {
                kind: "action".into(),
                value: "pass".into(),
            },
            label: "Pass".into(),
            hint: String::new(),
            base: "wheel".into(),
            way: Default::default(),
            seats: vec![],
            emblem: false,
        }]));
        let slate = |on| OnSlate { on, asked: None };
        app.insert_resource(slate(false));
        app.update();
        assert_eq!(keys(&app), before);
        app.insert_resource(slate(true));
        app.update();
        let rest: Vec<Key> = before.into_iter().filter(|k| *k != pass).collect();
        assert_eq!(keys(&app), rest);
        assert!(!rest.is_empty());
    }

    /// What an icon's words are about is among the panel's other choices: the card of them goes
    /// over the whole panel, the plaque above it too, in the middle of the icon.
    #[test]
    fn an_icons_words_go_over_the_whole_panel() {
        let mut app = panel_app(PANEL);
        app.update();
        let label = {
            let mut slots = app.world_mut().query_filtered::<&SlotOf, With<Plain>>();
            slots.iter(app.world()).next().unwrap().label.clone()
        };
        let slot = plain_slot(&mut app, &label);
        // Laid out on a screen of two pixels to one.
        let laid = |middle: Vec2, size: Vec2| {
            let node = ComputedNode {
                size,
                inverse_scale_factor: 0.5,
                ..default()
            };
            let at = bevy::math::Affine2::from_translation(middle);
            (node, UiGlobalTransform::from(at))
        };
        let on = laid(Vec2::new(700.0, 1300.0), Vec2::splat(96.0));
        app.world_mut().entity_mut(slot).insert((Hovered(true), on));
        let panel = {
            let mut panels = app.world_mut().query_filtered::<Entity, With<ActionBar>>();
            panels.single(app.world()).unwrap()
        };
        let on = laid(Vec2::new(1280.0, 1300.0), Vec2::new(1600.0, 200.0));
        app.world_mut().entity_mut(panel).insert(on);
        let over = |app: &mut App| {
            bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), explain).unwrap();
            app.world().resource::<Saying>().0.clone().unwrap().over
        };
        assert_eq!(over(&mut app), Some(Vec2::new(350.0, 600.0)));
        // Over the row a choice opened, too, when it has one.
        let row = laid(Vec2::new(1280.0, 1120.0), Vec2::new(800.0, 120.0));
        app.world_mut().spawn((bar::Ledge, row));
        assert_eq!(over(&mut app), Some(Vec2::new(350.0, 530.0)));
    }

    /// Where the game's panel stands aside (a look with a status board), the action panel
    /// offers what it would have, even with no icons of the look's (the plain card, its actions
    /// tiles): a tile for each choice that is no action (a color's with its paint beside it),
    /// and Back, last but for the seal, which may be chosen once something was and takes it
    /// back. A game whose look has no status board has none of them here: its card has them.
    #[test]
    fn with_the_game_panel_aside_the_panel_offers_its_choices_and_back() {
        let mut app = panel_app(BOARDED);
        app.world_mut().resource_mut::<WatchStatus>().turn = Some(hiring());
        let (net, _requests) = Net::for_test();
        app.insert_resource(net);
        app.update();
        let now = app.world().resource::<Now>().0.clone().unwrap();
        let keys: Vec<Key> = now.shown.slots.iter().map(|s| s.key.clone()).collect();
        assert_eq!(
            keys,
            [
                Key::Choice("pass".into()),
                Key::Choice("worker".into()),
                Key::Choice("captain".into()),
                Key::Choice("n".into()),
                Key::Back,
            ]
        );
        let slot = |key: Key| now.shown.slots.iter().find(|s| s.key == key).unwrap();
        assert_eq!(
            slot(Key::Choice("worker".into())).press,
            Press::Make(Gesture::piece("worker"))
        );
        assert_eq!(
            places(&slot(Key::Choice("worker".into())).aims),
            set(&["a"]),
            "where it leads"
        );
        assert!(
            slot(Key::Choice("n".into())).paint.is_some(),
            "a color's paint"
        );
        assert_eq!(
            slot(Key::Back).press,
            Press::Nothing,
            "nothing to take back"
        );
        assert!(shows::<ActionBar>(&mut app), "the plain card");

        // The worker chosen: Back may be chosen, and takes it back.
        let worker = plain_slot(&mut app, "Worker");
        app.world_mut().trigger(Activate { entity: worker });
        app.update();
        let turn = |app: &App| app.world().resource::<WatchStatus>().turn.clone().unwrap();
        assert_eq!(turn(&app).gestures, [Gesture::piece("worker")]);
        let now = app.world().resource::<Now>().0.clone().unwrap();
        let back = now.shown.slots.iter().find(|s| s.key == Key::Back).unwrap();
        assert_eq!(back.press, Press::Back);
        let back = plain_slot(&mut app, BACK);
        app.world_mut().trigger(Activate { entity: back });
        app.update();
        assert!(turn(&app).gestures.is_empty(), "taken back");

        // Without a status board, the game's panel has them: none here.
        let mut card = panel_app(PANEL);
        card.world_mut().resource_mut::<WatchStatus>().turn = Some(hiring());
        card.update();
        let now = card.world().resource::<Now>().0.clone().unwrap();
        assert!(
            now.shown.slots.iter().all(|s| matches!(
                &s.key,
                Key::Icon(_) | Key::Choice(_) | Key::Submit
            ) && s.key != Key::Choice("worker".into())),
            "{:?}",
            now.shown.slots
        );
    }

    /// Back stands beside the seal on the bar, its picture the look's where it has one; and
    /// *Try again* comes where the server could not say what may be played.
    #[test]
    fn back_is_a_tile_of_the_bar_beside_the_seal() {
        let look = format!("{PANEL}{BAR}back = \"back.png\"\n[status]\n");
        let mut app = panel_app(&look);
        app.update();
        let tiles = bar_tiles(&mut app, false);
        let keys: Vec<Key> = tiles.iter().map(|(_, k, _)| k.clone()).collect();
        assert_eq!(&keys[keys.len() - 2..], [Key::Back, Key::Submit]);
        let now = app.world().resource::<Now>().0.clone().unwrap();
        let back = now.shown.slots.iter().find(|s| s.key == Key::Back).unwrap();
        assert_eq!(back.picture.as_deref(), Some("back.png"));
        let (back_tile, ..) = tiles[tiles.len() - 2];
        let tile = app.world().get::<bar::Tile>(back_tile).unwrap();
        assert!(tile.apart && tile.kind == bar::Kind::Icon);

        let mut failed = turn();
        failed.stage = Stage::Failed;
        let mut shown = Shown::default();
        with_the_rest(&mut shown, Some(&failed), vec![], None);
        let keys: Vec<Key> = shown.slots.iter().map(|s| s.key.clone()).collect();
        assert_eq!(keys, [Key::Again, Key::Back]);
        assert_eq!(shown.slots[0].press, Press::Again);
    }

    /// The plaque over the panel says what the game's panel would have of the player's turn
    /// (its very words), and nothing while another seat plays: what that seat is asked is its
    /// banner's. A look without the plaque's keys draws it plain; with them, in its art.
    #[test]
    fn the_plaque_says_what_the_turn_asks() {
        let mut app = panel_app(BOARDED);
        app.update();
        let asked = app.world().resource::<plaque::Asked>().0.clone().unwrap();
        let wanted = {
            let watching = app.world().resource::<WatchStatus>();
            let appearances = app.world().resource::<Appearances>();
            let (table, turn) = (watching.table.as_ref(), watching.turn.as_ref());
            game_panel::turn_words(table.unwrap(), turn.unwrap(), appearances)
        };
        assert!(!wanted.hint.is_empty());
        assert_eq!(asked.words, wanted.hint);
        let mut plaques = app
            .world_mut()
            .query_filtered::<(Has<ImageNode>, Has<BackgroundColor>), With<plaque::Plaque>>();
        assert_eq!(
            plaques.single(app.world()).unwrap(),
            (false, true),
            "drawn plain"
        );
        let mut texts = app.world_mut().query::<(&Text, &ChildOf)>();
        assert!(
            texts.iter(app.world()).any(|(t, _)| t.0 == wanted.hint),
            "lettered"
        );
        // Its line of words is no wider than the plaque may be less its sides, in pixels, so
        // long words are wrapped there whenever it is laid out and the plaque grows a line for
        // them (a percentage of the plaque is nothing while its height is found).
        let mut plaques = app
            .world_mut()
            .query_filtered::<&Node, With<plaque::Plaque>>();
        let Val::Px(widest) = plaques.single(app.world()).unwrap().max_width else {
            panic!("the plaque's width");
        };
        let mut lines = app.world_mut().query::<(&plaque::PlaqueLine, &Node)>();
        let (sides, line) = lines.single(app.world()).unwrap();
        assert!(sides.inset > 0.0);
        assert_eq!(line.max_width, Val::Px(widest - sides.inset));

        // Another seat's impulse: nothing of it here, however the view words what it is asked.
        {
            let mut watching = app.world_mut().resource_mut::<WatchStatus>();
            watching.turn = None;
            let table = watching.table.as_mut().unwrap();
            table.state.impulse_seat = Some(2);
            table.state.state.ext = serde_json::json!({"view": {"impulse": "Choose a den."}});
        }
        app.update();
        assert!(app.world().resource::<plaque::Asked>().0.is_none());
        for _ in 0..60 {
            app.update();
        }
        let mut texts = app.world_mut().query::<&Text>();
        let said: Vec<String> = texts.iter(app.world()).map(|t| t.0.clone()).collect();
        assert!(
            !said.iter().any(|t| t.contains("Choose a den.")),
            "faded out: {said:?}"
        );

        // A look with the plaque's art draws it in its art.
        let look =
            format!("{PANEL}{BAR}plaque = \"plaque.png\"\nplaque_cut = [8, 8, 8, 8]\n[status]\n");
        let mut app = panel_app(&look);
        app.update();
        let mut plaques = app
            .world_mut()
            .query_filtered::<Has<ImageNode>, With<plaque::Plaque>>();
        assert!(plaques.single(app.world()).unwrap(), "in its art");

        // Where the game's panel shows (no status board), no plaque: the panel says it.
        let mut app = panel_app(PANEL);
        app.update();
        assert!(app.world().resource::<plaque::Asked>().0.is_none());
    }

    #[test]
    fn with_no_turn_every_icon_is_faint() {
        let shown = show(None, None);
        assert_eq!(
            labels(&shown.slots),
            ["Go", "Call a Beast", "Build a Tower", "Raid"]
        );
        assert!(shown.slots.iter().all(|s| s.press == Press::Nothing));
    }

    #[test]
    fn a_menu_is_there_while_it_has_a_choice_and_shows_even_one_beside_it() {
        let look = ActionPanelLook {
            icons: vec![
                ActionIcon {
                    actions: vec!["card".into()],
                    ..Default::default()
                },
                ActionIcon {
                    choices: vec!["card-hex".into(), "curse-*".into()],
                    picture: Some("menu.png".into()),
                    menu: Some(crate::appearance::MenuWords {
                        label: "Spells".into(),
                        hint: "What your spells do.".into(),
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let info = info();
        let pos = |p: &str| Gesture::pos(p);
        let turn = |options: Vec<LegalSelection>| {
            let mut t = Turn::new(1);
            t.answered(Selections {
                seat: 1,
                ply: 0,
                made: vec![],
                options,
                complete: false,
                may_end: false,
                state: None,
            });
            t
        };
        let show =
            |t: &Turn, open| shown(&look, &info, Some(t), (open, None), &|_| None, &|_| None);
        let keys = |slots: &[Slot]| slots.iter().map(|s| s.key.clone()).collect::<Vec<_>>();
        let choice = |v: &str| Key::Choice(v.into());

        // What no menu stands for is as it was; the menu is not there.
        let none = turn(vec![
            sel("card", None, vec![act("card-tax")]),
            sel("pass", None, vec![act("pass")]),
        ]);
        assert_eq!(
            keys(&show(&none, None).slots),
            [choice("card-tax"), choice("pass")]
        );

        // One choice of its own, of an action another icon stands for: opened, never made at once.
        let mut one = turn(vec![
            sel("card", None, vec![act("card-tax")]),
            sel("card", None, vec![act("card-hex"), pos("a")]),
            sel("card", None, vec![act("card-hex"), pos("b")]),
        ]);
        let closed = show(&one, None);
        assert_eq!(keys(&closed.slots), [choice("card-tax"), Key::Icon(1)]);
        let menu = &closed.slots[1];
        assert_eq!(
            (menu.label.as_str(), &menu.press),
            ("Spells", &Press::Open(1))
        );
        assert_eq!(menu.hint, "What your spells do.");
        assert!(closed.row.is_empty());
        assert_eq!(keys(&show(&one, Some(1)).row), [choice("card-hex")]);

        // Chosen: the menu stays lit while a click on the board is waited for.
        one.gesture(&act("card-hex"));
        let made = show(&one, None);
        assert_eq!(keys(&made.slots), [Key::Icon(1)]);
        assert!(made.slots[0].on && made.row.is_empty());

        // By the start of its choices' names.
        let many = turn(vec![
            sel("curse", None, vec![act("curse-red")]),
            sel("curse", None, vec![act("curse-blue")]),
            sel("cursed", None, vec![act("cursed")]),
        ]);
        let open = show(&many, Some(1));
        assert_eq!(keys(&open.slots), [Key::Icon(1), choice("cursed")]);
        assert_eq!(keys(&open.row), [choice("curse-red"), choice("curse-blue")]);
    }

    #[test]
    fn a_menu_offers_what_is_done_with_a_piece_where_it_stands() {
        use crate::appearance::{MenuWords, StaysLook};
        let pos = Gesture::pos;
        let at = |action: &str, piece: &str| LegalSelection {
            to: Some("a".into()),
            ..sel(
                action,
                Some("worker"),
                vec![pos("a"), Gesture::piece(piece), pos("a")],
            )
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![
                at("man", "worker"),
                sel(
                    "leave",
                    Some("worker"),
                    vec![pos("a"), Gesture::piece("post:worker"), pos("b")],
                ),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        let stays = |action: &str, label: &str| StaysLook {
            action: action.into(),
            label: label.into(),
            ..Default::default()
        };
        let look = ActionPanelLook {
            icons: vec![
                ActionIcon {
                    actions: vec!["leave".into()],
                    picture: Some("go.png".into()),
                    ..Default::default()
                },
                ActionIcon {
                    actions: vec!["build".into()],
                    menu: Some(MenuWords {
                        label: "Post".into(),
                        hint: String::new(),
                    }),
                    picture: Some("post.png".into()),
                    stays: vec![stays("man", "Man the post"), stays("leave", "Step off")],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let show =
            |turn: &Turn, open| shown(&look, &info(), Some(turn), open, &|_| None, &|_| None);
        let menu = show(&turn, (None, None));
        assert_eq!(menu.slots[1].press, Press::Open(1));
        assert!(menu.row.is_empty());
        // All it has is there, what is not open faint: nothing may be built, and leaving for
        // somewhere else is a move, not a step off where one stands.
        let row = show(&turn, (Some(1), Some(0))).row;
        let words: Vec<(&str, &Press, bool)> = row
            .iter()
            .map(|s| (s.label.as_str(), &s.press, s.on))
            .collect();
        assert_eq!(
            words,
            [
                ("Build a Tower", &Press::Nothing, false),
                ("Man the post", &Press::Stay(1, 0), true),
                ("Step off", &Press::Nothing, false),
            ]
        );
        assert_eq!(places(&row[1].aims), set(&["a"]));
        // Chosen, the piece glows, and a click on it does it: nothing else is lit, and a click
        // elsewhere does nothing.
        turn.prefer = vec!["man".into()];
        turn.in_place = true;
        let picks = picks::picks(&turn, &look, "teal");
        assert_eq!(picks.len(), 1, "{picks:?}");
        assert_eq!(picks[0].kinds, ["worker"]);
        assert_eq!(picks[0].post, picks::Post::Off);
        assert!(picks::only_picked(&turn, &look).contains("a"));
        assert_eq!(turn.gesture(&pos("b")), Outcome::Ignored);
        assert_eq!(turn.clone().gesture(&pos("a")), Outcome::Ask);
        assert_eq!(turn.enter_picked(&picks[0].gestures), Outcome::Ask);
        assert_eq!(turn.made.last().unwrap().action, "man");
    }
}
