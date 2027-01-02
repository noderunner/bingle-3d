//! Setting up a new game: which of the players' seats are this client's, who plays each of the
//! others (a built-in bot, or nobody yet, for a person to join), how the game is timed, and
//! whether it starts by itself once every seat is taken or waits in its lobby for the player's
//! start. Signed in, a seat can also be kept for a friend (Bingle's ADR 0107): the server then
//! keeps the game waiting for the player's start, and invites the friend. With a bot in every
//! seat nobody here plays: the game is one to watch.
//!
//! A game whose server has a catalogue of what its tables can be set up with has that too, from
//! the layout to who sits where (`setup_picks.rs`), with the ready-made setups and the saved ones.
//!
//! [`Form`] is the setup with no Bevy in it; [`draw`] puts it on the list panel in place of the
//! lists while it is open. What the form needs from the server ([`GameSetup`]) is read by the
//! network thread, which hands it to [`Form::prepared`].

use std::collections::{BTreeMap, BTreeSet};

use bevy::input_focus::{AutoFocus, InputFocus};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::EditableText;

use crate::appearance::Appearances;
use crate::browser::{Action, button, buttons, chip, colors, dotted_chip, line, seat_dots};
use crate::fonts::UiFonts;
use crate::net::api::{
    AreaSlot, BotInfo, GameInfo, RealTime, SaveSetupRequest, Schedule, SetupItem, SetupProfile,
};
use crate::net::session::{Problem, pick_bot};
use crate::net::{GameSettings, GameSetup, Request, RoomStart, TimeControl};
use crate::setup_picks::{Picks, is_faction};
use crate::sign_in::text_field;
use crate::test_room::RoomAct;

pub struct NewGamePlugin;

impl Plugin for NewGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (keep_typed, tell_about));
    }
}

/// The game being set up, while the form is open.
#[derive(Resource, Debug, Default)]
pub struct NewGame {
    pub form: Option<Form>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub def_id: String,
    pub name: String,
    /// The game this is a layout of, once read.
    pub family: String,
    /// The game's seats, once read.
    pub info: Option<GameInfo>,
    pub bots: Vec<BotInfo>,
    /// Why the game's seats or the bots could not be read.
    pub problem: Option<Problem>,
    /// What the table is set up with, in a game that has a catalogue of it.
    pub picks: Option<Picks>,
    pub profiles: Vec<SetupProfile>,
    /// A setup to take on once its layout is read.
    applying: Option<serde_json::Value>,
    /// The saved setup last taken on, if it is this account's: the one to delete.
    profile: Option<i64>,
    /// The form to save a setup is open.
    saving: bool,
    share: bool,
    deleting: bool,
    /// Why a setup could not be saved or deleted.
    note: Option<Problem>,
    /// This client's seat; none while a bot has it.
    pub mine: Option<u32>,
    /// More seats this client plays.
    also: BTreeSet<u32>,
    /// Open with a bot in every seat.
    watch: bool,
    /// It sets up a test room (`test_room.rs`), which nobody plays in: only the setup is chosen.
    room: bool,
    /// Who plays each seat that is not this client's: nobody, until somebody joins, unless set.
    bots_at: BTreeMap<u32, String>,
    /// Seats kept for friends, by handle; a friend has one seat at most.
    friends_at: BTreeMap<u32, String>,
    pub time: TimeControl,
    /// The minutes of a game clock, as last chosen.
    minutes: u64,
    /// Wait for this client's start, rather than start once every seat is taken.
    pub lobby: bool,
    pub invite_only: bool,
    pub real_time: bool,
    /// Minutes without a move before a warning, and before the seat may go to a bot, in a game
    /// played in real time with no time limit.
    warnings: (u64, u64),
    when: When,
    /// The friends invited to a game set up for later.
    invited: BTreeSet<String>,
    /// Between the moves of a table of bots, in milliseconds.
    delay_ms: u32,
    typed: Typed,
}

/// What is typed in the form's fields, kept so that a form drawn again shows it, and which of
/// them has the keyboard.
#[derive(Debug, Clone, Default, PartialEq)]
struct Typed {
    setup_name: String,
    times: String,
    handles: String,
    focus: Option<TypedField>,
}

/// A field of the form.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedField {
    SetupName,
    Times,
    Handles,
}

impl Typed {
    fn of(&mut self, field: TypedField) -> &mut String {
        match field {
            TypedField::SetupName => &mut self.setup_name,
            TypedField::Times => &mut self.times,
            TypedField::Handles => &mut self.handles,
        }
    }
}

/// When a game played in real time is played.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum When {
    #[default]
    Now,
    /// At the time typed.
    At,
    /// At whichever of the times typed suits those invited.
    Offered,
}

/// Who plays a seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fill {
    You,
    /// This client, besides its own seat.
    YouToo,
    /// Nobody yet: the seat waits for a person.
    Open,
    Bot(String),
    /// Kept for this friend, by handle.
    Friend(String),
}

/// What the form's buttons do, beside who plays a seat, the time and the start.
#[derive(Debug, Clone, PartialEq)]
pub enum SetupAct {
    /// A bot in every seat.
    AllBots,
    /// Another layout of the game.
    Layout {
        def_id: String,
        name: String,
    },
    Tab(String),
    Toggle(String),
    Swap {
        slot: String,
        choice: Option<String>,
    },
    /// Put a slot of something picked that lies on the board on a position, or take it off one.
    Put {
        item: String,
        slot: String,
        area: String,
    },
    Shuffle,
    /// Take on a ready-made setup, by id, or a saved one.
    Preset(String),
    Profile(i64),
    /// Open the form to save the setup, or close it.
    Saving(bool),
    Share(bool),
    Save,
    /// Ask whether to delete the saved setup, or not after all.
    Deleting(bool),
    Delete,
    InviteOnly(bool),
    RealTime(bool),
    /// The minutes before each warning.
    Warnings(u64, u64),
    When(When),
    Invite(String),
    Speed(u32),
}

/// The times a move may take that the form offers, by what they are called.
const MOVE_TIMES: &[(&str, u64)] = &[
    ("1 min", 60),
    ("5 min", 300),
    ("1 hour", 3600),
    ("1 day", 86_400),
    ("3 days", 259_200),
];

/// A game clock's times longer than minutes.
const LONG_CLOCKS: &[(&str, u64)] = &[("2 hours", 7200), ("1 day", 86_400)];

/// What a move may add to its seat's clock.
const INCREMENTS: &[(&str, u64)] = &[
    ("Nothing", 0),
    ("2 s", 2),
    ("5 s", 5),
    ("10 s", 10),
    ("30 s", 30),
    ("1 min", 60),
    ("1 hour", 3600),
    ("1 day", 86_400),
];

/// The paces of a table of bots, in milliseconds between moves.
const SPEEDS: &[(&str, u32)] = &[("Slow", 1500), ("Normal", 700), ("Fast", 250)];

/// The most minutes a clock or a warning can be set to.
const MOST_MINUTES: u64 = 60;

impl Form {
    pub fn new(def_id: &str, name: &str, watch: bool) -> Self {
        Form {
            def_id: def_id.to_string(),
            name: name.to_string(),
            family: String::new(),
            info: None,
            bots: vec![],
            problem: None,
            picks: None,
            profiles: vec![],
            applying: None,
            profile: None,
            saving: false,
            share: false,
            deleting: false,
            note: None,
            mine: Some(1),
            also: BTreeSet::new(),
            watch,
            room: false,
            bots_at: BTreeMap::new(),
            friends_at: BTreeMap::new(),
            time: TimeControl::None,
            minutes: 10,
            lobby: false,
            invite_only: false,
            real_time: false,
            warnings: (2, 5),
            when: When::Now,
            invited: BTreeSet::new(),
            delay_ms: 700,
            typed: Typed::default(),
        }
    }

    /// The form that sets up a test room of the game.
    pub fn for_test_room(def_id: &str, name: &str) -> Self {
        Form {
            room: true,
            ..Form::new(def_id, name, false)
        }
    }

    /// What the test room it sets up opens with, once its setup is chosen.
    pub fn room(&self) -> Option<RoomStart> {
        // Another layout is still being read.
        self.info.as_ref().filter(|i| i.id == self.def_id)?;
        if !self.room || self.missing().is_some() {
            return None;
        }
        Some(RoomStart {
            game_def_id: self.def_id.clone(),
            options: self.picks.as_ref().and_then(|p| p.options(true)),
            ..default()
        })
    }

    /// The game's seats and the server's bots have been read: start from the first seat, with
    /// every other one open. Another layout of the same game keeps what was set up, as far as it
    /// has the seats.
    pub fn prepared(&mut self, setup: GameSetup) {
        let GameSetup {
            info,
            family,
            bots,
            clock_minutes,
            catalog,
            profiles,
        } = setup;
        let first = info.seats.first().map_or(1, |s| s.seat);
        let all_bots = if self.info.is_some() {
            self.watching()
        } else {
            if clock_minutes > 0 {
                self.minutes = clock_minutes.min(MOST_MINUTES);
            }
            self.mine = Some(first);
            self.watch
        };
        self.picks = catalog.map(|catalog| match self.picks.take() {
            Some(mut picks) => {
                picks.relay(catalog, &info);
                picks
            }
            None => Picks::new(catalog, &info),
        });
        if let (Some(options), Some(picks)) = (self.applying.take(), self.picks.as_mut()) {
            picks.apply(&options, &info);
        }
        let here = |seat: &u32| info.seats.iter().any(|s| s.seat == *seat);
        self.bots_at.retain(|seat, _| here(seat));
        self.friends_at.retain(|seat, _| here(seat));
        self.also.retain(here);
        self.mine = self.mine.filter(here);
        self.info = Some(info);
        self.family = family;
        self.bots = bots;
        self.profiles = profiles;
        self.problem = None;
        if all_bots {
            self.seat_bots();
        } else if self.mine.is_none() {
            self.set(first, Fill::You);
        }
    }

    /// The saved setups, once one was saved or deleted, or why not.
    pub fn saved(&mut self, result: Result<Vec<SetupProfile>, Problem>) {
        match result {
            Ok(profiles) => {
                if self.saving {
                    let name = self.typed.setup_name.trim().to_lowercase();
                    self.profile = profiles
                        .iter()
                        .find(|p| p.mine && p.name.to_lowercase() == name)
                        .map(|p| p.id);
                } else {
                    self.profile = None;
                }
                self.profiles = profiles;
                self.saving = false;
                self.deleting = false;
                self.note = None;
            }
            Err(problem) => self.note = Some(problem),
        }
    }

    /// A bot in every seat that has none.
    fn seat_bots(&mut self) {
        let (Some(info), Some(bot)) = (&self.info, pick_bot(&self.bots)) else {
            return;
        };
        for seat in &info.seats {
            self.bots_at
                .entry(seat.seat)
                .or_insert_with(|| bot.to_string());
        }
        self.mine = None;
        self.also.clear();
        self.friends_at.clear();
    }

    /// Every seat is a bot's: this client only watches.
    pub fn watching(&self) -> bool {
        self.info.as_ref().is_some_and(|info| {
            info.seats
                .iter()
                .all(|s| matches!(self.fill(s.seat), Fill::Bot(_)))
        })
    }

    pub fn fill(&self, seat: u32) -> Fill {
        if Some(seat) == self.mine {
            return Fill::You;
        }
        if self.also.contains(&seat) {
            return Fill::YouToo;
        }
        if let Some(friend) = self.friends_at.get(&seat) {
            return Fill::Friend(friend.clone());
        }
        match self.bots_at.get(&seat) {
            Some(bot) => Fill::Bot(bot.clone()),
            None => Fill::Open,
        }
    }

    /// Who plays `seat` from now on. Taking another seat leaves the old one open, and keeping a
    /// seat for a friend takes them from any other. This client's only seat can be given to a
    /// bot, to watch, but not left for somebody else.
    pub fn set(&mut self, seat: u32, fill: Fill) {
        if Some(seat) == self.mine {
            match fill {
                Fill::You | Fill::YouToo => return,
                Fill::Open | Fill::Friend(_) if self.also.is_empty() => return,
                // Another of this client's seats becomes its own.
                _ => self.mine = self.also.pop_first(),
            }
        }
        self.also.remove(&seat);
        self.bots_at.remove(&seat);
        self.friends_at.remove(&seat);
        match fill {
            Fill::You => self.mine = Some(seat),
            Fill::YouToo if self.mine.is_none() => self.mine = Some(seat),
            Fill::YouToo => {
                self.also.insert(seat);
            }
            Fill::Open => {}
            Fill::Bot(bot) => {
                self.bots_at.insert(seat, bot);
            }
            Fill::Friend(handle) => {
                self.friends_at.retain(|_, h| *h != handle);
                self.friends_at.insert(seat, handle);
            }
        }
    }

    /// Some seat waits for a person to join: anybody, or a friend it is kept for.
    pub fn waits_for_people(&self) -> bool {
        self.info.as_ref().is_some_and(|info| {
            info.seats
                .iter()
                .any(|s| matches!(self.fill(s.seat), Fill::Open | Fill::Friend(_)))
        })
    }

    /// The game waits for this client's start whatever was chosen: a seat is kept for a friend
    /// (the server keeps it waiting), the players choose who they are in the lobby, or it is set
    /// up for later.
    pub fn must_wait(&self) -> bool {
        !self.friends_at.is_empty()
            || self.picks.as_ref().is_some_and(Picks::has_pool)
            || self.later()
    }

    fn later(&self) -> bool {
        self.real_time && self.when != When::Now
    }

    /// The game waits for this client's start.
    pub fn waits_for_start(&self) -> bool {
        self.lobby || self.must_wait()
    }

    /// Does what a button of the form says, and returns what to ask the server for, if anything.
    pub fn act(&mut self, act: &SetupAct) -> Option<Request> {
        match act {
            SetupAct::AllBots => self.seat_bots(),
            SetupAct::Layout { def_id, name } => {
                self.profile = None;
                return self.read_layout(def_id, name);
            }
            SetupAct::Preset(id) => {
                let preset = self.picks.as_ref()?.preset(id)?.clone();
                self.profile = None;
                return self.take_on(&preset.game_def_id, preset.options);
            }
            SetupAct::Profile(id) => {
                let saved = self.profiles.iter().find(|p| p.id == *id)?.clone();
                self.profile = saved.mine.then_some(saved.id);
                if saved.mine {
                    self.typed.setup_name = saved.name;
                    self.share = saved.shared;
                }
                return self.take_on(&saved.game_def_id, saved.options);
            }
            SetupAct::Saving(open) => {
                self.saving = *open;
                self.note = None;
                self.typed.focus = open.then_some(TypedField::SetupName);
            }
            SetupAct::Share(on) => self.share = *on,
            SetupAct::Save => {
                let options = self.picks.as_ref().filter(|p| p.complete())?;
                return Some(Request::SaveSetup {
                    family: self.family.clone(),
                    save: SaveSetupRequest {
                        name: self.typed.setup_name.trim().to_string(),
                        game_def_id: self.def_id.clone(),
                        options: options.all_options(true),
                        shared: self.share,
                    },
                });
            }
            SetupAct::Deleting(sure) => self.deleting = *sure,
            SetupAct::Delete => {
                return Some(Request::DeleteSetup {
                    family: self.family.clone(),
                    id: self.profile?,
                });
            }
            SetupAct::InviteOnly(on) => self.invite_only = *on,
            SetupAct::RealTime(on) => self.real_time = *on,
            SetupAct::Warnings(first, second) => {
                let within = |m: u64| m.clamp(1, MOST_MINUTES);
                self.warnings = (within(*first), within(*second));
            }
            SetupAct::When(when) => {
                // As the web page has it: a game weeks away stays off the lists.
                if (self.when == When::Now) != (*when == When::Now) {
                    self.invite_only = *when != When::Now;
                }
                self.when = *when;
                self.typed.focus = (*when != When::Now).then_some(TypedField::Times);
            }
            SetupAct::Invite(handle) => {
                if !self.invited.remove(handle) {
                    self.invited.insert(handle.clone());
                }
            }
            SetupAct::Speed(ms) => self.delay_ms = *ms,
            SetupAct::Tab(id) => self.picks.as_mut()?.tab.clone_from(id),
            SetupAct::Toggle(id) => self.picks.as_mut()?.toggle(id),
            SetupAct::Swap { slot, choice } => self.picks.as_mut()?.set_swap(slot, choice.clone()),
            SetupAct::Put { item, slot, area } => self.picks.as_mut()?.put(item, slot, area),
            SetupAct::Shuffle => self.picks.as_mut()?.shuffle(random_below),
        }
        None
    }

    fn read_layout(&mut self, def_id: &str, name: &str) -> Option<Request> {
        self.def_id = def_id.to_string();
        if !name.is_empty() {
            self.name = name.to_string();
        }
        Some(Request::Setup {
            game_def_id: self.def_id.clone(),
        })
    }

    fn take_on(&mut self, def_id: &str, options: serde_json::Value) -> Option<Request> {
        self.applying = Some(options);
        self.read_layout(def_id, "")
    }

    /// How the time is chosen: a clock of `seconds`, keeping what a move adds.
    fn clock(&self, seconds: u64) -> TimeControl {
        let increment = match self.time {
            TimeControl::Clock { increment, .. } => increment,
            _ => 0,
        };
        TimeControl::Clock { seconds, increment }
    }

    pub fn set_time(&mut self, time: TimeControl) {
        if let TimeControl::Clock { seconds, .. } = time
            && seconds <= MOST_MINUTES * 60
        {
            self.minutes = seconds / 60;
        }
        self.time = time;
    }

    /// What is still missing before the game can be made, in words.
    pub fn missing(&self) -> Option<&'static str> {
        if self.picks.as_ref().is_some_and(|p| !p.complete()) {
            return Some("A seat still needs a faction.");
        }
        if self.watching() || self.room {
            return None;
        }
        if self.mine.is_none() {
            return Some("Take a seat, or put a bot in every one to watch.");
        }
        if self.later() {
            let times = times(&self.typed.times);
            match times.as_deref() {
                None => return Some("Type each time as 2027-01-31 19:30."),
                Some([]) => return Some("Type a time."),
                Some([_, _, ..]) if self.when == When::At => {
                    return Some("One time only, or offer several.");
                }
                Some(_) => {}
            }
            if self.when == When::Offered && self.everyone_invited().is_empty() {
                return Some("Invite somebody to choose among the times.");
            }
        }
        None
    }

    fn everyone_invited(&self) -> Vec<String> {
        let typed = self.typed.handles.split(',');
        let typed = typed.map(|h| h.trim().trim_start_matches('@').to_string());
        let mut all: Vec<String> = self.invited.iter().cloned().collect();
        for handle in typed.filter(|h| !h.is_empty()) {
            if !all.contains(&handle) {
                all.push(handle);
            }
        }
        all
    }

    fn schedule(&self) -> Option<Schedule> {
        if !self.later() {
            return None;
        }
        let mut times = times(&self.typed.times)?;
        let mut schedule = Schedule {
            zone: iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()),
            invite: self.everyone_invited(),
            ..default()
        };
        if self.when == When::At {
            schedule.local_at = times.pop();
        } else {
            schedule.local_slots = times;
        }
        Some(schedule)
    }

    /// What to ask the server for, once the game's seats are known and nothing is missing.
    pub fn settings(&self) -> Option<GameSettings> {
        // Another layout is still being read.
        self.info.as_ref().filter(|i| i.id == self.def_id)?;
        if self.missing().is_some() {
            return None;
        }
        let watching = self.watching();
        let options = self.picks.as_ref().and_then(|p| p.options(!watching));
        if watching {
            return Some(GameSettings {
                game_def_id: self.def_id.clone(),
                bots: self.bots_at.clone(),
                options,
                delay_ms: Some(self.delay_ms),
                ..default()
            });
        }
        let limited = self.time != TimeControl::None;
        let warning = |minutes: u64| (!limited).then_some(minutes * 60);
        Some(GameSettings {
            game_def_id: self.def_id.clone(),
            seat: self.mine,
            also: self.also.iter().copied().collect(),
            bots: self.bots_at.clone(),
            time: self.time,
            lobby: self.waits_for_start(),
            reserved: self.friends_at.clone(),
            invite_only: self.invite_only,
            real_time: self.real_time.then(|| RealTime {
                first_warning_seconds: warning(self.warnings.0),
                second_warning_seconds: warning(self.warnings.1),
            }),
            schedule: self.schedule(),
            options,
            ..default()
        })
    }
}

/// The times typed, separated by commas, as the server reads them (`2027-01-31T19:30`); none if
/// one is not a time.
fn times(typed: &str) -> Option<Vec<String>> {
    typed
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            let shape: String = t
                .chars()
                .map(|c| if c.is_ascii_digit() { '0' } else { c })
                .collect();
            matches!(shape.as_str(), "0000-00-00 00:00" | "0000-00-00T00:00")
                .then(|| t.replace(' ', "T"))
        })
        .collect()
}

/// A random number less than `n`.
fn random_below(n: usize) -> usize {
    use ring::rand::SecureRandom;
    let mut bytes = [0; 8];
    if ring::rand::SystemRandom::new().fill(&mut bytes).is_err() {
        return 0;
    }
    (u64::from_le_bytes(bytes) % n.max(1) as u64) as usize
}

/// What is typed is kept in the form without drawing it again, which would take the keyboard
/// from the field.
fn keep_typed(
    focus: Res<InputFocus>,
    mut new_game: ResMut<NewGame>,
    fields: Query<(Entity, &EditableText, &TypedField)>,
) {
    if fields.is_empty() {
        return;
    }
    let Some(form) = new_game.bypass_change_detection().form.as_mut() else {
        return;
    };
    let mut focused = None;
    for (entity, text, field) in &fields {
        let typed = text.value().to_string();
        let kept = form.typed.of(*field);
        if *kept != typed {
            *kept = typed;
        }
        if focus.get() == Some(entity) {
            focused = Some(*field);
        }
    }
    form.typed.focus = focused;
}

/// What a choice is, said on the form's line ([`AboutLine`]) while the pointer is over it.
#[derive(Component)]
pub(crate) struct About(String);

#[derive(Component)]
pub(crate) struct AboutLine;

type AboutChanged = Changed<Hovered>;

fn tell_about(
    choices: Query<(&Hovered, &About), AboutChanged>,
    mut lines: Query<&mut Text, With<AboutLine>>,
) {
    let Some((_, about)) = choices.iter().find(|(h, _)| h.0) else {
        return;
    };
    for mut text in &mut lines {
        if text.0 != about.0 {
            text.0.clone_from(&about.0);
        }
    }
}

/// What an item of the catalogue is, in a few words.
fn about(item: &SetupItem) -> String {
    let words = [&item.text, &item.ability, &item.how];
    let words: Vec<&str> = words
        .into_iter()
        .map(|w| w.as_str())
        .filter(|w| !w.is_empty())
        .collect();
    format!("{}. {}", item.name, words.join(" "))
}

/// A slot of an item that lies on the board, said once where the two are called the same.
fn named(item: &SetupItem, slot: &AreaSlot) -> String {
    if slot.label.is_empty() || slot.label == item.name {
        item.name.clone()
    } else {
        format!("{}, {}", item.name, slot.label)
    }
}

/// What the form is drawn from, beside itself.
pub struct Around<'a> {
    /// The handles of the signed-in account's friends, who a seat can be kept for (none for a
    /// guest).
    pub friends: &'a [String],
    /// An account is signed in: it can save setups, and set up a game for later.
    pub account: bool,
    /// The layouts of the game, by id: what each is called in full, and among them.
    pub layouts: &'a [(String, String, String)],
    pub appearances: &'a Appearances,
    /// What makes the game stands over the form, in view however long that is, and not at its end: in a
    /// headset, where a beam scrolls it.
    pub ends_first: bool,
}

fn act(f: &UiFonts, label: &str, act: SetupAct, chosen: bool) -> impl Bundle {
    chip(f, label, Action::Setup(act), chosen)
}

fn heading(area: &mut ChildSpawnerCommands, f: &UiFonts, text: &str) {
    area.spawn(line(f.semibold(14.0), colors::TEXT, text));
}

fn field(area: &mut ChildSpawnerCommands, f: &UiFonts, form: &Form, field: TypedField) {
    let mut typed = form.typed.clone();
    let mut entity = area.spawn((field, text_field(f, typed.of(field))));
    if form.typed.focus == Some(field) {
        entity.insert(AutoFocus);
    }
}

/// The form, in place of the lists.
pub fn draw(area: &mut ChildSpawnerCommands, f: &UiFonts, form: &Form, around: &Around) {
    let name = around
        .layouts
        .iter()
        .find(|(id, ..)| *id == form.def_id)
        .map_or(&form.name, |(_, name, _)| name);
    let what = if form.room { "Test room" } else { "New game" };
    area.spawn(line(
        f.semibold(17.0),
        colors::TEXT,
        &format!("{what}: {name}"),
    ));
    if let Some(problem) = &form.problem {
        area.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
        area.spawn(buttons()).with_children(|row| {
            let (def_id, name) = (form.def_id.clone(), name.clone());
            let again = if form.room {
                Action::Room(RoomAct::SetUp { def_id, name })
            } else {
                let watch = form.watch;
                Action::NewGame {
                    def_id,
                    name,
                    watch,
                }
            };
            row.spawn(button(f, "Try again", again));
            row.spawn(button(f, "Cancel", Action::CancelNewGame));
        });
        return;
    }
    let Some(info) = &form.info else {
        area.spawn(line(f.regular(14.0), colors::MUTED, "Reading the game…"));
        area.spawn(buttons()).with_children(|row| {
            row.spawn(button(f, "Cancel", Action::CancelNewGame));
        });
        return;
    };

    // Over the setup, which has something chosen everywhere: it can be opened at once.
    if form.room {
        if let Some(missing) = form.missing() {
            area.spawn(line(f.regular(13.0), colors::WARN, missing));
        }
        area.spawn(buttons()).with_children(|row| {
            row.spawn(button(
                f,
                "Open the test room",
                Action::Room(RoomAct::Enter),
            ));
            row.spawn(button(f, "Cancel", Action::CancelNewGame));
        });
    }
    if around.ends_first && !form.room {
        draw_end(area, f, form, true);
    }
    if let Some(picks) = &form.picks {
        draw_setups(area, f, form, picks, around);
        draw_picks(area, f, form, picks, around);
    }
    if form.room {
        return;
    }
    draw_seats(area, f, form, info, around);
    if form.watching() {
        heading(area, f, "Speed");
        area.spawn(buttons()).with_children(|row| {
            for (label, ms) in SPEEDS {
                row.spawn(act(f, label, SetupAct::Speed(*ms), form.delay_ms == *ms));
            }
        });
    } else {
        draw_time(area, f, form);
        draw_real_time(area, f, form, around);
        draw_start(area, f, form);
    }
    if !around.ends_first {
        draw_end(area, f, form, false);
    }
}

/// What makes the game, and what it still lacks.
fn draw_end(area: &mut ChildSpawnerCommands, f: &UiFonts, form: &Form, stands_out: bool) {
    if let Some(missing) = form.missing() {
        area.spawn(line(f.regular(13.0), colors::WARN, missing));
    }
    let make = if form.watching() {
        "Watch the bots"
    } else {
        "Make the game"
    };
    area.spawn(buttons()).with_children(|row| {
        row.spawn(chip(f, make, Action::StartGame, stands_out));
        row.spawn(button(f, "Cancel", Action::CancelNewGame));
    });
}

/// The ready-made setups and the saved ones, and saving this one.
fn draw_setups(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    form: &Form,
    picks: &Picks,
    around: &Around,
) {
    heading(area, f, "Start from a setup");
    area.spawn(buttons()).with_children(|row| {
        for preset in &picks.catalog.presets {
            let id = preset.id.clone();
            row.spawn(act(f, &preset.name, SetupAct::Preset(id), false));
        }
        for saved in &form.profiles {
            let label = match (saved.mine, saved.shared) {
                (true, true) => format!("{} (shared)", saved.name),
                (true, false) => saved.name.clone(),
                (false, _) => format!("{} (@{})", saved.name, saved.owner),
            };
            let chosen = form.profile == Some(saved.id);
            row.spawn(act(f, &label, SetupAct::Profile(saved.id), chosen));
        }
    });
    area.spawn(buttons()).with_children(|row| {
        row.spawn(act(f, "Shuffle", SetupAct::Shuffle, false));
        if around.account && !form.saving {
            row.spawn(act(f, "Save…", SetupAct::Saving(true), false));
        }
        if form.profile.is_some() {
            if form.deleting {
                row.spawn(act(f, "Delete it", SetupAct::Delete, false));
                row.spawn(act(f, "Keep it", SetupAct::Deleting(false), false));
            } else {
                row.spawn(act(f, "Delete…", SetupAct::Deleting(true), false));
            }
        }
    });
    if form.saving {
        area.spawn(line(f.regular(13.0), colors::MUTED, "Name of this setup"));
        field(area, f, form, TypedField::SetupName);
        area.spawn(buttons()).with_children(|row| {
            let share = SetupAct::Share(!form.share);
            row.spawn(act(f, "Share with everyone", share, form.share));
            row.spawn(act(f, "Save", SetupAct::Save, false));
            row.spawn(act(f, "Don't save", SetupAct::Saving(false), false));
        });
    }
    if let Some(note) = &form.note {
        area.spawn(line(f.regular(13.0), colors::WARN, &note.message()));
    }
}

/// The catalogue's tabs, the open one's choices, and everything picked.
fn draw_picks(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    form: &Form,
    picks: &Picks,
    around: &Around,
) {
    let item_chip = |row: &mut ChildSpawnerCommands, item: &SetupItem| {
        let toggle = Action::Setup(SetupAct::Toggle(item.id.clone()));
        let dot = (!item.color.is_empty())
            .then(|| around.appearances.seat_paint(&form.def_id, &item.color, 1));
        row.spawn((
            dotted_chip(f, &item.name, toggle, picks.picked(item), dot),
            About(about(item)),
        ));
    };
    area.spawn(buttons()).with_children(|row| {
        row.spawn(act(
            f,
            "Maps",
            SetupAct::Tab(String::new()),
            picks.tab.is_empty(),
        ));
        for tab in &picks.catalog.tabs {
            let label = format!("{}{}", tab.label, picks.tally(&tab.id));
            let open = SetupAct::Tab(tab.id.clone());
            row.spawn(act(f, &label, open, picks.tab == tab.id));
        }
    });
    let block = area
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                row_gap: px(6),
                padding: UiRect::all(px(10)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(colors::FIELD),
        ))
        .id();
    area.commands_mut().entity(block).with_children(|block| {
        if let Some(tab) = picks.catalog.tabs.iter().find(|t| t.id == picks.tab) {
            let mut groups: Vec<(&str, Vec<&SetupItem>)> = Vec::new();
            for item in tab.items.iter().filter(|i| picks.offers(i)) {
                match groups.iter_mut().find(|(g, _)| *g == item.group) {
                    Some((_, items)) => items.push(item),
                    None => groups.push((&item.group, vec![item])),
                }
            }
            for (group, items) in groups {
                if !group.is_empty() {
                    block.spawn(line(f.regular(12.0), colors::MUTED, group));
                }
                block.spawn(buttons()).with_children(|row| {
                    for item in items {
                        item_chip(row, item);
                    }
                });
            }
            if tab.items.iter().any(is_faction) {
                block.spawn(line(
                    f.regular(12.0),
                    colors::MUTED,
                    "Pick more than there are seats, and the players choose among them in the lobby.",
                ));
            }
        } else {
            block.spawn(buttons()).with_children(|row| {
                for (id, name, label) in around.layouts {
                    let layout = SetupAct::Layout {
                        def_id: id.clone(),
                        name: name.clone(),
                    };
                    row.spawn(act(f, label, layout, *id == form.def_id));
                }
            });
        }
        // Of one height, so that what is under the pointer stays there as the words change.
        block
            .spawn(Node {
                height: px(68),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|about| {
                about.spawn((AboutLine, line(f.regular(13.0), colors::MUTED, "")));
            });
    });

    heading(area, f, "Picked");
    area.spawn(buttons()).with_children(|row| {
        for item in picks.all_picked() {
            item_chip(row, item);
        }
    });
    let (picked, recommended) = picks.budget();
    if picked > recommended {
        area.spawn(line(
            f.regular(13.0),
            colors::WARN,
            &format!("{picked} extra cards picked: more than the {recommended} recommended here."),
        ));
    }
    for item in picks.laid() {
        for slot in &item.slots {
            let most = match slot.max {
                0 | 1 => String::new(),
                most => format!(" (up to {most})"),
            };
            heading(area, f, &format!("{}: where{most}", named(item, slot)));
            area.spawn(buttons()).with_children(|row| {
                for (id, name, on) in picks.choices(item, &slot.id) {
                    let put = SetupAct::Put {
                        item: item.id.clone(),
                        slot: slot.id.clone(),
                        area: id.to_string(),
                    };
                    row.spawn(act(f, name, put, on));
                }
            });
        }
    }
    let Some(swaps) = &picks.catalog.swaps else {
        return;
    };
    for slot in picks.slots() {
        heading(area, f, &format!("In place of {}", slot.label));
        let now = picks.swap(&slot.id);
        area.spawn(buttons()).with_children(|row| {
            let swap = |choice: Option<String>| SetupAct::Swap {
                slot: slot.id.clone(),
                choice,
            };
            row.spawn((
                act(
                    f,
                    &format!("Keep {}", slot.label),
                    swap(None),
                    now.is_none(),
                ),
                About(slot.text.clone()),
            ));
            for choice in &swaps.choices {
                if picks.swapped_elsewhere(&slot.id, &choice.id) {
                    continue;
                }
                let label = if choice.id == slot.recommended {
                    format!("{} (recommended)", choice.label)
                } else {
                    choice.label.clone()
                };
                let on = now == Some(choice.id.as_str());
                row.spawn((
                    act(f, &label, swap(Some(choice.id.clone())), on),
                    About(format!("{}. {}", choice.label, choice.text)),
                ));
            }
        });
    }
}

fn draw_seats(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    form: &Form,
    info: &GameInfo,
    around: &Around,
) {
    if info.seats.len() > 1 && !form.bots.is_empty() {
        heading(area, f, "Seats");
        area.spawn(buttons()).with_children(|row| {
            row.spawn(act(
                f,
                "All bots, to watch",
                SetupAct::AllBots,
                form.watching(),
            ));
        });
    }
    for (i, seat) in info.seats.iter().enumerate() {
        let filled = form.fill(seat.seat);
        let sits = form.picks.as_ref().map(|p| p.seated(i));
        let (label, paints) = match sits {
            Some(Some(item)) => (
                item.name.as_str(),
                vec![
                    around
                        .appearances
                        .seat_paint(&form.def_id, &item.color, seat.seat),
                ],
            ),
            Some(None) => ("Choose a faction", vec![]),
            None => (
                seat.label.as_str(),
                around.appearances.seat_paints(&form.def_id, seat),
            ),
        };
        area.spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            margin: UiRect::top(px(4)),
            ..default()
        })
        .with_children(|block| {
            block
                .spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(seat_dots(paints, 12.0));
                    row.spawn(line(f.semibold(14.0), colors::TEXT, label));
                });
            block.spawn(buttons()).with_children(|row| {
                let mut offer = |label: &str, fill: Fill| {
                    let chosen = filled == fill;
                    row.spawn(chip(
                        f,
                        label,
                        Action::SetSeat {
                            seat: seat.seat,
                            fill,
                        },
                        chosen,
                    ));
                };
                offer("You", Fill::You);
                if form.mine.is_some_and(|mine| mine != seat.seat) {
                    offer("You too", Fill::YouToo);
                }
                offer("A person", Fill::Open);
                for bot in &form.bots {
                    offer(&bot.label, Fill::Bot(bot.id.clone()));
                }
                for friend in around.friends {
                    offer(&format!("@{friend}"), Fill::Friend(friend.clone()));
                }
            });
        });
    }
}

fn draw_time(area: &mut ChildSpawnerCommands, f: &UiFonts, form: &Form) {
    fn time(f: &UiFonts, form: &Form, label: &str, time: TimeControl) -> impl Bundle {
        chip(f, label, Action::SetTime(time), form.time == time)
    }
    heading(area, f, "Time for a move");
    area.spawn(buttons()).with_children(|row| {
        let none = !matches!(form.time, TimeControl::PerMove { .. });
        let unlimited = if none { form.time } else { TimeControl::None };
        row.spawn(chip(f, "No limit", Action::SetTime(unlimited), none));
        for (label, seconds) in MOVE_TIMES {
            row.spawn(time(
                f,
                form,
                label,
                TimeControl::PerMove { seconds: *seconds },
            ));
        }
    });
    heading(area, f, "Game clock, each player");
    area.spawn(buttons()).with_children(|row| {
        let clock = matches!(form.time, TimeControl::Clock { .. });
        let unclocked = if clock { TimeControl::None } else { form.time };
        row.spawn(chip(f, "No clock", Action::SetTime(unclocked), !clock));
        let minutes = form.clock(form.minutes * 60);
        row.spawn(time(f, form, &format!("{} min", form.minutes), minutes));
        if form.time == minutes {
            for step in [-5, -1, 1, 5] {
                let to = form.minutes.saturating_add_signed(step);
                let to = form.clock(to.clamp(1, MOST_MINUTES) * 60);
                row.spawn(chip(f, &format!("{step:+}"), Action::SetTime(to), false));
            }
        }
        for (label, seconds) in LONG_CLOCKS {
            row.spawn(time(f, form, label, form.clock(*seconds)));
        }
    });
    if let TimeControl::Clock { seconds, .. } = form.time {
        heading(area, f, "Added with every move");
        area.spawn(buttons()).with_children(|row| {
            for (label, increment) in INCREMENTS {
                row.spawn(time(
                    f,
                    form,
                    label,
                    TimeControl::Clock {
                        seconds,
                        increment: *increment,
                    },
                ));
            }
        });
    }
}

fn draw_real_time(area: &mut ChildSpawnerCommands, f: &UiFonts, form: &Form, around: &Around) {
    heading(area, f, "Real time");
    area.spawn(buttons()).with_children(|row| {
        let on = form.real_time;
        row.spawn(act(f, "Off", SetupAct::RealTime(false), !on));
        row.spawn(act(f, "On", SetupAct::RealTime(true), on));
    });
    if !form.real_time {
        return;
    }
    if form.time == TimeControl::None {
        let (first, second) = form.warnings;
        let mut minutes = |words: &str, now: u64, to: &dyn Fn(u64) -> SetupAct| {
            let words = format!("{words} {now} min without a move");
            area.spawn(buttons()).with_children(|row| {
                row.spawn(line(f.regular(13.0), colors::MUTED, &words));
                row.spawn(act(f, "\u{2212}", to(now.saturating_sub(1)), false));
                row.spawn(act(f, "+", to(now + 1), false));
            });
        };
        minutes("Warn after", first, &|m| SetupAct::Warnings(m, second));
        minutes("Offer the seat to a bot after", second, &|m| {
            SetupAct::Warnings(first, m)
        });
    }
    if !around.account {
        return;
    }
    heading(area, f, "When");
    area.spawn(buttons()).with_children(|row| {
        for (label, when) in [
            ("Now", When::Now),
            ("At a time", When::At),
            ("Offer several times", When::Offered),
        ] {
            row.spawn(act(f, label, SetupAct::When(when), form.when == when));
        }
    });
    if form.when == When::Now {
        return;
    }
    let ask = if form.when == When::At {
        "Your time, as 2027-01-31 19:30"
    } else {
        "Your times, as 2027-01-31 19:30, 2027-02-01 20:00"
    };
    area.spawn(line(f.regular(13.0), colors::MUTED, ask));
    field(area, f, form, TypedField::Times);
    area.spawn(line(
        f.regular(13.0),
        colors::MUTED,
        "Invite, by username (ana, bob)",
    ));
    area.spawn(buttons()).with_children(|row| {
        for friend in around.friends {
            let invited = form.invited.contains(friend);
            let invite = SetupAct::Invite(friend.clone());
            row.spawn(act(f, &format!("@{friend}"), invite, invited));
        }
    });
    field(area, f, form, TypedField::Handles);
}

fn draw_start(area: &mut ChildSpawnerCommands, f: &UiFonts, form: &Form) {
    heading(area, f, "Who can find it");
    area.spawn(buttons()).with_children(|row| {
        let invited = form.invite_only;
        row.spawn(act(f, "Anybody", SetupAct::InviteOnly(false), !invited));
        row.spawn(act(
            f,
            "Only who is invited",
            SetupAct::InviteOnly(true),
            invited,
        ));
    });
    heading(area, f, "Start");
    area.spawn(buttons()).with_children(|row| {
        if !form.must_wait() {
            row.spawn(chip(
                f,
                "When every seat is taken",
                Action::SetLobby(false),
                !form.lobby,
            ));
        }
        row.spawn(chip(
            f,
            "When I say",
            Action::SetLobby(true),
            form.waits_for_start(),
        ));
    });

    if !form.friends_at.is_empty() {
        area.spawn(line(
            f.regular(13.0),
            colors::MUTED,
            "A seat kept for a friend: they are invited, and the game waits for your Start.",
        ));
    }
    let starts = match (form.waits_for_people(), form.waits_for_start()) {
        (true, false) => {
            "The seats for a person wait for somebody to join; the game starts once every seat \
             is taken. The room code to send them is shown when the game is made."
        }
        (true, true) => {
            "The seats for a person wait for somebody to join. The game waits for your Start; \
             until then seats can be changed, and bots put in them."
        }
        (false, false) => "The game starts at once.",
        (false, true) => "The game waits for your Start; until then seats can be changed.",
    };
    area.spawn(line(f.regular(13.0), colors::MUTED, starts));
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_seat_kept_for_a_friend_takes_them_from_any_other_and_makes_the_game_wait() {
        let mut form = form();
        form.set(2, Fill::Friend("bob".into()));
        assert_eq!(form.fill(2), Fill::Friend("bob".into()));
        assert!(form.waits_for_people(), "for the friend");
        assert!(form.must_wait() && form.waits_for_start() && !form.lobby);

        form.set(3, Fill::Friend("bob".into()));
        assert_eq!(form.fill(2), Fill::Open, "a friend has one seat");
        form.set(2, Fill::Bot("mcts".into()));
        form.set(1, Fill::Friend("cy".into()));
        assert_eq!(form.fill(1), Fill::You, "not this client's own seat");
        let settings = form.settings().unwrap();
        assert_eq!(settings.reserved, BTreeMap::from([(3, "bob".to_string())]));
        assert_eq!(settings.bots, BTreeMap::from([(2, "mcts".to_string())]));
        assert!(settings.lobby);

        form.set(3, Fill::You);
        assert!(!form.must_wait(), "taking the friend's seat lets it go");
        assert_eq!(form.fill(3), Fill::You);
    }

    use super::*;
    use crate::net::api::SeatDef;
    use crate::setup_picks::tests::{catalog, info};
    use serde_json::json;

    fn form() -> Form {
        let seat = |seat: u32, color: &str| SeatDef {
            seat,
            color: color.into(),
            label: color.into(),
            colors: vec![],
        };
        let mut form = Form::new("hex-7", "Hex (7×7)", false);
        assert_eq!(
            form.settings(),
            None,
            "nothing to make before the seats are known"
        );
        form.prepared(GameSetup {
            info: GameInfo {
                id: "hex-7".into(),
                name: "Hex (7×7)".into(),
                seats: vec![seat(1, "red"), seat(2, "blue"), seat(3, "green")],
                ..default()
            },
            family: "hex".into(),
            bots: vec![BotInfo {
                id: "mcts".into(),
                label: "MCTS".into(),
            }],
            ..default()
        });
        form
    }

    #[test]
    fn a_new_game_starts_in_the_first_seat_with_the_others_waiting_for_people() {
        let form = form();
        assert_eq!(form.fill(1), Fill::You);
        assert_eq!(form.fill(2), Fill::Open);
        assert!(form.waits_for_people());
        assert_eq!(
            form.settings(),
            Some(GameSettings {
                game_def_id: "hex-7".into(),
                seat: Some(1),
                ..default()
            })
        );
    }

    #[test]
    fn a_test_room_is_set_up_by_its_setup_alone() {
        let info = info("g", &["Red", "Blue"]);
        let mut form = Form::for_test_room("g", "A game");
        assert_eq!(form.room(), None, "not before it is read");
        form.prepared(GameSetup {
            info,
            catalog: Some(catalog()),
            ..default()
        });
        // Nobody has to sit anywhere, but a seat may still need its faction.
        form.mine = None;
        let wants = form.missing().is_some();
        assert_eq!(wants, !form.picks.as_ref().unwrap().complete());
        if let Some(picks) = &mut form.picks {
            picks.shuffle(|_| 0);
        }
        let start = form.room().expect("it can be opened");
        assert_eq!(start.game_def_id, "g");
        assert_eq!(start.options, form.picks.as_ref().unwrap().options(true));
        assert!(start.position.is_none());
        // Another layout is chosen, and still to be read.
        form.def_id = "g-2".into();
        assert_eq!(form.room(), None);
        // A form for a game opens none.
        assert_eq!(Form::new("g", "A game", false).room(), None);
    }

    #[test]
    fn bots_fill_seats_and_moving_seats_leaves_the_old_one_open() {
        let mut form = form();
        form.set(1, Fill::Open);
        assert_eq!(
            form.fill(1),
            Fill::You,
            "this client's seat keeps it until it moves"
        );
        form.set(2, Fill::You);
        assert_eq!(form.fill(1), Fill::Open);
        form.set(1, Fill::Bot("mcts".into()));
        form.set(3, Fill::Bot("mcts".into()));
        assert!(!form.waits_for_people());
        form.set(3, Fill::You);
        assert_eq!(form.fill(2), Fill::Open);
        form.time = TimeControl::Clock {
            seconds: 300,
            increment: 3,
        };
        form.lobby = true;
        let settings = form.settings().unwrap();
        assert!(settings.lobby);
        assert!(settings.reserved.is_empty());
        assert_eq!(settings.seat, Some(3));
        assert_eq!(settings.bots, BTreeMap::from([(1, "mcts".to_string())]));
        assert_eq!(
            settings.time,
            TimeControl::Clock {
                seconds: 300,
                increment: 3
            }
        );
    }

    fn houses(id: &str, labels: &[&str]) -> GameSetup {
        GameSetup {
            info: info(id, labels),
            family: "houses".into(),
            bots: vec![BotInfo {
                id: "mcts".into(),
                label: "MCTS".into(),
            }],
            catalog: Some(catalog()),
            ..default()
        }
    }

    #[test]
    fn a_table_of_bots_has_no_seat_of_this_clients_and_stays_one_on_a_larger_layout() {
        let mut form = Form::new("houses", "Houses", true);
        form.prepared(houses("houses", &["Owl", "Elk", "Cat"]));
        assert!(form.watching() && form.missing().is_none());
        form.act(&SetupAct::Toggle("bee".into()));
        form.act(&SetupAct::Toggle("fog".into()));
        form.act(&SetupAct::Speed(250));
        let settings = form.settings().unwrap();
        assert_eq!(settings.seat, None);
        assert_eq!(settings.bots.len(), 3);
        assert_eq!(settings.delay_ms, Some(250));
        assert_eq!(
            settings.options,
            Some(json!({"factions": ["owl", "elk", "cat"], "fog": true})),
            "with no pool, as nobody is there to choose"
        );

        let asked = form.act(&SetupAct::Layout {
            def_id: "houses-4".into(),
            name: "Houses (4)".into(),
        });
        assert_eq!(
            asked,
            Some(Request::Setup {
                game_def_id: "houses-4".into()
            })
        );
        assert_eq!(form.settings(), None, "until the layout is read");
        form.prepared(houses("houses-4", &["Owl", "Elk", "Cat", "Bee"]));
        assert!(form.watching());
        assert_eq!(form.settings().unwrap().bots.len(), 4);

        form.set(2, Fill::Open);
        assert!(form.missing().is_some(), "nobody here has a seat");
        form.set(4, Fill::You);
        let settings = form.settings().unwrap();
        assert_eq!((settings.seat, settings.delay_ms), (Some(4), None));
        form.act(&SetupAct::AllBots);
        assert!(form.watching());
    }

    #[test]
    fn a_ready_made_setup_is_taken_on_once_its_layout_is_read() {
        let mut form = Form::new("houses", "Houses", false);
        form.prepared(houses("houses", &["Owl", "Elk", "Cat"]));
        form.act(&SetupAct::Toggle("wyrm".into()));
        assert!(form.act(&SetupAct::Preset("big".into())).is_some());
        assert_eq!(form.def_id, "houses-4");
        form.prepared(houses("houses-4", &["Owl", "Elk", "Cat", "Bee"]));
        assert_eq!(form.settings().unwrap().options, None, "as it comes");
        form.act(&SetupAct::Toggle("elk".into()));
        assert_eq!(form.settings(), None, "a seat with nobody to be");
    }

    #[test]
    fn a_player_may_have_several_seats_and_giving_up_the_first_keeps_the_next() {
        let mut form = form();
        form.set(3, Fill::YouToo);
        assert_eq!(form.settings().unwrap().also, [3]);
        form.set(1, Fill::Bot("mcts".into()));
        assert_eq!(form.fill(3), Fill::You);
        form.set(2, Fill::Bot("mcts".into()));
        form.set(3, Fill::Bot("mcts".into()));
        assert!(form.watching());
    }

    #[test]
    fn a_game_for_later_needs_its_times_and_who_is_asked() {
        let mut form = form();
        form.act(&SetupAct::When(When::Offered));
        assert!(
            form.settings().unwrap().schedule.is_none(),
            "real time only"
        );
        form.act(&SetupAct::RealTime(true));
        assert_eq!(form.settings(), None);
        form.typed.times = "2027-01-31 19:30, tomorrow".into();
        assert_eq!(form.settings(), None);
        form.typed.times = "2027-01-31 19:30, 2027-02-01T20:00".into();
        form.typed.handles = "@ana, bob,".into();
        form.act(&SetupAct::Invite("bob".into()));
        let settings = form.settings().unwrap();
        assert!(settings.lobby && settings.invite_only);
        let schedule = settings.schedule.unwrap();
        assert_eq!(
            schedule.local_slots,
            ["2027-01-31T19:30", "2027-02-01T20:00"]
        );
        assert_eq!(schedule.invite, ["bob", "ana"]);
        assert_eq!(
            settings.real_time.unwrap().second_warning_seconds,
            Some(300)
        );
        form.act(&SetupAct::When(When::At));
        assert_eq!(form.settings(), None, "one time only");
    }

    #[test]
    fn a_saved_setup_is_this_accounts_to_delete() {
        let mut form = Form::new("houses", "Houses", false);
        form.prepared(houses("houses", &["Owl", "Elk", "Cat"]));
        form.act(&SetupAct::Saving(true));
        form.typed.setup_name = " Ours ".into();
        let Some(Request::SaveSetup { family, save }) = form.act(&SetupAct::Save) else {
            panic!("nothing to save")
        };
        assert_eq!((family.as_str(), save.name.as_str()), ("houses", "Ours"));
        form.saved(Ok(vec![SetupProfile {
            id: 7,
            name: "ours".into(),
            mine: true,
            ..default()
        }]));
        assert_eq!(
            form.act(&SetupAct::Delete),
            Some(Request::DeleteSetup {
                family: "houses".into(),
                id: 7
            })
        );
        form.saved(Ok(vec![]));
        assert_eq!(form.act(&SetupAct::Delete), None);
    }
}
