//! A battle the view describes, for a game whose look has `[battle]` (look format 18): a card
//! over the board while it is fought, and each side's dice thrown on its position. Nothing here
//! names a game or says what a battle is: the look says where the view keeps it, what its parts
//! are called and in what order, what a die's faces mean and how what each side takes is said
//! (`BattleLook`); the view, as ever, what is happening.
//!
//! - **The card** names the battle and its position, lists the battle's parts in order with
//!   the one under way lit and those behind it done, the abilities of that part that ask for a
//!   choice (the one the game waits on brighter), and each side: its seat, its dice once
//!   thrown, each lit as its face means, and what it takes.
//! - **In a look's own art** (`[battle] banner`, format 71) the card is drawn as its banners are,
//!   under that one's scene, in place of the plain panel and of the banner (`banners/fight.rs`):
//!   as large as a banner while it says how the dice fell, and smaller while the battle goes on.
//! - **The parts are passed one at a time.** The server may go through several in one move
//!   (no ability to use before the dice: the battle goes straight on to them), so the card
//!   lights each it passed in turn, a moment apiece ([`STEP`]), before it stops where the
//!   battle is. A battle seen first when a game is opened is shown where it is at once.
//! - **The dice are thrown** onto the battle's position as the card comes to the part they are
//!   rolled in (`BattleLook::roll`), and again if they change there (a reroll): each side's in
//!   a row of its own, in its seat's paint, each tumbling down to show the face it rolled, clear
//!   of the pieces and within the board's picture (`arrange`), on the ground where it lands, which
//!   may be another area's, higher or lower than the battle's (`ground`); each sounds as it lands
//!   (`sounds::Cue::Roll`). What a face means is the card's to say. Where the look pictures the dice's sides (`BattleLook::pictures`)
//!   they are blank dice with those pictures on them in place of pips, the rest blank.
//! - **Any other dice are thrown the same way**: those of a stage a selection is shown in
//!   (`stages.rs`), with pips, in one row where it says they were rolled, or in the middle of
//!   the several positions it is about, and larger there, for they are seen from further off.
//! - **It reads the move being built**: once this client's seat has chosen something towards
//!   its move (a hit assigned), the server's preview of it (`Turn::preview`), as the move after
//!   the game's ([`source`]), so the card is on to what the panel then asks for.
//! - **Once the battle is over** the card grows to a banner's size to say how it ended, is there
//!   to be read ([`OVER_READ`]), and is then taken off the table with its dice, before anything
//!   else is told or asked (`moment.rs`), or gone with the next move, if that comes first. Where
//!   the player confirms each turn (`banners::ConfirmTurns`) it has a button, *OK*, and stays,
//!   and the game with it (`net::Paced::fought`), until that is clicked ([`Reads`]). A battle over
//!   before this client saw it is not shown.
//! - **One battle may come before another** (an ability that has a battle of its own fought
//!   first): the view then keeps the first beside the second ([`Battle::earlier`]), also where
//!   one move decided both, and may say what it came about by ([`Battle::by`], on the card after
//!   the title). Each is shown from its start to its end, the second once the first has lain
//!   there to be read ([`OVER_READ`]).
//! - **One that begins is heard**, where the look has a sound for it (`[sounds] fight`,
//!   `sounds::Cue::Fight`): as the card comes up, not for one a game was opened in the middle of.
//! - **What was rolled may be given out by hand** (`[battle.assign]`, format 104, `battle/assign.rs`): the
//!   enemy's dice that show it picked up and put down on the units it falls to.
//! - **A flag is planted where it is fought** (`[battle.flag]`, format 105, `battle/flag.rs`), with both
//!   seats' emblems on it, for as long as the card is up.
//! - **It is not hurried.** While the card steps through the parts, the dice tumble, and for a
//!   moment once it is over, the next move waits (`net::Paced::hold`, `Follow::busy`): a bot's
//!   battle is seen part by part, its dice landing and what each side took, before play goes on.
//!
//! [`read`] and [`Follow`], which decide what is shown, have no Bevy in them.

use std::f32::consts::{PI, TAU};

use bevy::camera::primitives::MeshAabb;
use bevy::color::Luminance;
use bevy::light::NotShadowCaster;
use bevy::picking::Pickable;
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, observe};

use crate::appearance::{Appearances, BattleLook};
use crate::banners::fight::{self, Fight, FightSide};
use crate::banners::{BannersOn, ConfirmTurns, Makings, button_ok, pace_scale};
use crate::board::{Footing, Heights, Layout, PieceAt};
use crate::browser::{self, colors};
use crate::fonts::UiFonts;
use crate::game_panel;
use crate::globe::Hung;
use crate::grasp::InHand;
use crate::hand::Held;
use crate::look;
use crate::map_zoom::{RestsOn, Zooms};
use crate::net::api::Position;
use crate::net::{MovePace, Paced, WatchStatus, confirms_at};
use crate::pace::Pace;
use crate::play::Turn;
use crate::props;
use crate::scourge;
use crate::sounds::Cue;
use crate::stages::Show;
use crate::table::{Said, Table};
use crate::textures;
use crate::warm::{self, Warm};

pub mod assign;
pub mod flag;

pub struct BattlePlugin;

impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Follow>()
            .init_resource::<Drawn>()
            .add_message::<Cue>()
            .add_systems(Startup, spawn_card)
            .add_systems(
                Update,
                (
                    warm_dice.run_if(crate::front::scene_wanted),
                    follow.in_set(Followed).after(crate::net::Released),
                    card,
                    dice,
                    tumble,
                )
                    .chain(),
            )
            .init_resource::<fight::Shown>()
            .add_systems(Update, fight::come.after(card))
            .add_systems(Update, keep_in_room)
            .add_message::<crate::sounds::Own>()
            .add_systems(Update, flag::wave.after(Followed));
        assign::add(app);
    }
}

/// Where what is shown of the battle is brought up to the move shown.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Followed;

/// How long the card lights each part the battle passed, in seconds.
pub const STEP: f64 = 0.9;
/// How long a battle just over is there to be read once the card has caught up with it, at
/// *Normal*, before it is taken off the table: what each side took. The next move waits for it.
pub const OVER_READ: f64 = 2.0;
/// How long a die takes to come to rest, in seconds, and how much later than the one before
/// it the next of its row is thrown.
const THROW: f64 = 0.9;
const STAGGER: f64 = 0.08;

/// How long a row of this many dice takes to come to rest, in seconds.
pub fn thrown_for(dice: usize) -> f64 {
    THROW + STAGGER * dice.saturating_sub(1) as f64
}

/// A battle as the view says it, through the game's look.
#[derive(Debug, Clone, PartialEq)]
pub struct Battle {
    /// Its position.
    pub area: String,
    /// Its position's name, for the card.
    pub area_name: String,
    /// What it came about by, in the view's words, where the view says (the name of an ability);
    /// so a battle of the same seats in the same place is another one than one that says
    /// otherwise.
    pub by: Option<String>,
    /// The part under way; none once it is over.
    pub part: Option<String>,
    pub resolved: bool,
    pub sides: Vec<Side>,
    pub abilities: Vec<Ability>,
    /// The battle fought just before this one, over, where the view keeps it: shown first.
    pub earlier: Option<Box<Battle>>,
}

/// One side of a battle.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    pub seat: u32,
    /// The view's own name and color for it, where it gives them: how a side no seat plays (the
    /// board's own pieces, fighting back) is told and painted. A seat's are the game's.
    pub name: Option<String>,
    pub color: Option<String>,
    /// The faces it rolled, in order.
    pub dice: Vec<u8>,
    /// What it takes, each as the look says it (`BattleLook::results`): only those not none.
    pub takes: Vec<String>,
    /// How many results of the part under way are still to be given out to its units, where the view says
    /// (`BattleLook::assign`).
    pub left: Option<u32>,
}

/// An ability of the part under way that asks for a choice.
#[derive(Debug, Clone, PartialEq)]
pub struct Ability {
    pub name: String,
    /// The seat it belongs to, which may not be the one that answers it.
    pub seat: u32,
    /// Whether the game waits on it now.
    pub current: bool,
}

/// The battle the view keeps (`ext.view.<look.view>`), if it keeps one, with the one before it
/// where that is there too (its `earlier`, over).
pub fn read(ext: &serde_json::Value, look: &BattleLook) -> Option<Battle> {
    let b = &ext["view"][look.view.as_str()];
    let mut battle = read_one(b, look)?;
    battle.earlier = read_one(&b["earlier"], look)
        .filter(|earlier| earlier.resolved)
        .map(Box::new);
    Some(battle)
}

fn read_one(b: &serde_json::Value, look: &BattleLook) -> Option<Battle> {
    let area = b["area"].as_str()?.to_string();
    let seat = |v: &serde_json::Value| v.as_u64().and_then(|s| u32::try_from(s).ok());
    let said = |v: &serde_json::Value| v.as_str().filter(|w| !w.is_empty()).map(String::from);
    let sides = b["sides"]
        .as_array()?
        .iter()
        .filter_map(|s| {
            Some(Side {
                seat: seat(&s["seat"])?,
                name: said(&s["name"]),
                color: said(&s["color"]),
                dice: s["dice"]
                    .as_array()
                    .map(|d| {
                        d.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
                            .collect()
                    })
                    .unwrap_or_default(),
                takes: look
                    .results
                    .iter()
                    .filter_map(|(field, words)| {
                        let n = s[field.as_str()].as_i64().filter(|n| *n != 0)?;
                        Some(words.replace("{}", &n.to_string()))
                    })
                    .collect(),
                left: (look.assign.as_ref())
                    .and_then(|a| s[a.left.as_str()].as_u64())
                    .and_then(|n| u32::try_from(n).ok()),
            })
        })
        .collect();
    let abilities = b["abilities"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Ability {
                        name: a["name"].as_str()?.to_string(),
                        seat: seat(&a["seat"])?,
                        current: a["current"].as_bool().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let resolved = b["resolved"].as_bool().unwrap_or(false);
    Some(Battle {
        area_name: b["area_name"].as_str().unwrap_or(&area).to_string(),
        area,
        by: b["by"]
            .as_str()
            .map(str::trim)
            .filter(|by| !by.is_empty())
            .map(String::from),
        part: b["part"]
            .as_str()
            .filter(|p| !p.is_empty() && !resolved)
            .map(String::from),
        resolved,
        sides,
        abilities,
        earlier: None,
    })
}

impl Battle {
    /// The side `seat` fights on.
    fn side(&self, seat: u32) -> Option<&Side> {
        self.sides.iter().find(|s| s.seat == seat)
    }

    /// Whether this is the same fight as `other` goes on with: at the same position between
    /// the same seats, come about the same way, and not over where `other` was (the next
    /// battle there is another).
    fn goes_on_from(&self, other: &Battle) -> bool {
        let seats = |b: &Battle| b.sides.iter().map(|s| s.seat).collect::<Vec<_>>();
        self.area == other.area
            && self.by == other.by
            && seats(self) == seats(other)
            && (!other.resolved || self.dice() == other.dice())
    }

    /// What the card calls it: the look's title at its position, and what it came about by.
    fn title(&self, look: &BattleLook) -> String {
        let title = look.title.replace("{}", &self.area_name);
        match &self.by {
            Some(by) => format!("{title} by {by}"),
            None => title,
        }
    }

    /// Every side's dice.
    fn dice(&self) -> Vec<&[u8]> {
        self.sides.iter().map(|s| s.dice.as_slice()).collect()
    }

    fn rolled(&self) -> bool {
        self.sides.iter().any(|s| !s.dice.is_empty())
    }

    /// How far along the look's parts it is: the place of the part under way, or past them
    /// all once over. None for a part the look does not name.
    fn reached(&self, look: &BattleLook) -> Option<usize> {
        if self.resolved {
            return Some(look.parts.len());
        }
        let part = self.part.as_deref()?;
        look.parts.iter().position(|(p, _)| p == part)
    }
}

/// How a battle that is over leaves the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reads {
    /// Not by itself: it is over only in the server's preview of the move being built.
    Never,
    /// Once it has been there to be read for this long, in seconds.
    After(f64),
    /// Once the player has said that they read it (*OK* on its card).
    Asked,
}

/// What is shown of the battle of the game watched, from what the view says, move by move.
#[derive(Resource, Debug, Default, Clone)]
pub struct Follow {
    room: Option<String>,
    /// The battle followed, as last read.
    pub battle: Option<Battle>,
    /// The move it ended in (its position is the last it is shown in).
    ended_at: Option<u64>,
    /// The parts lit as passed: the part lit now is this one.
    pub shown: usize,
    stepped_at: f64,
    /// The dice thrown, and when; none thrown yet. A time of `f64::NEG_INFINITY` lies at rest.
    pub thrown: Option<(Vec<Vec<u8>>, f64)>,
    /// Whether the card and the dice are shown.
    pub visible: bool,
    /// When the battle shown, over, had been shown to its end; none before.
    rested_at: Option<f64>,
    /// Whether the battle shown, over, is there until the player says that they read it.
    pub asks: bool,
    /// Whether they have.
    confirmed: bool,
    /// When the battle shown began, where it was seen to: not of one a game was opened in the
    /// middle of.
    begun: Option<f64>,
    /// Whether the battle after the one shown waits for it to be read.
    waits: bool,
    /// The move the one that waits was over in, if it is over.
    next_over: Option<u64>,
    /// The battles seen to their ends last, the latest at the end: kept while the view has none
    /// or has another (the server's preview of a move being built may leave it out, or declare
    /// the next), so that one is not taken for another when the view has it again.
    past: Vec<Past>,
    /// The moves after which the view was last read.
    seq: u64,
}

/// A battle seen to its end.
#[derive(Debug, Clone, PartialEq)]
struct Past {
    battle: Battle,
    /// The move it ended in.
    ended: u64,
    /// Whether it was read and taken off the table.
    read: bool,
}

/// How many of them are kept: the game's own last one, and one that is over in a preview.
const MOST_PAST: usize = 2;

impl Follow {
    /// Follows the battle the view of `room` keeps after `seq` moves, at `now` seconds, every
    /// frame; says whether what is shown changed.
    pub fn update(
        &mut self,
        room: &str,
        seq: u64,
        battle: Option<Battle>,
        look: &BattleLook,
        now: f64,
        reads: Reads,
    ) -> bool {
        let seen = |f: &Follow| {
            (
                f.room.clone(),
                f.battle.clone(),
                f.shown,
                f.thrown.clone(),
                f.visible,
                f.asks,
            )
        };
        let before = seen(self);
        self.follow(room, seq, battle, look, now, reads);
        self.seq = seq;
        self.leave(now, reads);
        before != seen(self)
    }

    /// Takes a battle that is over off the table once it has been read, or asks the player
    /// whether they have. The battle before another gives way to that one instead (`read_out`).
    fn leave(&mut self, now: f64, reads: Reads) {
        let rested = self.rested_at.filter(|_| self.over());
        self.asks = reads == Reads::Asked && rested.is_some() && !self.confirmed;
        let read = match reads {
            Reads::Never => false,
            Reads::After(secs) => rested.is_some_and(|at| now - at >= secs - 1e-6),
            Reads::Asked => rested.is_some() && self.confirmed,
        };
        if read && !self.waits {
            self.visible = false;
            let shown = self.battle.as_ref();
            for past in &mut self.past {
                past.read |= Some(&past.battle) == shown;
            }
        }
    }

    /// Keeps `battle`, over since the move `ended`, among those seen to their ends.
    fn keep(&mut self, battle: &Battle, ended: u64) {
        if let Some(past) = self.past.iter_mut().find(|p| p.battle == *battle) {
            past.ended = ended;
            return;
        }
        self.past.push(Past {
            battle: battle.clone(),
            ended,
            read: false,
        });
        if self.past.len() > MOST_PAST {
            self.past.remove(0);
        }
    }

    /// The player says that they read how the battle shown ended.
    pub fn confirm(&mut self) {
        self.confirmed = self.asks;
    }

    fn follow(
        &mut self,
        room: &str,
        seq: u64,
        battle: Option<Battle>,
        look: &BattleLook,
        now: f64,
        reads: Reads,
    ) {
        let opened = self.room.as_deref() != Some(room);
        let Some(battle) = battle else {
            let past = std::mem::take(&mut self.past);
            *self = Follow {
                room: Some(room.to_string()),
                past: if opened { Vec::new() } else { past },
                ..Follow::default()
            };
            return;
        };
        if opened {
            let target = battle.reached(look);
            // A game opened: shown as it is, with nothing passed again, and only if still on.
            *self = Follow {
                room: Some(room.to_string()),
                visible: !battle.resolved,
                shown: target.unwrap_or(0),
                stepped_at: now,
                thrown: battle
                    .rolled()
                    .then(|| (dice_of(&battle), f64::NEG_INFINITY)),
                battle: Some(battle),
                ..Follow::default()
            };
            return;
        }
        // One seen to its end before, in the view again: it lies there as it did, or is gone
        // with a move made since, and is never fought again. Not the one followed, that goes on:
        // another may fall just as the last did.
        let goes_on = self
            .battle
            .as_ref()
            .is_some_and(|b| *b == battle || seq >= self.seq && battle.goes_on_from(b));
        if !goes_on && let Some(past) = self.past.iter().find(|p| p.battle == battle) {
            let (ended, read) = (past.ended, past.read);
            *self = Follow {
                room: self.room.take(),
                ended_at: Some(ended),
                shown: look.parts.len(),
                stepped_at: now,
                thrown: battle
                    .rolled()
                    .then(|| (dice_of(&battle), f64::NEG_INFINITY)),
                visible: seq <= ended && !read,
                rested_at: Some(f64::NEG_INFINITY),
                battle: Some(battle),
                past: std::mem::take(&mut self.past),
                ..Follow::default()
            };
            return;
        }
        // The battle fought just before it is shown to its end first.
        let next_resolved = battle.resolved;
        let first = battle.earlier.clone().filter(|earlier| {
            !self.went_on_to(&battle) && !self.read_out(earlier, seq, now, reads)
        });
        self.waits = first.is_some();
        let battle = first.map_or(battle, |earlier| *earlier);
        let target = battle.reached(look);
        let fresh = !self
            .battle
            .as_ref()
            .is_some_and(|before| battle.goes_on_from(before));
        if fresh {
            // One that was over while the battle before it was still shown ended in that move.
            let after =
                battle.earlier.is_some() && self.battle.as_ref() == battle.earlier.as_deref();
            self.ended_at = self.next_over.filter(|_| after);
            self.shown = 0;
            self.stepped_at = now;
            self.thrown = None;
            self.rested_at = None;
            self.confirmed = false;
            self.visible = true;
            self.begun = Some(now);
        }
        self.next_over = if self.waits && next_resolved {
            self.next_over.or(Some(seq))
        } else {
            None
        };
        if !battle.resolved {
            // Over in a preview of a move taken back since.
            self.ended_at = None;
        } else if self.ended_at.is_none() {
            self.ended_at = Some(seq);
        }
        if self.ended_at.is_some_and(|ended| seq > ended) {
            self.visible = false;
        }
        // One part at a time, towards where the battle is; where it is, the next part it goes
        // on to is lit a moment after it does.
        match target {
            Some(target) if self.shown < target => {
                while self.shown < target && now - self.stepped_at >= STEP - 1e-6 {
                    self.shown += 1;
                    self.stepped_at += STEP;
                }
            }
            _ => self.stepped_at = now,
        }
        let roll = look.parts.iter().position(|(p, _)| *p == look.roll);
        if battle.rolled() && roll.is_some_and(|r| self.shown >= r) {
            let dice = dice_of(&battle);
            if self.thrown.as_ref().is_none_or(|(d, _)| *d != dice) {
                self.thrown = Some((dice, now));
            }
        }
        if let Some(ended) = self.ended_at.filter(|_| battle.resolved) {
            self.keep(&battle, ended);
        }
        self.battle = Some(battle);
        let previewed = reads == Reads::Never && !self.waits;
        if !self.over() || self.going(look, now) > 0.0 || previewed {
            self.rested_at = None;
        } else if self.rested_at.is_none() {
            self.rested_at = Some(now);
        }
    }

    /// Whether the battle followed is `later` already, the one before it shown and read.
    fn went_on_to(&self, later: &Battle) -> bool {
        self.battle
            .as_ref()
            .is_some_and(|b| b.earlier == later.earlier && later.goes_on_from(b))
    }

    /// Whether `battle`, which is over, has been shown to its end and read (for a moment, or as
    /// the player says where they are asked); or a move has been made since.
    fn read_out(&self, battle: &Battle, seq: u64, now: f64, reads: Reads) -> bool {
        let read = |at: f64| match reads {
            Reads::Asked => self.confirmed,
            _ => now - at >= OVER_READ - 1e-6,
        };
        self.battle.as_ref() == Some(battle)
            && (self.rested_at.is_some_and(read) || self.ended_at.is_some_and(|ended| seq > ended))
    }

    /// How long what is shown still takes at `now`, in seconds: the battle shown (`going`),
    /// and, where another waits for it, the moment it is there to be read.
    pub fn busy(&self, look: &BattleLook, now: f64) -> f64 {
        let next = if self.waits && self.visible {
            OVER_READ + STEP / 2.0
        } else {
            0.0
        };
        self.going(look, now) + next
    }

    /// How long what is shown of the battle still takes at `now`, in seconds: the parts the
    /// card has still to light, and the dice still to come to rest. None shown, none.
    fn going(&self, look: &BattleLook, now: f64) -> f64 {
        let Some(battle) = self.battle.as_ref().filter(|_| self.visible) else {
            return 0.0;
        };
        let steps = battle
            .reached(look)
            .map_or(0, |t| t.saturating_sub(self.shown)) as f64;
        let stepping = (steps * STEP - (now - self.stepped_at)).max(0.0);
        let rolling = self.still_at().map_or(0.0, |at| at - now);
        stepping.max(rolling).max(0.0)
    }

    /// What the battle shown is at, for whoever waits for it (`moment.rs`); none shown, none.
    pub fn fight(&self, look: &BattleLook, now: f64) -> Option<crate::moment::Fight> {
        self.battle.as_ref().filter(|_| self.visible)?;
        Some(crate::moment::Fight {
            busy: self.busy(look, now),
            on: !self.over(),
        })
    }

    /// Whether the battle shown is over, in the position it ended in.
    pub fn over(&self) -> bool {
        self.visible && self.battle.as_ref().is_some_and(|b| b.resolved)
    }

    /// Whether the battle shown was seen to begin, and is not one a game was opened in the middle of.
    pub fn seen_to_begin(&self) -> bool {
        self.begun.is_some()
    }

    /// When the dice thrown last lie still, if they were seen to be thrown.
    fn still_at(&self) -> Option<f64> {
        let (dice, at) = self.thrown.as_ref().filter(|(_, at)| at.is_finite())?;
        let most = dice.iter().map(Vec::len).max().unwrap_or(0);
        Some(at + THROW + STAGGER * most.saturating_sub(1) as f64)
    }

    /// Whether the card is telling how the dice fell at `now`, as large as a banner.
    fn told(&self, now: f64) -> bool {
        self.visible
            && self
                .still_at()
                .is_some_and(|at| (at..at + fight::READ).contains(&now))
    }

    /// Whether the card has caught up with the battle.
    fn caught_up(&self, look: &BattleLook) -> bool {
        self.battle
            .as_ref()
            .and_then(|b| b.reached(look))
            .is_none_or(|t| self.shown >= t)
    }
}

fn dice_of(battle: &Battle) -> Vec<Vec<u8>> {
    battle.sides.iter().map(|s| s.dice.clone()).collect()
}

/// The position the battle is read from, and the move it stands after: the server's preview of
/// the move being built for this client's seat, once something is chosen (a kill assigned: the
/// battle is on to the pains), as the move after the game's; else the game's own. The latest
/// preview there is: of a move that throws dice the server does not say the end, and the game's
/// own position still has the battle before the one declared. Never while an earlier position is
/// looked at.
fn source<'a>(table: &'a Table, turn: Option<&'a Turn>) -> (&'a Position, u64) {
    let seq = table.state.move_seq;
    turn.filter(|t| t.asked_at == seq && table.looked_at().is_none())
        .and_then(|t| t.previews().into_iter().next())
        .map_or((&table.state.state, seq), |after| (after, seq + 1))
}

/// The battle look of the game watched.
fn look_of<'a>(appearances: &'a Appearances, table: &Table) -> Option<&'a BattleLook> {
    appearances.for_game(&table.info.id)?.battle.as_ref()
}

fn follow(
    watching: Res<WatchStatus>,
    appearances: Res<Appearances>,
    time: Res<Time>,
    mut followed: ResMut<Follow>,
    (mut paced, pace): (Option<ResMut<Paced>>, Option<Res<MovePace>>),
    confirms: Option<Res<ConfirmTurns>>,
    mut cues: MessageWriter<Cue>,
) {
    let table = watching.table.as_ref();
    let Some((table, look)) = table.and_then(|t| Some((t, look_of(&appearances, t)?))) else {
        if followed.room.is_some() {
            *followed = Follow::default();
        }
        if let Some(paced) = &mut paced {
            paced.fought(false);
        }
        return;
    };
    let pace = pace.map_or(Pace::Normal, |p| p.0);
    let (position, seq) = source(table, watching.turn.as_ref());
    let battle = read(&position.ext, look);
    let reads = if seq > table.state.move_seq {
        Reads::Never
    } else if confirms.is_some_and(|c| c.0) && confirms_at(table) && table.again.is_none() {
        Reads::Asked
    } else {
        Reads::After(OVER_READ * f64::from(pace_scale(pace)))
    };
    let begun = followed.begun;
    let thrown = followed.thrown.as_ref().map(|(_, at)| *at);
    // Its clock moves every frame; only what is shown changing is a change.
    let changed = followed.bypass_change_detection().update(
        &table.room_code,
        seq,
        battle,
        look,
        time.elapsed_secs_f64(),
        reads,
    );
    if let Some(paced) = &mut paced {
        paced.fought(followed.asks);
    }
    let sounds = appearances.for_game(&table.info.id).map(|l| &l.sounds);
    if followed.visible
        && followed.begun.is_some()
        && followed.begun != begun
        && sounds.is_some_and(|s| s.fight.is_some())
    {
        cues.write(Cue::Fight);
    }
    if changed {
        followed.set_changed();
        // The next move waits until it has been seen: the parts, the dice, and how it ended.
        let now = time.elapsed_secs_f64();
        let mut busy = followed.busy(look, now);
        let dwell = f64::from(pace.dwell());
        let told = followed.still_at().filter(|_| look.banner.is_some());
        if let Some(at) = told.filter(|_| followed.thrown.as_ref().map(|(_, at)| *at) != thrown) {
            // How the dice fell is there to be read, as a banner is.
            busy = busy.max(at - now + fight::READ * dwell.min(1.0));
        }
        if followed.over() && !followed.waits {
            busy = busy.max(followed.busy(look, now) + OVER_READ * dwell);
        }
        if let Some(mut paced) = paced.filter(|_| busy > 0.0) {
            paced.hold(busy as f32);
        }
    }
}

// ---- the card --------------------------------------------------------------------------------

/// The strip along the window's top the card is centred in (the banners stand under it while
/// it shows: `banners.rs`).
#[derive(Component)]
pub struct CardStrip;

fn spawn_card(mut commands: Commands) {
    commands.spawn((
        Name::new("Battle card"),
        CardStrip,
        crate::login::MainOnly,
        Pickable::IGNORE,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(strip_edges(default(), false).0),
            right: px(strip_edges(default(), false).1),
            top: px(game_panel::MARGIN),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

/// Keeps the strip between the panels beside the game (`camera::Room`: a status board in the
/// right column), so the card is centred in the room they leave and runs under neither.
fn keep_in_room(
    room: Option<Res<crate::camera::Room>>,
    aside: Option<Res<game_panel::Aside>>,
    mut strip: Query<&mut Node, With<CardStrip>>,
) {
    let Some(room) = room else {
        return;
    };
    let aside = aside.is_some_and(|a| a.0);
    let (left, right) = strip_edges(*room, aside);
    for mut node in &mut strip {
        let (left, right) = (px(left), px(right));
        if node.left != left {
            node.left = left;
        }
        if node.right != right {
            node.right = right;
        }
    }
}

/// How far in from the window's left and right edges the card's strip runs: clear of the game's
/// panel but while it stands aside (`game_panel::Aside`), and of what the room says covers
/// either side.
fn strip_edges(room: crate::camera::Room, aside: bool) -> (f32, f32) {
    let card = if aside {
        0.0
    } else {
        game_panel::MARGIN + game_panel::WIDTH
    };
    let left = room.left.max(card) + game_panel::MARGIN;
    (left, room.right + game_panel::MARGIN)
}

/// The paint of a side that no seat plays, by the color the view gives it; none for a seat's.
fn paint_of_nobody(
    appearances: &Appearances,
    table: &Table,
    battle: &Battle,
    seat: u32,
) -> Option<Color> {
    if table.info.seats.iter().any(|d| d.seat == seat) {
        return None;
    }
    let color = battle.side(seat)?.color.as_deref()?;
    Some(appearances.seat_paint(&table.info.id, color, seat))
}

/// The paint a face is lit in on the card, by its place among the
/// look's faces (the best is 0); none for one that gives nothing.
fn face_paint(rank: Option<usize>) -> Option<Color> {
    match rank {
        Some(0) => Some(colors::BAD),
        Some(_) => Some(colors::WARN),
        None => None,
    }
}

/// What the card was last built from.
#[derive(Debug, PartialEq)]
struct CardKey {
    room: Option<String>,
    battle: Option<Battle>,
    shown: usize,
    landed: bool,
    thrown: bool,
    asks: bool,
    /// How large it is drawn in the look's art, and how large a banner is in this window; 0 as a
    /// plain panel.
    size: (f32, f32),
}

#[allow(clippy::too_many_arguments)]
fn card(
    mut commands: Commands,
    followed: Res<Follow>,
    watching: Res<WatchStatus>,
    appearances: Res<Appearances>,
    fonts: Option<Res<UiFonts>>,
    time: Res<Time>,
    (mut makings, mut art, on): (Makings, ResMut<fight::Shown>, Option<Res<BannersOn>>),
    mut strip: Query<(Entity, &mut Node), With<CardStrip>>,
    mut built: Local<Option<CardKey>>,
) {
    let Ok((strip, mut node)) = strip.single_mut() else {
        return;
    };
    // The dice on the card wait for those on the table to land.
    let landed = followed
        .thrown
        .as_ref()
        .is_some_and(|(_, at)| time.elapsed_secs_f64() - at >= THROW);
    // In the look's art it is as large as a banner while it says how the dice fell and how the
    // battle ended, unless the player goes on or wants no banners.
    let drawn = makings.fight_scene().is_some();
    let size = if drawn {
        let building = watching
            .turn
            .as_ref()
            .is_some_and(|t| t.preview().is_some());
        let large = !building && on.is_none_or(|on| on.0);
        let large = large && (followed.over() || followed.told(time.elapsed_secs_f64()));
        art.size.go(if large { 1.0 } else { fight::SMALL });
        art.step(time.delta_secs(), followed.visible);
        (art.size.at, makings.scale(false))
    } else {
        (0.0, 0.0)
    };
    let key = CardKey {
        size,
        room: watching.table.as_ref().map(|t| t.room_code.clone()),
        battle: followed.battle.clone().filter(|_| followed.visible),
        shown: followed.shown,
        landed,
        thrown: followed.thrown.is_some(),
        asks: followed.asks,
    };
    if built.as_ref() == Some(&key) {
        return;
    }
    *built = Some(key);
    let (Some(table), Some(battle), Some(fonts)) = (
        watching.table.as_ref(),
        followed.battle.as_ref().filter(|_| followed.visible),
        fonts,
    ) else {
        node.display = Display::None;
        commands.entity(strip).despawn_related::<Children>();
        return;
    };
    let Some(look) = look_of(&appearances, table) else {
        node.display = Display::None;
        return;
    };
    node.display = Display::Flex;
    commands.entity(strip).despawn_related::<Children>();
    let f = &*fonts;
    let dots = |seat: u32| {
        table
            .info
            .seats
            .iter()
            .find(|d| d.seat == seat)
            .map(|d| appearances.seat_paints(&table.info.id, d))
            .or_else(|| Some(vec![paint_of_nobody(&appearances, table, battle, seat)?]))
            .unwrap_or_default()
    };
    let label = |seat: u32| {
        table
            .info
            .seats
            .iter()
            .find(|d| d.seat == seat)
            .map(|d| d.label.clone())
            .or_else(|| battle.side(seat)?.name.clone())
            .unwrap_or_else(|| format!("Seat {seat}"))
    };
    let roll = look.parts.iter().position(|(p, _)| *p == look.roll);
    let past_roll = roll.is_some_and(|r| followed.shown > r) || battle.resolved;
    let still = landed || (past_roll && followed.thrown.is_none());
    if drawn {
        let pictures: std::collections::BTreeMap<u8, &str> = look.picture_numbers().collect();
        let sides = battle.sides.iter().map(|side| FightSide {
            seat: side.seat,
            label: label(side.seat),
            color: (table.info.seats.iter())
                .find(|d| d.seat == side.seat)
                .map(|d| d.color.clone())
                .or_else(|| side.color.clone())
                .unwrap_or_default(),
            paint: paint_of_nobody(&appearances, table, battle, side.seat),
            dice: (side.dice.iter().filter(|_| still))
                .map(|&face| {
                    let gives = look.face(face).map(|(n, _)| n);
                    let picture = pictures.get(&face).map(|p| p.to_string());
                    // Dice with pictures have no numbers: a side with none is blank.
                    let number = pictures.is_empty().then_some(face);
                    (number, gives, picture)
                })
                .collect(),
            takes: if past_roll && still {
                side.takes.clone()
            } else {
                Vec::new()
            },
        });
        let asks = followed.caught_up(look) && !battle.resolved;
        let fight = Fight {
            title: battle.title(look),
            parts: (look.parts.iter().enumerate())
                .map(|(n, (_, words))| (words.clone(), n.cmp(&followed.shown)))
                .collect(),
            asks: (battle.abilities.iter().filter(|_| asks))
                .map(|a| (a.seat, a.name.clone(), a.current))
                .collect(),
            sides: sides.collect(),
            ok: followed.asks,
        };
        let mut done = false;
        commands.entity(strip).with_children(|p| {
            done = makings.fight(p, &fonts, &fight, &art, size.1);
        });
        if done {
            return;
        }
    }
    commands.entity(strip).with_children(|p| {
        p.spawn((
            Name::new("Battle"),
            Pickable::IGNORE,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                padding: UiRect::axes(px(14), px(10)),
                border_radius: BorderRadius::all(px(12)),
                max_width: px(620),
                ..default()
            },
            BackgroundColor(colors::PANEL),
        ))
        .with_children(|c| {
            c.spawn(browser::line(
                f.semibold(17.0),
                colors::TEXT,
                &battle.title(look),
            ));
            // The parts, in order.
            c.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(6),
                row_gap: px(4),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                for (n, (_, words)) in look.parts.iter().enumerate() {
                    let (fill, ink, edge, font) = match n.cmp(&followed.shown) {
                        std::cmp::Ordering::Less => (
                            colors::ACCENT_SOFT,
                            colors::MUTED,
                            colors::ACCENT_SOFT,
                            f.regular(13.0),
                        ),
                        std::cmp::Ordering::Equal => (
                            colors::CHOSEN,
                            colors::TEXT,
                            colors::CHOSEN_HOVER,
                            f.semibold(14.0),
                        ),
                        std::cmp::Ordering::Greater => (
                            Color::NONE,
                            colors::DISABLED,
                            colors::BORDER,
                            f.regular(13.0),
                        ),
                    };
                    row.spawn((
                        Node {
                            padding: UiRect::axes(px(9), px(3)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                        BackgroundColor(fill),
                        BorderColor::all(edge),
                    ))
                    .with_child(browser::line(font, ink, words));
                }
            });
            // The abilities of the part under way, once the card has caught up with it.
            if followed.caught_up(look) && !battle.resolved {
                for a in &battle.abilities {
                    let (ink, font) = if a.current {
                        (colors::WARN, f.semibold(14.0))
                    } else {
                        (colors::MUTED, f.regular(14.0))
                    };
                    c.spawn(browser::said(
                        font,
                        ink,
                        &[Said::Seat(a.seat), Said::words(a.name.clone())],
                        &dots,
                        11.0,
                    ));
                }
            }
            // The sides.
            for side in &battle.sides {
                c.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(browser::said(
                        f.semibold(15.0),
                        colors::TEXT,
                        &[Said::Seat(side.seat), Said::words(label(side.seat))],
                        &dots,
                        12.0,
                    ));
                    if still {
                        for &face in &side.dice {
                            let meant = look.face(face);
                            let fill = face_paint(meant.map(|(n, _)| n)).unwrap_or(colors::BLANK);
                            let ink = if meant.is_some() {
                                Color::srgb(0.08, 0.08, 0.09)
                            } else {
                                colors::MUTED
                            };
                            row.spawn((
                                Node {
                                    width: px(24),
                                    height: px(24),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border_radius: BorderRadius::all(px(5)),
                                    ..default()
                                },
                                BackgroundColor(fill),
                            ))
                            .with_child(browser::line(
                                f.semibold(14.0),
                                ink,
                                &face.to_string(),
                            ));
                        }
                    }
                    if past_roll && !side.takes.is_empty() {
                        row.spawn(browser::line(
                            f.regular(14.0),
                            colors::MUTED,
                            &side.takes.join("  ·  "),
                        ));
                    }
                });
            }
            if followed.asks {
                c.spawn((
                    ok_button(),
                    Node {
                        align_self: AlignSelf::Center,
                        padding: UiRect::axes(px(22), px(5)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(colors::BUTTON),
                ))
                .with_child((
                    browser::line(f.semibold(16.0), colors::TEXT, "OK"),
                    Pickable::IGNORE,
                ));
            }
        });
    });
}

/// The button of a battle that is over, which the player says with that they read it.
pub fn ok_button() -> impl Bundle {
    (button_ok(), observe(on_ok))
}

/// It is clicked: the card and the dice go, and the game goes on once the banner that waited for
/// them, if there is one, has been read (it holds the next move: `banners.rs`).
fn on_ok(_: On<Activate>, mut followed: ResMut<Follow>) {
    followed.confirm();
}

// ---- the dice on the table -------------------------------------------------------------------

/// A die thrown: where it starts and lands in the board's space, how it lies when it has, the
/// axis it tumbles about, and when it was thrown.
#[derive(Component, Debug, Clone, Copy)]
pub struct Thrown {
    from: Vec3,
    pub to: Vec3,
    lies: Quat,
    axis: Vec3,
    at: f64,
}

#[cfg(test)]
impl Thrown {
    /// One lying there, thrown long ago.
    pub fn lying(at: Vec3) -> Thrown {
        Thrown {
            from: at,
            to: at,
            lies: Quat::IDENTITY,
            axis: Vec3::Y,
            at: f64::NEG_INFINITY,
        }
    }
}

/// The dice drawn, so they are thrown again only when they change.
#[derive(Resource, Default)]
struct Drawn {
    key: Option<(Entity, Cast)>,
    things: Vec<Entity>,
}

/// Dice to be thrown on the table: where, those of each side of the middle, and what for.
#[derive(Debug, Clone, PartialEq)]
struct Cast {
    at: Vec<String>,
    rows: Vec<Vec<Die>>,
    of: For,
}

/// What dice are thrown for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// A battle: they are given out by hand (`assign.rs`).
    Battle,
    /// What an area is scourged with (`scourge.rs`), by the results a battle has: as large as a stage's, for the
    /// area is all there is to see, and they lie there until that is over, though the table has gone on from the
    /// stage they were thrown in.
    Scourge,
    /// Anything else a stage throws some for.
    Stage,
}

impl For {
    /// Whether their sides have the pictures a battle's look gives its dice.
    fn is_pictured(self) -> bool {
        self != For::Stage
    }

    /// How large one is, against the pitch.
    fn wide(self) -> f32 {
        match self {
            For::Battle => DIE_WIDE,
            For::Scourge | For::Stage => DIE_ALONE,
        }
    }
}

/// A die of a cast: its color, whose it is, what it shows, and when it is thrown. One still to be
/// rolled (None) has its place in the row, and is not on the table.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Die {
    paint: Color,
    seat: u32,
    face: u8,
    when: Option<f64>,
}

impl Cast {
    /// The dice of the battle shown.
    fn fought(followed: &Follow, table: &Table, appearances: &Appearances) -> Option<Cast> {
        let battle = followed.battle.as_ref().filter(|_| followed.visible)?;
        let (dice, when) = followed.thrown.as_ref()?;
        let row = |(s, faces): (usize, &Vec<u8>)| {
            let seat = battle.sides.get(s).map_or(0, |side| side.seat);
            let of_seat = table.info.seats.iter().find(|d| d.seat == seat);
            let paint = of_seat
                .and_then(|d| {
                    let paints = appearances.seat_paints(&table.info.id, d);
                    paints.into_iter().next()
                })
                .or_else(|| paint_of_nobody(appearances, table, battle, seat))
                .unwrap_or_else(|| look::seat_paint("", seat));
            let die = |(i, &face): (usize, &u8)| Die {
                paint,
                seat,
                face,
                when: Some(when + i as f64 * STAGGER),
            };
            faces.iter().enumerate().map(die).collect()
        };
        Some(Cast {
            at: vec![battle.area.clone()],
            rows: dice.iter().enumerate().map(row).collect(),
            of: For::Battle,
        })
    }

    /// The dice of the stages shown: one row, laid either side of the middle as a battle's two. Each
    /// stage's are in the color of whose they are, and lie where they fell as the next are thrown.
    fn staged(show: Option<&Show>, table: &Table, appearances: &Appearances) -> Option<Cast> {
        let (staged, show) = (table.staged()?, show?);
        let (last, thrown) = staged.dice()?;
        show.thrown(last)?;
        let mut row = Vec::new();
        for (i, stage) in staged.row() {
            let paint = appearances.seat_paint(&table.info.id, &stage.color, 0);
            let since = (i <= last).then(|| show.thrown(i).unwrap_or(f64::NEG_INFINITY));
            row.extend(stage.dice.iter().enumerate().map(|(n, &face)| Die {
                paint,
                seat: 0,
                face,
                when: since.map(|at| at + n as f64 * STAGGER),
            }));
        }
        let right = row.split_off(row.len().div_ceil(2));
        let scourged = scourge::cast(&table.state.state)
            .is_some_and(|c| last == 0 && thrown.at.contains(&c.at));
        Some(Cast {
            at: thrown.at.clone(),
            rows: vec![row, right],
            of: if scourged { For::Scourge } else { For::Stage },
        })
    }
}

/// How large a die thrown is, against the distance between neighbouring positions: a little
/// smaller than a figure's base is wide. One that is all there is to see is larger, and so are
/// those in the middle of several positions, against how far apart those are.
const DIE_WIDE: f32 = 0.16;
const DIE_ALONE: f32 = 0.24;
/// The least one is, against a real one; and one an area is scourged with, which is drawn larger on its stage.
const DIE_LEAST: f32 = 0.6;
const DIE_SCOURGES: f32 = 0.9;
const DIE_AMONG: f32 = 0.05;
/// How far round a globe over the board (`globe.rs`) dice thrown on it may lie from its top, against its radius:
/// where they are read from above it.
const ON_GLOBE: f32 = 0.95;

/// How the dice of a battle are laid, as a block round its own middle line (x 0, z 0 the middle
/// of its first row): the first side's to the left, the second's to the right, the rows' dice
/// `apart` from one another. Each row reads from left to right in the order its dice were rolled,
/// as the card lists them; a side with more than `most` has them in several rows, one before the
/// other.
pub fn landings(counts: &[usize], apart: f32, most: usize) -> Vec<Vec<Vec2>> {
    let most = most.max(1);
    counts
        .iter()
        .enumerate()
        .map(|(side, &n)| {
            let toward = if side == 0 { -1.0 } else { 1.0 };
            (0..n)
                .map(|i| {
                    let (row, place) = (i / most, i % most);
                    let long = most.min(n - row * most);
                    // Each row starts a die's width out from the middle and goes outwards: the
                    // left one ends at the middle.
                    let out = if side == 0 { long - 1 - place } else { place };
                    Vec2::new(toward * apart * (0.75 + out as f32), row as f32 * apart)
                })
                .collect()
        })
        .collect()
}

/// Where the dice of a battle at `centre` (x, z) lie, side by side, each a cube `side` along:
/// in front of what stands there (`standing`, the boxes of the pieces on the table), clear of
/// it, no nearer than `from` and no further than `most` from the middle; **all of them within
/// `bounds`**, where the board has any (a picture sunk in its slab has walls round it): a side's
/// dice in more rows where one would be too long, the block moved along where the battle is
/// close to a side, and behind what stands there where the near edge leaves no room in front.
/// Where nothing is clear of everything, the place that covers the least.
pub fn arrange(
    centre: Vec2,
    counts: &[usize],
    (side, apart): (f32, f32),
    (from, most): (f32, f32),
    bounds: Option<Rect>,
    standing: &[Rect],
) -> Vec<Vec<Vec2>> {
    // A die lies turned a little: this far from its middle there is nothing of it.
    let half = side * 0.75;
    let room = bounds.map(|b| b.inflate(-half)).filter(|b| !b.is_empty());
    // As many in a row as both sides' rows and the gap between them leave room for.
    let row = room.map_or(usize::MAX, |r| {
        ((r.width() / 2.0 / apart + 0.25).floor() as usize).max(1)
    });
    let block = landings(counts, apart, row);
    let all: Vec<Vec2> = block.concat();
    let Some(first) = all.first() else {
        return block;
    };
    let reach = all
        .iter()
        .fold(Rect::from_corners(*first, *first), |r, p| r.union_point(*p));
    // Kept within the bounds, as near as can be to where it was wanted.
    let within = |at: Vec2| match room {
        Some(r) => {
            let (lo, hi) = (r.min - reach.min, r.max - reach.max);
            at.max(lo).min(hi.max(lo))
        }
        None => at,
    };
    let covers = |at: Vec2| Rect {
        min: at + reach.min - half,
        max: at + reach.max + half,
    };
    let gap = side * 0.2;
    // In front of what stands there and of each thing beyond it, then behind them.
    let ahead = std::iter::once(from).chain(
        standing
            .iter()
            .map(|b| b.max.y - centre.y - reach.min.y + half + gap),
    );
    let behind = standing
        .iter()
        .map(|b| b.min.y - centre.y - reach.max.y - half - gap)
        .chain(std::iter::once(-from - reach.max.y));
    let sorted = |places: Vec<f32>| {
        let mut places = places;
        places.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        places
    };
    let mut places = sorted(ahead.filter(|a| (from..=most).contains(a)).collect());
    places.push(most);
    if room.is_some() {
        places.extend(sorted(
            behind.filter(|a| (-most..0.0).contains(a)).collect(),
        ));
    }
    let covered = |at: Vec2| -> f32 {
        let here = covers(at);
        standing
            .iter()
            .map(|b| b.intersect(here))
            .filter(|b| !b.is_empty())
            .map(|b| b.width() * b.height())
            .sum()
    };
    let mut best: Option<(f32, Vec2)> = None;
    for place in places {
        let at = within(centre + Vec2::Y * place);
        let covered = covered(at);
        if best.is_none_or(|(least, _)| covered < least) {
            best = Some((covered, at));
        }
        if covered == 0.0 {
            break;
        }
    }
    let at = best.map_or(centre, |(_, at)| at);
    block
        .into_iter()
        .map(|side| side.into_iter().map(|p| at + p).collect())
        .collect()
}

/// How high the ground is under a die that lies at `at` (x, z), a cube `side` along: on a map whose areas
/// have heights of their own, the highest there is under any of it, for it may lie on another area than the
/// one it was thrown for; on any other board, and over the map on one of its areas that is a globe
/// (`globe.rs`), the highest of the places it was thrown for.
fn ground(
    at: Vec2,
    side: f32,
    map: Option<&Zooms>,
    heights: &Heights,
    thrown_for: &[String],
) -> f32 {
    let hangs = |map: &Zooms| {
        map.globe
            .as_ref()
            .is_some_and(|g| *thrown_for == [&*g.cell])
    };
    match map {
        Some(map) if map.map.contains(at) && !hangs(map) => map.raised.beneath(at, side * 0.6),
        _ => (thrown_for.iter().map(|id| heights.of(id))).fold(0.0, f32::max),
    }
}

/// A number from 0 to 1, the same for the same seed.
fn scatter(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A piece on a board: where it stands, by its position and by its place, the box a click finds it on, and what
/// it is on.
pub type Stander = (
    &'static PieceAt,
    &'static Transform,
    &'static SimplifiedMesh,
    &'static ChildOf,
);

/// Where the pieces of the board at `root` stand (x, z), by the boxes a click finds them on: none until there
/// are any and each has its box. Only those that something at `here` could stand in the way of, since what is on a
/// globe over the board (`globe.rs`) is over it all.
pub fn standing(
    root: Entity,
    pieces: &Query<Stander>,
    meshes: &Assets<Mesh>,
    (here, globe): (&str, Option<&Hung>),
) -> Option<Vec<Rect>> {
    let hangs = |cell: &str| globe.is_some_and(|g| g.cell == cell);
    let all: Option<Vec<Option<Rect>>> = pieces
        .iter()
        .filter(|(.., parent)| parent.parent() == root)
        .map(|(piece, at, hit, _)| {
            let aabb = meshes.get(&hit.0)?.get_aabb()?;
            let half = Vec3::from(aabb.half_extents) * at.scale;
            let wide = half.x.max(half.z);
            let middle = at.translation + at.rotation * (Vec3::from(aabb.center) * at.scale);
            let covers = Rect::from_center_half_size(middle.xz(), Vec2::splat(wide));
            Some((hangs(&piece.cell) == hangs(here)).then_some(covers))
        })
        .collect();
    let all = all.filter(|all| !all.is_empty())?;
    Some(all.into_iter().flatten().collect())
}

#[allow(clippy::too_many_arguments)]
fn dice(
    mut commands: Commands,
    followed: Res<Follow>,
    watching: Res<WatchStatus>,
    appearances: Res<Appearances>,
    roots: Query<(Entity, &Footing, &Heights, Option<&Zooms>)>,
    pieces: Query<Stander>,
    scenes: Query<&crate::sea::Rising>,
    (server, show): (Res<AssetServer>, Option<Res<Show>>),
    mut drawn: ResMut<Drawn>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let board = roots.single().ok();
    let wanted = (|| {
        let (root, footing, heights, map) = board?;
        let table = watching.table.as_ref()?;
        let cast = Cast::fought(&followed, table, &appearances)
            .or_else(|| Cast::staged(show.as_deref(), table, &appearances))?;
        Some((root, footing, heights, map, cast))
    })();
    let key = wanted
        .as_ref()
        .map(|(root, .., cast)| (*root, cast.clone()));
    if drawn.key == key {
        return;
    }
    // Those an area is scourged with lie there until the scene is over, or the next move cuts it short.
    let of = drawn.key.as_ref().map(|(_, cast)| cast.of);
    let stay = of == Some(For::Scourge) && scenes.iter().any(scourge::burns);
    if key.is_none() && board.is_some() && stay {
        return;
    }
    // Where the board's pieces stand, once they are laid: the dice keep clear of them, so they
    // wait for that.
    let standing = (wanted.as_ref()).and_then(|(root, .., map, cast)| {
        let here = cast.at.first().map_or("", String::as_str);
        let globe = map.and_then(|m| m.globe.as_ref());
        standing(*root, &pieces, &meshes, (here, globe))
    });
    if wanted.is_some() && standing.is_none() {
        return;
    }
    for thing in drawn.things.drain(..) {
        commands.entity(thing).despawn();
    }
    drawn.key = key;
    let (Some((root, footing, heights, map, cast)), Some(table)) =
        (wanted, watching.table.as_ref())
    else {
        return;
    };
    let game_look = appearances.for_game(&table.info.id);
    let layout = Layout::of(&table.info.board, game_look);
    let places: Vec<Vec3> = (cast.at.iter())
        .filter_map(|id| layout.centres.get(id).copied())
        .collect();
    if places.is_empty() {
        return;
    }
    let centre = places.iter().sum::<Vec3>() / places.len() as f32;
    let far = places
        .iter()
        .map(|p| p.distance(centre))
        .fold(0.0, f32::max);
    let globe = (map.and_then(|m| m.globe.as_ref())).filter(|g| cast.at == [&*g.cell]);
    let least = match cast.of {
        For::Scourge if globe.is_none() => DIE_SCOURGES,
        _ => DIE_LEAST,
    };
    let side_len = (footing.pitch * cast.of.wide())
        .clamp(props::DIE_SIDE * least, props::DIE_SIDE * 2.5)
        .max(far * 2.0 * DIE_AMONG);
    let scale = side_len / props::DIE_SIDE;
    let counts: Vec<usize> = cast.rows.iter().map(Vec::len).collect();
    // Ahead of what stands there: most of the way to the edge of the room a picture board's
    // area has round where its pieces stand, or most of a pitch on any other board.
    let room = game_look
        .and_then(|l| l.board.areas())
        .and_then(|areas| {
            let room = areas.at.get(cast.at.first()?)?.room?;
            Some(room * areas.size[0] / areas.canvas[0])
        })
        .filter(|r| r.is_finite() && *r > 0.0);
    let reach = room.map_or(footing.pitch * 0.8, |r| (r * 0.65).max(footing.pitch * 0.8));
    // Clear of what stands there (a crowd fills its room), and of anything else on the table
    // they would land on: just in front of it, and no further than twice that from the middle;
    // within the picture, for one sunk in its slab has the slab round it. On a globe over the board, about the
    // top of that, and clear of what stands there alone.
    let bounds = match globe {
        Some(globe) => Some(Rect::from_center_half_size(
            centre.xz(),
            Vec2::splat(globe.radius * ON_GLOBE),
        )),
        None => (game_look.and_then(|l| l.board.areas()))
            .map(|areas| Rect::from_center_size(Vec2::ZERO, Vec2::from(areas.size)))
            .filter(|picture| picture.contains(centre.xz())),
    };
    let rows = arrange(
        centre.xz(),
        &counts,
        (side_len, side_len * 1.5),
        (side_len, reach * 2.0),
        bounds,
        &standing.unwrap_or_default(),
    );
    let pips_dark = materials.add(ink(&server, true));
    let pips_light = materials.add(ink(&server, false));
    // A blank die where the look pictures the sides, each picture in either ink.
    let pictured: Vec<(u8, &str)> = (game_look.and_then(|l| l.battle.as_ref()))
        .filter(|_| cast.of.is_pictured())
        .into_iter()
        .flat_map(BattleLook::picture_numbers)
        .collect();
    let model = if pictured.is_empty() {
        props::DIE
    } else {
        props::DIE_BLANK
    };
    let side_mesh = meshes.add(side_mesh());
    let mut sides = |dark: bool| -> Vec<(Transform, Handle<StandardMaterial>)> {
        pictured
            .iter()
            .filter_map(|&(number, file)| {
                let at = props::die_picture(number)?;
                Some((at, materials.add(picture(&server, file, dark))))
            })
            .collect()
    };
    let sides_dark = sides(true);
    let sides_light = sides(false);
    let mut bodies: Vec<(Color, Handle<StandardMaterial>)> = Vec::new();
    for (s, (dice, spots)) in cast.rows.iter().zip(&rows).enumerate() {
        for (i, (die, &to)) in dice.iter().zip(spots).enumerate() {
            let &Die {
                paint,
                seat,
                face,
                when: Some(start),
            } = die
            else {
                continue;
            };
            let body = match bodies.iter().find(|(of, _)| *of == paint) {
                Some((_, body)) => body.clone(),
                None => {
                    let mut body = look::die().build(&server);
                    body.base_color = paint;
                    let body = materials.add(body);
                    bodies.push((paint, body.clone()));
                    body
                }
            };
            let dark = paint.luminance() > 0.35;
            let pips = if dark { &pips_dark } else { &pips_light };
            let pictures = if dark { &sides_dark } else { &sides_light };
            let seed = (s as u32) * 31 + i as u32 + face as u32 * 7;
            let under = ground(to, side_len, map, heights, &cast.at);
            let to = to.extend(footing.surface + under + side_len / 2.0).xzy();
            let out = if s == 0 { -1.0 } else { 1.0 };
            let from = to + Vec3::new(out * side_len * 4.0, side_len * 9.0, side_len * 5.0);
            let lies =
                Quat::from_rotation_y((scatter(seed) - 0.5) * 0.9) * props::die_showing(face);
            let axis = Vec3::new(scatter(seed + 1) - 0.5, 0.3, scatter(seed + 2) - 0.5)
                .normalize_or(Vec3::X);
            let whole = props::spawn(
                &mut commands,
                &server,
                model,
                &[("body", body), ("pips", pips.clone())],
                Transform::from_translation(to)
                    .with_rotation(lies)
                    .with_scale(Vec3::splat(scale)),
            );
            commands.entity(whole).insert((
                Name::new(format!("Die {face} of seat {seat}")),
                Thrown {
                    from,
                    to,
                    lies,
                    axis,
                    at: start,
                },
                RestsOn(under),
                ChildOf(root),
            ));
            if cast.of == For::Battle {
                commands.entity(whole).insert(assign::Rolled {
                    side: s,
                    nth: i,
                    size: scale,
                });
            }
            for (at, material) in pictures {
                commands.spawn((
                    Mesh3d(side_mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    *at,
                    NotShadowCaster,
                    Pickable::IGNORE,
                    ChildOf(whole),
                ));
            }
            drawn.things.push(whole);
        }
    }
}

/// The pips, or the ink of the pictures on a die's sides where the look gives them: dark on a
/// light die and light on a dark one.
fn ink(server: &AssetServer, dark: bool) -> StandardMaterial {
    if dark {
        look::pips().build(server)
    } else {
        StandardMaterial {
            base_color: Color::srgb(0.95, 0.94, 0.9),
            perceptual_roughness: 0.5,
            ..default()
        }
    }
}

/// A picture on a die's side (`BattleLook::pictures`), in its ink.
fn picture(server: &AssetServer, file: &str, dark: bool) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(textures::load(server, file)),
        alpha_mode: AlphaMode::Blend,
        ..ink(server, dark)
    }
}

/// The flat square a picture of a side is drawn on (`props::die_picture`).
fn side_mesh() -> Mesh {
    Plane3d::default()
        .mesh()
        .size(props::DIE_FLAT, props::DIE_FLAT)
        .build()
}

/// Puts a warm die (`warm.rs`) in the scene once a look pictures its battle's dice's sides: the
/// blank die and a picture on it, so its pipelines are compiled, and its picture read, before
/// the first battle's dice are thrown, which would else land blank, or with no body round
/// their pictures, for the frames that takes.
fn warm_dice(
    mut commands: Commands,
    server: Res<AssetServer>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    appearances: Res<Appearances>,
    warm: Query<&Warm>,
) {
    if warm::has(&warm, Warm::Dice) {
        return;
    }
    let Some(file) = appearances
        .0
        .iter()
        .filter_map(|a| a.battle.as_ref())
        .find_map(|b| b.picture_numbers().next())
        .map(|(_, file)| file)
    else {
        return;
    };
    let whole = warm::whole(&mut commands, Warm::Dice);
    let body = materials.add(look::die().build(&server));
    let die = props::spawn(
        &mut commands,
        &server,
        props::DIE_BLANK,
        &[("body", body)],
        Transform::default(),
    );
    commands.entity(die).insert(ChildOf(whole));
    let side = meshes.add(side_mesh());
    for dark in [true, false] {
        commands.spawn((
            Mesh3d(side.clone()),
            MeshMaterial3d(materials.add(picture(&server, file, dark))),
            props::die_picture(1).unwrap_or_default(),
            NotShadowCaster,
            Pickable::IGNORE,
            ChildOf(die),
        ));
    }
}

/// Where a die thrown `t` seconds ago is and how it lies: falling and tumbling, slower and
/// slower, onto its place, with a small bounce; at rest after [`THROW`].
fn flight(thrown: &Thrown, t: f64) -> (Vec3, Quat) {
    let p = (t / THROW).clamp(0.0, 1.0) as f32;
    if p >= 1.0 {
        return (thrown.to, thrown.lies);
    }
    let ease = 1.0 - (1.0 - p).powi(3);
    let mut at = thrown.from.lerp(thrown.to, ease);
    // It falls, lands at seven tenths, hops once and lands again.
    let drop = thrown.from.y - thrown.to.y;
    at.y = if p < 0.7 {
        thrown.to.y + drop * (1.0 - (p / 0.7).powi(2))
    } else {
        let q = (p - 0.7) / 0.3;
        thrown.to.y + drop * 0.08 * (q * PI).sin()
    };
    let spin = TAU * 2.5 * (1.0 - p).powi(2);
    (at, Quat::from_axis_angle(thrown.axis, spin) * thrown.lies)
}

/// When a die thrown first touches the table, in seconds after it was (`flight`).
const LANDS: f64 = 0.7 * THROW;

/// Whether a die thrown at `at` lands between `before` and `now`: once, as it first touches the
/// table. One laid at rest (thrown at minus infinity) never does.
fn lands(at: f64, before: f64, now: f64) -> bool {
    let t = at + LANDS;
    before < t && t <= now
}

/// A die as it is thrown and lies, and whether what it shows is given out.
type Tumbling = (
    &'static Thrown,
    &'static mut Transform,
    Option<&'static assign::Rolled>,
    Has<assign::Spent>,
);

/// One that no pointer and no hand has hold of.
type LetBe = (Without<Held>, Without<InHand>);

/// How fast a die that was picked up goes back to where it lies, and one that is given out goes off the table.
const GOES_BACK: f32 = 14.0;

fn tumble(time: Res<Time>, mut dice: Query<Tumbling, LetBe>, mut cues: MessageWriter<Cue>) {
    let now = time.elapsed_secs_f64();
    let before = now - time.delta_secs_f64();
    let part = 1.0 - (-GOES_BACK * time.delta_secs()).exp();
    for (thrown, mut transform, rolled, spent) in &mut dice {
        if lands(thrown.at, before, now) {
            cues.write(Cue::Roll);
        }
        if let Some(rolled) = rolled {
            // Given out it shrinks away where it was put down, and is as large as ever once it is back.
            let wanted = if spent { 0.0 } else { rolled.size };
            let size = transform.scale.x + (wanted - transform.scale.x) * part;
            let there = (size - wanted).abs() < rolled.size * 0.01;
            let size = if there { wanted } else { size }.max(rolled.size * 1e-3);
            if transform.scale.x != size {
                transform.scale = Vec3::splat(size);
            }
            if spent {
                continue;
            }
        }
        let (mut at, mut lies) = flight(thrown, now - thrown.at);
        let off = transform.translation.distance(at);
        if now - thrown.at >= THROW && off > 1e-4 {
            // Let go of somewhere else: it goes back.
            at = transform.translation.lerp(at, part);
            lies = transform.rotation.slerp(lies, part);
        }
        if transform.translation != at || transform.rotation != lies {
            transform.translation = at;
            transform.rotation = lies;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;

    /// A look that pictures its dice's sides has a warm die in the scene, once, with a picture
    /// on it in each ink; a look that does not, none.
    /// The card's strip runs from the game's panel to the window's edge, and short of a column
    /// the room says covers the right.
    #[test]
    fn the_cards_strip_keeps_out_from_under_a_status_board() {
        let plain = strip_edges(crate::camera::Room::default(), false);
        assert_eq!(
            plain,
            (
                game_panel::WIDTH + 2.0 * game_panel::MARGIN,
                game_panel::MARGIN
            )
        );
        let room = crate::camera::Room {
            left: game_panel::MARGIN + game_panel::WIDTH,
            right: 312.0,
        };
        assert_eq!(
            strip_edges(room, false),
            (plain.0, 312.0 + game_panel::MARGIN)
        );
        // The game's panel aside, the room reaches the window's left edge: so does the strip.
        let room = crate::camera::Room {
            left: 0.0,
            right: 312.0,
        };
        assert_eq!(
            strip_edges(room, true),
            (game_panel::MARGIN, 312.0 + game_panel::MARGIN)
        );
    }

    #[test]
    fn a_die_with_pictures_is_warmed_once() {
        let made_up = |pictures: &str| {
            crate::appearance::Appearance::parse(&format!(
                r#"games = ["g"]
                [battle]
                view = "fight"
                title = "Fight at {{}}"
                parts = [["throw", "Throw"]]
                roll = "throw"
                {pictures}"#
            ))
            .unwrap()
        };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(Appearances(vec![made_up("")]))
            .add_systems(Update, warm_dice);
        app.update();
        let mut wholes = app.world_mut().query::<&Warm>();
        assert_eq!(wholes.iter(app.world()).count(), 0);

        app.insert_resource(Appearances(vec![made_up(
            r#"pictures = { 6 = "textures/stamp/square_albedo.png" }"#,
        )]));
        app.update();
        app.update();
        let found: Vec<&Warm> = wholes.iter(app.world()).collect();
        assert_eq!(found, [&Warm::Dice]);
        let world = app.world_mut();
        let mut parts = world.query::<&MeshMaterial3d<StandardMaterial>>();
        let materials = world.resource::<Assets<StandardMaterial>>();
        let pictured = parts
            .iter(world)
            .filter_map(|m| materials.get(&m.0))
            .filter(|m| m.base_color_texture.is_some() && m.alpha_mode == AlphaMode::Blend)
            .count();
        assert_eq!(pictured, 2, "a picture in each ink");
    }

    fn look() -> BattleLook {
        BattleLook {
            view: "fight".into(),
            title: "Fight at {}".into(),
            parts: ["before", "throw", "hits", "after", "away"]
                .map(|p| (p.to_string(), p.to_uppercase()))
                .to_vec(),
            roll: "throw".into(),
            faces: vec![(6, "Hit".into()), (4, "Graze".into())],
            results: vec![
                ("hits".into(), "Hits: {}".into()),
                ("grazes".into(), "Grazes: {}".into()),
            ],
            pictures: Default::default(),
            banner: None,
            assign: None,
            flag: None,
        }
    }

    fn ext(part: &str, resolved: bool, dice: [&[u8]; 2]) -> serde_json::Value {
        json!({"view": {"fight": {
            "area": "hill", "area_name": "The Hill", "part": part, "resolved": resolved,
            "sides": [
                {"seat": 2, "dice": dice[0], "hits": 0, "grazes": 1},
                {"seat": 1, "dice": dice[1], "hits": 1, "grazes": 0}],
            "abilities": [{"name": "Charge", "seat": 2, "current": true}]}}})
    }

    #[test]
    fn a_battle_is_read_from_the_view_through_the_look() {
        let b = read(&ext("hits", false, [&[6, 2], &[4]]), &look()).unwrap();
        assert_eq!(
            (b.area.as_str(), b.area_name.as_str()),
            ("hill", "The Hill")
        );
        assert_eq!(b.part.as_deref(), Some("hits"));
        assert_eq!(b.sides[0].seat, 2);
        assert_eq!(b.sides[0].dice, [6, 2]);
        // What each side takes, as the look says it, leaving out what it takes none of.
        assert_eq!(b.sides[0].takes, ["Grazes: 1"]);
        assert_eq!(b.sides[1].takes, ["Hits: 1"]);
        assert_eq!(
            b.abilities,
            [Ability {
                name: "Charge".into(),
                seat: 2,
                current: true
            }]
        );
        assert_eq!(b.reached(&look()), Some(2));
        // Over: past every part, whatever it says.
        let over = read(&ext("", true, [&[6, 2], &[4]]), &look()).unwrap();
        assert_eq!((over.part.clone(), over.reached(&look())), (None, Some(5)));
        // No battle in the view, or another key.
        assert!(read(&json!({"view": {}}), &look()).is_none());
        assert!(read(&json!({}), &look()).is_none());
    }

    /// The card passes the parts one at a time and the dice are thrown at the roll.
    #[test]
    fn the_parts_a_battle_went_through_in_one_move_are_lit_one_at_a_time() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 4, None, &look, 0.0, Reads::Never);
        assert!(!f.visible);
        // The battle is declared and goes straight on to the hits.
        let b = read(&ext("hits", false, [&[6, 2], &[4]]), &look).unwrap();
        f.update("R", 5, Some(b.clone()), &look, 1.0, Reads::Never);
        assert!(f.visible);
        assert_eq!(
            (f.shown, f.thrown.is_none()),
            (0, true),
            "before comes first"
        );
        f.update("R", 5, Some(b.clone()), &look, 1.5, Reads::Never);
        assert_eq!(f.shown, 0, "a moment for each");
        f.update("R", 5, Some(b.clone()), &look, 1.0 + STEP, Reads::Never);
        assert_eq!(f.shown, 1);
        // The dice are thrown as the card comes to the roll.
        assert_eq!(f.thrown, Some((vec![vec![6, 2], vec![4]], 1.0 + STEP)));
        f.update(
            "R",
            5,
            Some(b.clone()),
            &look,
            1.0 + 2.0 * STEP,
            Reads::Never,
        );
        assert_eq!(f.shown, 2);
        f.update("R", 5, Some(b.clone()), &look, 10.0, Reads::Never);
        assert_eq!(f.shown, 2, "it stops where the battle is");
        assert!(f.caught_up(&look));
        // Thrown once only.
        assert_eq!(f.thrown.as_ref().unwrap().1, 1.0 + STEP);

        // It goes on and ends: shown for the position it ended in, gone with the next move.
        let over = read(&ext("", true, [&[6, 2], &[4]]), &look).unwrap();
        f.update("R", 6, Some(over.clone()), &look, 11.0, Reads::Never);
        assert!(f.visible);
        f.update("R", 6, Some(over.clone()), &look, 30.0, Reads::Never);
        assert_eq!(f.shown, 5);
        f.update("R", 7, Some(over.clone()), &look, 31.0, Reads::Never);
        assert!(!f.visible);
        // The next battle at the same place, between the same seats, is another.
        let next = read(&ext("before", false, [&[], &[]]), &look).unwrap();
        f.update("R", 9, Some(next), &look, 40.0, Reads::Never);
        assert!(f.visible);
        assert_eq!((f.shown, f.thrown.is_none()), (0, true));
    }

    #[test]
    fn the_next_move_waits_while_the_card_and_the_dice_are_still_going() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 4, None, &look, 0.0, Reads::Never);
        assert_eq!(f.busy(&look, 0.0), 0.0, "no battle");
        // Declared, and on to the hits in one move: two parts still to light.
        let b = read(&ext("hits", false, [&[6, 2], &[4]]), &look).unwrap();
        f.update("R", 5, Some(b.clone()), &look, 1.0, Reads::Never);
        assert!((f.busy(&look, 1.0) - 2.0 * STEP).abs() < 1e-9);
        // The dice thrown as the card comes to the roll: their rest is the longer.
        f.update("R", 5, Some(b.clone()), &look, 1.0 + STEP, Reads::Never);
        let rest = THROW + STAGGER;
        assert!((f.busy(&look, 1.0 + STEP) - rest.max(STEP)).abs() < 1e-9);
        f.update("R", 5, Some(b.clone()), &look, 10.0, Reads::Never);
        assert_eq!(f.busy(&look, 10.0), 0.0, "caught up, the dice at rest");
        assert!(!f.over());
        // A frame later, still where the battle is.
        f.update("R", 5, Some(b.clone()), &look, 10.0, Reads::Never);
        let over = read(&ext("", true, [&[6, 2], &[4]]), &look).unwrap();
        f.update("R", 6, Some(over.clone()), &look, 10.0, Reads::Never);
        assert!(f.over(), "over, in the position it ended in");
        assert!(f.busy(&look, 10.0) > 0.0, "its last parts to light");
        f.update("R", 7, Some(over), &look, 31.0, Reads::Never);
        assert!(!f.over());
        assert_eq!(f.busy(&look, 31.0), 0.0, "gone with the next move");
    }

    /// A battle that waited on a choice and then went through several parts in one move passes
    /// them one at a time from when it moved on, not all at once.
    #[test]
    fn a_battle_that_goes_on_after_a_wait_passes_its_parts_one_at_a_time() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 1, None, &look, 0.0, Reads::Never);
        let waits = read(&ext("hits", false, [&[6], &[4]]), &look).unwrap();
        // Frames of a sixtieth of a second.
        for frame in 0..3600 {
            f.update(
                "R",
                2,
                Some(waits.clone()),
                &look,
                frame as f64 / 60.0,
                Reads::Never,
            );
        }
        assert_eq!(f.shown, 2);
        let over = read(&ext("", true, [&[6], &[4]]), &look).unwrap();
        f.update("R", 3, Some(over.clone()), &look, 60.0, Reads::Never);
        assert_eq!(f.shown, 2, "not yet");
        assert!(
            !f.update("R", 3, Some(over.clone()), &look, 60.5, Reads::Never),
            "nothing new to show"
        );
        assert!(f.update("R", 3, Some(over.clone()), &look, 60.0 + STEP, Reads::Never));
        assert_eq!(f.shown, 3, "one part");
        f.update("R", 3, Some(over), &look, 60.0 + 2.0 * STEP, Reads::Never);
        assert_eq!(f.shown, 4);
    }

    /// A game whose position is `ext`, at move 5.
    fn table(ext: serde_json::Value) -> Table {
        let info = json!({
            "id": "made-up", "name": "A game of fights",
            "seats": [{"seat": 1, "color": "red", "label": "Red"},
                      {"seat": 2, "color": "blue", "label": "Blue"}],
            "board": {"kind": "grid", "positions": [{"id": "hill", "x": 0, "y": 0}]}
        });
        let state = json!({
            "state": {"cells": {}, "ext": ext},
            "status": "active", "move_seq": 5, "impulse_seat": 2
        });
        let game = json!({"game_def_id": "made-up", "status": "active", "seats": []});
        Table::new(crate::net::session::Opened {
            room_code: "R".into(),
            info: serde_json::from_value(info).unwrap(),
            game: serde_json::from_value(game).unwrap(),
            state: serde_json::from_value(state).unwrap(),
            bots: vec![],
            factions: Default::default(),
        })
    }

    /// What an area is scourged with is thrown there: dice with the same sides as a battle's, that
    /// nobody gives out by hand, and that lie there until the scene is over.
    #[test]
    fn the_dice_an_area_is_scourged_with_lie_there_until_that_is_over() {
        use crate::appearance::ScourgeLook;
        use crate::scourge::{HOLDS, TAKES, Wrath};
        use crate::sea::{Element, Rising};

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<bevy::world_serialization::WorldAsset>()
            .init_resource::<WatchStatus>()
            .init_resource::<Follow>()
            .init_resource::<Drawn>()
            .init_resource::<Appearances>()
            .insert_resource(Show::throwing(0, 0.0))
            .add_systems(Update, dice);
        let box_of = Mesh::from(Cuboid::from_length(0.02));
        let box_of = app.world_mut().resource_mut::<Assets<Mesh>>().add(box_of);
        let footing = Footing {
            surface: 0.02,
            tallest: 0.0,
            pitch: 0.05,
        };
        let root = (footing, Heights::default(), Transform::default());
        let root = app.world_mut().spawn(root).id();
        let piece = PieceAt::for_test("hill", "imp", "blue");
        let body = (piece, Transform::default(), SimplifiedMesh(box_of));
        app.world_mut().spawn((body, ChildOf(root)));

        // The dice there are, and whether any is to be given out by hand.
        let there = |app: &mut App| {
            app.update();
            let mut q = (app.world_mut()).query::<(&Thrown, Option<&assign::Rolled>)>();
            let all: Vec<bool> = (q.iter(app.world())).map(|(_, by)| by.is_some()).collect();
            (all.len(), all.contains(&true))
        };
        let told = |app: &mut App, scourged: bool, staged: bool| {
            let mut view = json!({});
            if scourged {
                view["scourge"] = json!({"color": "red", "at": "hill", "dice": 3});
            }
            if staged {
                view["stages"] = json!([{"at": ["hill"], "dice": [6, 5, 2], "color": "red"}]);
            }
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            // What a table just opened shows was told before: only a move's stages are shown.
            let mut then = table(json!({}));
            let mut state = then.state.clone();
            state.move_seq += 1;
            state.state.ext = json!({ "view": view });
            then.apply(&crate::net::api::Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: default(),
                seq: 6,
                state,
            });
            watch.table = Some(then);
        };
        told(&mut app, true, true);
        assert_eq!(there(&mut app), (3, false));
        let of = |app: &App| {
            let drawn = app.world().resource::<Drawn>();
            drawn.key.as_ref().map(|(_, cast)| cast.of)
        };
        assert_eq!(of(&app), Some(For::Scourge));
        assert!(For::Scourge.is_pictured() && !For::Stage.is_pictured());

        // The table goes on to what came of it in the middle of the scene: they still lie there.
        let element = Element::Scourge(ScourgeLook::default(), Wrath::default());
        let mut scene = Rising::new("hill".into(), 0.05, 0.1, element, 6);
        scene.secs = TAKES + 0.05;
        let scene = app.world_mut().spawn(scene).id();
        told(&mut app, true, false);
        assert_eq!(there(&mut app), (3, false));
        app.world_mut().get_mut::<Rising>(scene).unwrap().secs = HOLDS + 0.01;
        assert_eq!(there(&mut app), (0, false));

        // Another move, which cuts the scene short, takes them off at once.
        app.world_mut().get_mut::<Rising>(scene).unwrap().secs = 1.0;
        told(&mut app, true, true);
        assert_eq!(there(&mut app).0, 3);
        app.world_mut().get_mut::<Rising>(scene).unwrap().cut = Some(1.0);
        told(&mut app, false, false);
        assert_eq!(there(&mut app).0, 0);

        // Any other stage's dice are that stage's alone.
        app.world_mut().get_mut::<Rising>(scene).unwrap().cut = None;
        told(&mut app, false, true);
        assert_eq!(there(&mut app), (3, false));
        assert_eq!(of(&app), Some(For::Stage));
        told(&mut app, false, false);
        assert_eq!(there(&mut app).0, 0);
    }

    /// A side of the board's own pieces is told by the view's name and painted in the view's color;
    /// a seat's side is the game's to name and paint, whatever the view says of it.
    #[test]
    fn a_side_no_seat_plays_has_the_views_name_and_color() {
        let mut fight = ext("throw", false, [&[6], &[4]]);
        let sides = &mut fight["view"]["fight"]["sides"];
        sides[1] = json!({"seat": 0, "name": "The Wolves", "color": "white", "dice": [4]});
        sides[0]["color"] = json!("white");
        let game = table(fight);
        let battle = read(&game.state.state.ext, &look()).unwrap();
        assert_eq!(battle.side(0).unwrap().name.as_deref(), Some("The Wolves"));
        let looks = Appearances::default();
        assert_eq!(
            paint_of_nobody(&looks, &game, &battle, 0),
            Some(look::seat_paint("white", 0))
        );
        assert_eq!(paint_of_nobody(&looks, &game, &battle, 2), None);
    }

    /// Once a hit is assigned in the move being built, the card is on to what the server's
    /// preview says the battle is at, and stays with it when the move is played.
    #[test]
    fn the_card_follows_the_move_being_built() {
        use crate::net::api::{Gesture, LegalSelection, Selections};
        let look = look();
        let game = table(ext("hits", false, [&[6], &[4]]));
        let mut turn = Turn::new(5);
        let hit = LegalSelection {
            notation: "hit:man".into(),
            action: "hit".into(),
            piece: Some("man".into()),
            gestures: vec![Gesture {
                kind: "piece".into(),
                value: "man".into(),
            }],
            ..Default::default()
        };
        turn.answered(Selections {
            seat: 2,
            ply: 5,
            made: vec![],
            options: vec![hit.clone()],
            complete: false,
            may_end: false,
            state: None,
        });
        // Nothing chosen: the game's own position.
        let (position, seq) = source(&game, Some(&turn));
        assert_eq!(
            (read(&position.ext, &look).unwrap().part, seq),
            (Some("hits".into()), 5)
        );
        let mut f = Follow::default();
        f.update(
            "R",
            seq,
            read(&position.ext, &look),
            &look,
            0.0,
            Reads::Never,
        );
        assert_eq!(f.shown, 2);
        // The hit assigned: the preview's battle, as the move after this one.
        turn.gesture(&hit.gestures[0]);
        let after = ext("away", false, [&[6], &[4]]);
        turn.answered(Selections {
            seat: 2,
            ply: 5,
            made: vec!["hit:man".into()],
            options: vec![],
            complete: true,
            may_end: false,
            state: Some(serde_json::from_value(json!({"cells": {}, "ext": after})).unwrap()),
        });
        let (position, seq) = source(&game, Some(&turn));
        assert_eq!(seq, 6);
        let previewed = read(&position.ext, &look);
        assert_eq!(previewed.as_ref().unwrap().part.as_deref(), Some("away"));
        f.update("R", seq, previewed.clone(), &look, 1.0, Reads::Never);
        f.update("R", seq, previewed.clone(), &look, 1.0 + STEP, Reads::Never);
        f.update(
            "R",
            seq,
            previewed.clone(),
            &look,
            1.0 + 2.0 * STEP,
            Reads::Never,
        );
        assert_eq!(
            f.shown, 4,
            "on to the part the preview is at, one at a time"
        );
        assert!(f.visible);
        // A turn for an earlier move is not read.
        let mut stale = turn.clone();
        stale.asked_at = 4;
        assert_eq!(source(&game, Some(&stale)).1, 5);
        // The move played: the game's position is the preview's, and nothing starts again.
        f.update("R", 6, previewed, &look, 5.0, Reads::Never);
        assert_eq!((f.shown, f.visible), (4, true));
    }

    /// A battle the move being built ends stays for the position it ends in, once played.
    #[test]
    fn a_battle_the_preview_ends_stays_for_the_move_it_ends_in() {
        let look = look();
        let mut f = Follow::default();
        let on = read(&ext("away", false, [&[6], &[4]]), &look);
        f.update("R", 5, on, &look, 0.0, Reads::Never);
        // Previewed over, as the move after the game's.
        let over = read(&ext("", true, [&[6], &[4]]), &look);
        f.update("R", 6, over.clone(), &look, 1.0, Reads::Never);
        assert!(f.visible);
        // Played: the game's own position is at that move.
        f.update("R", 6, over.clone(), &look, 2.0, Reads::Never);
        assert!(f.visible, "shown for the move it ended in");
        f.update("R", 7, over, &look, 3.0, Reads::Never);
        assert!(!f.visible, "gone with the next");
    }

    /// A battle over, shown to its end `rested` seconds in, as `reads` says it leaves.
    fn ended(reads: Reads) -> (Follow, Option<Battle>, f64) {
        let (look, mut f) = (look(), Follow::default());
        f.update("R", 4, None, &look, 0.0, reads);
        let over = read(&ext("", true, [&[6], &[4]]), &look);
        let mut now = 1.0;
        while f.fight(&look, now).is_none_or(|b| b.busy > 0.0) {
            now += 0.1;
            f.update("R", 5, over.clone(), &look, now, reads);
        }
        f.update("R", 5, over.clone(), &look, now, reads);
        (f, over, now)
    }

    #[test]
    fn a_battle_over_is_read_and_leaves_the_table_without_another_move() {
        let (look, reads) = (look(), Reads::After(2.0));
        let (mut f, over, now) = ended(reads);
        f.update("R", 5, over.clone(), &look, now + 1.8, reads);
        assert!(f.over() && !f.asks, "there to be read");
        assert!(f.update("R", 5, over.clone(), &look, now + 2.1, reads));
        assert!(!f.visible, "card and dice are gone");
        assert_eq!(f.fight(&look, now + 2.1), None, "nothing waits for it");
        // Nor does it come back, whatever a preview has of it.
        f.update("R", 6, None, &look, now + 3.0, Reads::Never);
        f.update("R", 5, over.clone(), &look, now + 4.0, reads);
        f.update("R", 5, over, &look, now + 9.0, reads);
        assert!(!f.visible);
    }

    #[test]
    fn a_battle_over_waits_for_the_player_where_they_confirm() {
        let (look, reads) = (look(), Reads::Asked);
        let (mut f, over, now) = ended(reads);
        f.update("R", 5, over.clone(), &look, now + 500.0, reads);
        assert!(f.over() && f.asks, "however long it takes");
        f.confirm();
        assert!(f.update("R", 5, over.clone(), &look, now + 500.1, reads));
        assert!(!f.visible && !f.asks);
        // Turned off meanwhile, it goes as any other.
        let (mut f, over, now) = ended(reads);
        f.update("R", 5, over, &look, now + 5.0, Reads::After(2.0));
        assert!(!f.visible && !f.asks);
    }

    #[test]
    fn a_battle_over_only_in_a_preview_taken_back_goes_on() {
        let (look, mut f) = (look(), Follow::default());
        let on = read(&ext("away", false, [&[6], &[4]]), &look);
        let over = read(&ext("", true, [&[6], &[4]]), &look);
        let reads = Reads::After(2.0);
        f.update("R", 5, on.clone(), &look, 0.0, reads);
        f.update("R", 6, over, &look, 1.0, Reads::Never);
        f.update("R", 6, f.battle.clone(), &look, 60.0, Reads::Never);
        assert!(f.visible && !f.asks, "the player may take their time");
        f.update("R", 5, on.clone(), &look, 61.0, reads);
        f.update("R", 8, on, &look, 62.0, reads);
        assert!(f.visible, "still on some moves later");
    }

    #[test]
    fn a_battle_before_another_is_confirmed_on_its_own() {
        let (look, mut f) = (look(), Follow::default());
        let both = two(
            ext("", true, [&[6], &[4]]),
            ext("away", false, [&[5], &[1]]),
        );
        let both = read(&both, &look);
        f.update("R", 4, None, &look, 0.0, Reads::Asked);
        for tenth in 0..200 {
            let now = 1.0 + f64::from(tenth) / 10.0;
            f.update("R", 5, both.clone(), &look, now, Reads::Asked);
        }
        assert!(f.asks && f.over(), "the first is still there");
        f.confirm();
        f.update("R", 5, both, &look, 22.0, Reads::Asked);
        assert!(f.visible && !f.over() && !f.asks, "the second, still on");
    }

    #[test]
    fn a_battle_seen_first_as_a_game_opens_is_shown_where_it_is_if_it_is_on() {
        let look = look();
        let mut f = Follow::default();
        let b = read(&ext("after", false, [&[6], &[1]]), &look).unwrap();
        f.update("R", 12, Some(b), &look, 0.0, Reads::Never);
        assert!(f.visible);
        // Its beginning was not seen, so it is not heard.
        assert_eq!(f.begun, None);
        assert_eq!(f.shown, 3);
        assert_eq!(f.thrown, Some((vec![vec![6], vec![1]], f64::NEG_INFINITY)));
        // One over before it was opened is not shown.
        let mut g = Follow::default();
        let over = read(&ext("", true, [&[6], &[1]]), &look).unwrap();
        g.update("Q", 12, Some(over), &look, 0.0, Reads::Never);
        assert!(!g.visible);
    }

    #[test]
    fn a_battle_fought_whole_in_one_move_is_shown_from_its_start() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 3, None, &look, 0.0, Reads::Never);
        let over = read(&ext("", true, [&[6, 6], &[2]]), &look).unwrap();
        f.update("R", 4, Some(over.clone()), &look, 1.0, Reads::Never);
        assert!(f.visible);
        assert_eq!(f.begun, Some(1.0));
        assert_eq!(f.shown, 0);
        f.update("R", 4, Some(over.clone()), &look, 1.0 + STEP, Reads::Never);
        assert!(f.thrown.is_some());
        assert_eq!(f.begun, Some(1.0));
        // The same battle again, as the view keeps it, is not another.
        f.update("R", 4, Some(over), &look, 1.0 + 2.0 * STEP, Reads::Never);
        assert_eq!(f.shown, 2);
    }

    /// `ext`'s battle as one that came about by "Ambush", and as the one fought before another.
    fn two(first: serde_json::Value, mut second: serde_json::Value) -> serde_json::Value {
        let mut first = first["view"]["fight"].clone();
        first["by"] = json!("Ambush");
        second["view"]["fight"]["earlier"] = first;
        second
    }

    /// A battle of the same seats in the same place is another one than one that came about
    /// otherwise, over or not, and the card says what it came about by.
    #[test]
    fn a_battle_that_came_about_by_an_ability_is_another_and_says_so() {
        let look = look();
        let mut by = ext("away", false, [&[5], &[2]]);
        by["view"]["fight"]["by"] = json!(" Ambush ");
        let ambush = read(&by, &look).unwrap();
        assert_eq!(ambush.title(&look), "Fight at The Hill by Ambush");
        let mut f = Follow::default();
        f.update("R", 4, None, &look, 0.0, Reads::Never);
        f.update("R", 5, Some(ambush), &look, 1.0, Reads::Never);
        for at in [10.0, 20.0] {
            f.update("R", 5, f.battle.clone(), &look, at, Reads::Never);
        }
        assert_eq!(f.shown, 4);
        let plain = read(&ext("hits", false, [&[1], &[6]]), &look).unwrap();
        assert_eq!(plain.title(&look), "Fight at The Hill");
        f.update("R", 6, Some(plain), &look, 21.0, Reads::Never);
        assert_eq!((f.shown, f.thrown.is_none()), (0, true), "from its start");
        // Blank words are none.
        by["view"]["fight"]["by"] = json!(" ");
        assert_eq!(read(&by, &look).unwrap().by, None);
    }

    /// Two battles decided in one move: the first is shown from its start to its end and lies
    /// there to be read, then the second is; the next move waits for both, and takes them away.
    #[test]
    fn a_battle_fought_before_another_is_shown_to_its_end_first() {
        let look = look();
        // The second was declared and waits; then the first is fought, and both are over.
        let declared = read(&ext("before", false, [&[], &[]]), &look).unwrap();
        let both = two(ext("", true, [&[5], &[2]]), ext("", true, [&[1, 4], &[6]]));
        let both = read(&both, &look).unwrap();
        let mut f = Follow::default();
        f.update("R", 4, None, &look, 0.0, Reads::Never);
        f.update("R", 5, Some(declared), &look, 1.0, Reads::Never);
        assert!(f.visible);
        let mut at = 2.0;
        f.update("R", 6, Some(both.clone()), &look, at, Reads::Never);
        let shows = |f: &Follow| f.battle.as_ref().unwrap().by.clone();
        assert_eq!((shows(&f).as_deref(), f.shown), (Some("Ambush"), 0));
        let mut seen = Vec::new();
        let mut begun = None;
        while at < 30.0 {
            at += 0.1;
            let held = f.busy(&look, at);
            f.update("R", 6, Some(both.clone()), &look, at, Reads::Never);
            if let Some((dice, _)) = &f.thrown
                && seen.last() != Some(dice)
            {
                seen.push(dice.clone());
            }
            if shows(&f).is_none() && begun.is_none() {
                begun = Some(at);
                assert!(held > 0.0, "the next move still waited");
                assert_eq!((f.shown, f.thrown.is_none()), (0, true), "from its start");
                assert_eq!(seen, [vec![vec![5], vec![2]]], "the first had its dice");
            }
        }
        // Five parts, then a moment to read it.
        let begun = begun.expect("the second is shown");
        assert!(
            (begun - (2.0 + 5.0 * STEP + OVER_READ)).abs() < 0.31,
            "{begun}"
        );
        assert_eq!(seen, [vec![vec![5], vec![2]], vec![vec![1, 4], vec![6]]]);
        assert!(f.over() && f.busy(&look, at) == 0.0);
        f.update("R", 7, Some(both), &look, at + 1.0, Reads::Never);
        assert!(!f.visible, "gone with the next move");
    }

    /// A move made while the first is still shown ends it there: the second is shown if it goes
    /// on, and not if it was over too.
    #[test]
    fn a_move_made_meanwhile_goes_on_to_the_battle_after() {
        let look = look();
        let first = || ext("", true, [&[5], &[2]]);
        for (second, visible) in [
            (ext("hits", false, [&[1], &[6]]), true),
            (ext("", true, [&[1], &[6]]), false),
        ] {
            let both = read(&two(first(), second), &look).unwrap();
            let mut f = Follow::default();
            f.update("R", 4, None, &look, 0.0, Reads::Never);
            f.update("R", 5, Some(both.clone()), &look, 1.0, Reads::Never);
            assert_eq!(
                f.battle.as_ref().unwrap().by.as_deref(),
                Some("Ambush"),
                "the first comes first"
            );
            f.update("R", 6, Some(both.clone()), &look, 1.5, Reads::Never);
            assert_eq!(f.battle.as_ref(), Some(&both), "on to the second");
            assert_eq!(f.visible, visible);
        }
        // A game opened then shows the second at once, where it is.
        let both = read(&two(first(), ext("hits", false, [&[1], &[6]])), &look).unwrap();
        let mut f = Follow::default();
        f.update("R", 5, Some(both.clone()), &look, 1.0, Reads::Never);
        f.update("R", 5, Some(both.clone()), &look, 1.1, Reads::Never);
        assert_eq!((f.battle.as_ref(), f.shown), (Some(&both), 2));
    }

    #[test]
    fn dice_rolled_again_are_thrown_again() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 1, None, &look, 0.0, Reads::Never);
        let first = read(&ext("throw", false, [&[1, 2], &[3]]), &look).unwrap();
        f.update("R", 2, Some(first), &look, 0.0, Reads::Never);
        f.update("R", 2, f.battle.clone(), &look, STEP, Reads::Never);
        assert_eq!(f.thrown.as_ref().unwrap().1, STEP);
        let again = read(&ext("throw", false, [&[6, 2], &[3]]), &look).unwrap();
        f.update("R", 3, Some(again), &look, 5.0, Reads::Never);
        assert_eq!(f.thrown, Some((vec![vec![6, 2], vec![3]], 5.0)));
    }

    #[test]
    fn how_the_dice_fell_is_told_large_once_they_lie_still_and_for_a_moment() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 1, None, &look, 0.0, Reads::Never);
        let thrown = read(&ext("throw", false, [&[1, 2], &[3]]), &look).unwrap();
        f.update("R", 2, Some(thrown), &look, 0.0, Reads::Never);
        f.update("R", 2, f.battle.clone(), &look, STEP, Reads::Never);
        let still = STEP + THROW + STAGGER;
        assert!(!f.told(still - 0.01), "while they tumble the board is seen");
        assert!(f.told(still) && f.told(still + fight::READ - 0.01));
        assert!(!f.told(still + fight::READ));
        // One a game was opened in the middle of has its dice lying there.
        let mut f = Follow::default();
        let lain = read(&ext("hits", false, [&[6], &[4]]), &look).unwrap();
        f.update("R", 9, Some(lain), &look, 50.0, Reads::Never);
        assert!(f.visible && !f.told(50.5));
    }

    #[test]
    fn each_sides_dice_land_in_a_row_of_its_own_either_side_of_the_middle() {
        let rows = landings(&[2, 1], 1.0, usize::MAX);
        assert!(rows.concat().iter().all(|p| p.y == 0.0), "one row each");
        assert_eq!(rows[0].len(), 2);
        assert!(rows[0].iter().all(|p| p.x < 0.0));
        assert!(rows[1].iter().all(|p| p.x > 0.0));
        // Each row in the order rolled, from left to right.
        assert!(rows[0][0].x < rows[0][1].x);
        let rows = landings(&[1, 3], 1.0, usize::MAX);
        assert!(rows[1][0].x < rows[1][1].x && rows[1][1].x < rows[1][2].x);
        // Too many for a row: in rows, never two in one place.
        let rows = landings(&[7, 3], 1.0, 3);
        assert_eq!(rows[0][6], Vec2::new(-0.75, 2.0), "the last, by the middle");
        let all: Vec<Vec2> = rows.concat();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.distance(*b) >= 1.0);
            }
        }
    }

    /// A die lies on the area it lands on, not at the height of the one its battle is in.
    #[test]
    fn a_die_lies_on_the_ground_where_it_lands() {
        let square = |x: f32| {
            let r = Rect::from_center_half_size(Vec2::new(x, 0.0), Vec2::splat(0.05));
            let (a, b) = (Vec2::new(r.max.x, r.min.y), Vec2::new(r.min.x, r.max.y));
            vec![vec![r.min, a, r.max, b]]
        };
        let map = Zooms {
            map: Rect::from_center_half_size(Vec2::ZERO, Vec2::new(0.2, 0.1)),
            raised: crate::map_zoom::Raised::new([
                ("low".to_string(), square(-0.05), 0.004),
                ("high".to_string(), square(0.05), 0.013),
            ]),
            ..default()
        };
        let all = [("low".to_string(), 0.004), ("high".to_string(), 0.013)];
        let heights = Heights::from(HashMap::from(all));
        let under = |x: f32, map: Option<&Zooms>, of: &str| {
            ground(Vec2::new(x, 0.0), 0.01, map, &heights, &[of.to_string()])
        };
        assert_eq!(under(-0.05, Some(&map), "low"), 0.004);
        assert_eq!(under(0.05, Some(&map), "low"), 0.013, "not sunk in it");
        assert_eq!(under(-0.05, Some(&map), "high"), 0.004, "nor over it");
        assert_eq!(under(-0.003, Some(&map), "low"), 0.013, "across the edge");
        // Off the map, or on a board that has none, the place it was thrown for says.
        assert_eq!(under(0.3, Some(&map), "low"), 0.004);
        assert_eq!(under(0.05, None, "low"), 0.004);
        // And on an area that is a globe over the map, not what of that is under it.
        let map = Zooms {
            globe: Some(Hung {
                cell: "round".into(),
                flat: Vec3::new(0.05, 0.52, 0.0),
                middle: Vec3::new(0.05, 0.15, 0.0),
                radius: 0.05,
            }),
            ..map
        };
        let heights = Heights::from(HashMap::from([("round".to_string(), 0.52)]));
        let on = ground(
            Vec2::new(0.05, 0.0),
            0.01,
            Some(&map),
            &heights,
            &["round".to_string()],
        );
        assert_eq!(on, 0.52);
    }

    /// The most a die laid at any of `rows` reaches: a cube of 1, turned as it may lie.
    fn reach(rows: &[Vec<Vec2>]) -> Rect {
        let all = rows.concat();
        all.iter()
            .fold(Rect::from_corners(all[0], all[0]), |r, p| r.union_point(*p))
            .inflate(0.7)
    }

    fn holds(outer: Rect, inner: Rect) -> bool {
        outer.contains(inner.min) && outer.contains(inner.max)
    }

    #[test]
    fn the_dice_land_just_in_front_of_what_stands_there_and_never_far() {
        let laid = |centre, standing: &[Rect]| {
            arrange(centre, &[1, 1], (1.0, 1.5), (1.0, 10.0), None, standing)[0][0].y
        };
        // Nothing there: where they start.
        assert_eq!(laid(Vec2::ZERO, &[]), 1.0);
        // A crowd in the middle reaching 3 towards the near edge: just past it.
        let crowd = Rect::new(-1.0, -2.0, 1.0, 3.0);
        let ahead = laid(Vec2::ZERO, &[crowd]);
        assert!(ahead > 3.5 && ahead < 4.5, "{ahead}");
        // Past what stands in front of it too, but not what stands beside the rows.
        let beside = Rect::new(5.0, 3.0, 6.0, 8.0);
        let before = Rect::new(-0.5, 3.6, 0.5, 4.0);
        let ahead = laid(Vec2::ZERO, &[crowd, beside, before]);
        assert!(ahead > 4.5 && ahead < 5.5, "{ahead}");
        // Never further than the most, clear or not.
        assert!(laid(Vec2::ZERO, &[Rect::new(-9.0, 0.0, 9.0, 20.0)]) <= 10.0);
        // From where the battle is, not the table's middle.
        assert_eq!(
            laid(Vec2::splat(4.0), &[crowd]),
            5.0,
            "the crowd is behind it"
        );
    }

    #[test]
    fn the_dice_stay_within_the_picture_wherever_the_battle_is() {
        let picture = Rect::new(-20.0, -10.0, 20.0, 10.0);
        let crowd = |at: Vec2| Rect::from_center_half_size(at, Vec2::splat(2.0));
        for counts in [[1, 1], [6, 2], [14, 11], [40, 0]] {
            for centre in [
                Vec2::ZERO,
                Vec2::new(-19.0, 0.0),
                Vec2::new(19.0, 9.0),
                Vec2::new(-19.0, 9.5),
                Vec2::new(0.0, -9.5),
            ] {
                let rows = arrange(
                    centre,
                    &counts,
                    (1.0, 1.5),
                    (1.0, 10.0),
                    Some(picture),
                    &[crowd(centre)],
                );
                assert_eq!([rows[0].len(), rows[1].len()], counts);
                let covered = reach(&rows);
                assert!(
                    holds(picture, covered),
                    "{counts:?} at {centre}: {covered:?}"
                );
            }
        }
        // By the near edge, where there is no room in front: behind what stands there.
        let at = Vec2::new(0.0, 7.5);
        let rows = arrange(
            at,
            &[2, 2],
            (1.0, 1.5),
            (1.0, 10.0),
            Some(picture),
            &[crowd(at)],
        );
        assert!(reach(&rows).intersect(crowd(at)).is_empty());
        assert!(rows[0][0].y < 5.5);
    }

    /// A battle over is not fought again as the player begins a move: the server's preview of
    /// one may have no battle in it, and the position it is taken back to has it again.
    #[test]
    fn a_battle_over_is_not_fought_again_as_a_move_is_built() {
        let look = look();
        let mut f = Follow::default();
        f.update("R", 3, None, &look, 0.0, Reads::Never);
        let over = read(&ext("", true, [&[6, 6], &[2]]), &look);
        for at in 1..30 {
            f.update("R", 4, over.clone(), &look, f64::from(at), Reads::Never);
        }
        assert!(f.over());
        let lay = f.thrown.clone().map(|(dice, _)| dice);
        // Something chosen, and taken back, twice.
        for at in [30.0, 31.0] {
            f.update("R", 5, None, &look, at, Reads::Never);
            assert!(!f.visible, "gone as the next move begins");
            f.update("R", 4, over.clone(), &look, at + 0.5, Reads::Never);
            assert_eq!(f.shown, look.parts.len());
            let (dice, thrown) = f.thrown.clone().unwrap();
            assert_eq!((Some(dice), thrown), (lay.clone(), f64::NEG_INFINITY));
            assert_eq!(f.busy(&look, at + 0.5), 0.0);
        }
        // A move made since: gone, whatever the previews of the next have.
        f.update("R", 6, None, &look, 40.0, Reads::Never);
        f.update("R", 5, over.clone(), &look, 41.0, Reads::Never);
        assert!(!f.visible);
        // Another battle, of the same seats in the same place, is fought from its start.
        let next = read(&ext("", true, [&[1], &[5]]), &look);
        f.update("R", 6, next, &look, 42.0, Reads::Never);
        assert!(f.visible);
        assert_eq!((f.shown, f.thrown.is_none()), (0, true));
    }

    /// A move that is whole and throws dice has no preview of its end: the card stays at the
    /// latest the server did say, never back at the game's own position, whose battle is the last
    /// one fought.
    #[test]
    fn the_card_stays_with_a_move_whose_end_the_server_does_not_say() {
        use crate::net::api::{Gesture, LegalSelection, Selections};
        let look = look();
        let game = table(ext("", true, [&[6], &[4]]));
        let choice = |action: &str| LegalSelection {
            notation: action.into(),
            action: action.into(),
            gestures: vec![Gesture {
                kind: "action".into(),
                value: action.into(),
            }],
            ..Default::default()
        };
        let mut declared = ext("before", false, [&[], &[]]);
        declared["view"]["fight"]["area"] = json!("valley");
        let after = serde_json::from_value(json!({"cells": {}, "ext": declared})).unwrap();
        let answer = |made: &[&str], offered: &[&str], state| Selections {
            seat: 2,
            ply: 5,
            made: made.iter().map(|m| m.to_string()).collect(),
            options: offered.iter().map(|o| choice(o)).collect(),
            complete: offered.is_empty(),
            may_end: false,
            state,
        };
        let mut turn = Turn::new(5);
        turn.answered(answer(&[], &["fight", "pass"], None));
        turn.gesture(&choice("fight").gestures[0]);
        turn.answered(answer(&["fight"], &["hide", "stay"], Some(after)));
        turn.gesture(&choice("hide").gestures[0]);
        let at = |turn: &Turn| {
            let (position, seq) = source(&game, Some(turn));
            (read(&position.ext, &look).unwrap().area, seq)
        };
        assert_eq!(at(&turn), ("valley".into(), 6), "while the server is asked");
        turn.answered(answer(&["fight", "hide"], &[], None));
        assert!(turn.can_send() && turn.preview().is_none());
        assert_eq!(at(&turn), ("valley".into(), 6), "whole, and not yet sent");
        turn.submit();
        assert_eq!(at(&turn), ("valley".into(), 6), "sent, and not yet played");
    }

    /// Another battle, declared in the move being built, is shown from the server's previews; the
    /// game's own position still has the last one fought, and has it again as the move is taken
    /// back, or is sent without a preview of its end. That one is not fought again.
    #[test]
    fn the_last_battle_is_not_fought_again_once_another_was_declared() {
        let (look, reads) = (look(), Reads::After(2.0));
        // Of the same seats in the same place, and of the same seats elsewhere.
        for elsewhere in [false, true] {
            let (mut f, over, now) = ended(reads);
            f.update("R", 5, over.clone(), &look, now + 2.1, reads);
            assert!(!f.visible, "read, and off the table");
            let mut declared = ext("before", false, [&[], &[]]);
            if elsewhere {
                declared["view"]["fight"]["area"] = json!("valley");
            }
            let declared = read(&declared, &look);
            for at in [10.0, 20.0] {
                let now = now + at;
                f.update("R", 6, declared.clone(), &look, now, Reads::Never);
                assert!(f.visible && !f.over(), "the one declared");
                f.update("R", 5, over.clone(), &look, now + 1.0, reads);
                assert!(!f.visible, "the last one is not back on the table");
                assert!(!f.asks);
                assert_eq!(f.fight(&look, now + 1.0), None, "nothing waits for it");
                f.update("R", 5, over.clone(), &look, now + 4.0, reads);
                assert!(!f.visible);
            }
            // The one declared is fought all the same, though it falls as the last one did.
            f.update("R", 6, declared, &look, now + 30.0, Reads::Never);
            let mut fought = over.clone().unwrap();
            fought.area = f.battle.as_ref().unwrap().area.clone();
            f.update("R", 7, Some(fought), &look, now + 31.0, reads);
            assert!(f.visible && f.over());
            assert!(f.busy(&look, now + 31.0) > 0.0, "part by part");
        }
    }

    #[test]
    fn a_die_falls_tumbling_and_comes_to_rest_showing_its_face() {
        let thrown = Thrown {
            from: Vec3::new(1.0, 2.0, 1.0),
            to: Vec3::ZERO,
            lies: props::die_showing(6),
            axis: Vec3::X,
            at: 0.0,
        };
        let (start, _) = flight(&thrown, 0.0);
        assert!(start.distance(thrown.from) < 1e-4);
        let (mid, turned) = flight(&thrown, THROW * 0.4);
        assert!(mid.y > 0.0 && mid.y < 2.0);
        assert!(turned.angle_between(thrown.lies) > 0.01, "still tumbling");
        assert_eq!(flight(&thrown, THROW), (thrown.to, thrown.lies));
        assert_eq!(flight(&thrown, 100.0), (thrown.to, thrown.lies));
        // Never below where it lands.
        for n in 0..=50 {
            let (at, _) = flight(&thrown, THROW * n as f64 / 50.0);
            assert!(at.y >= -1e-5, "{n}: {at}");
        }
    }
}
