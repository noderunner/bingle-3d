//! The sounds playing a seat makes: a piece picked up, a piece set down where it goes (or one
//! placed), the move sent, and the game won or lost; and the game's big moments, whoever plays
//! them: a piece taken off the board, a battle's dice landing, a piece rising out of a portal.
//! Every game makes the same by default ([`Cue::default_file`]); a game's appearance may give
//! any of them another (`[sounds]`). What only one game has makes a sound only if its look gives
//! one ([`Own`]: a badge's piece put on the board, or taken off it). Nothing here names a game.
//!
//! Most cues are read from the turn as it changes ([`cues`], with no Bevy in it), and a piece
//! taken off from the position as a move is shown ([`taken`]), or one its captor keeps
//! ([`captured`]); a piece carried to where it goes sounds when it touches the board (`hand.rs`
//! says so), a die as it lands (`battle.rs`) and a piece as it starts up out of a portal
//! (`board.rs`). With `--no-audio-devices` the plugin plays nothing, and Bevy's own audio is not
//! added, so no speaker is opened; what would be heard is still said in the log
//! (`RUST_LOG=bingle_3d::sounds=debug`), for a run that nobody listens to.

use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;

use crate::appearance::{Appearances, CaptivesLook, Gather, SoundLook};
use crate::assets;
use crate::net::WatchStatus;
use crate::play::{Stage, Turn};
use crate::table::{Table, Tick};

/// Something the player did that may make a sound.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cue {
    /// A piece picked up.
    Lift,
    /// A piece set down where it goes, or one placed.
    Put,
    /// The move sent.
    Play,
    /// The game over, this client's seat having won.
    Win,
    /// The game over, this client's seat having lost.
    Lose,
    /// A piece captured, set down where its captor keeps what it took (a tray beside the
    /// board), or kept as a light round its captor's emblem ([`captured`]): several may follow
    /// one another, so it is softer still.
    Capture,
    /// The pointer come onto something that may be chosen (an icon of the action panel): soft.
    Point,
    /// Something chosen that is not a piece (an icon of the action panel).
    Choose,
    /// A die thrown landing (a battle's, `battle.rs`): several land together, so each is soft.
    Roll,
    /// A piece starting up out of a portal (a look's `rises`, `board.rs`).
    Rise,
    /// A piece taken off the board by a move shown, where no tray keeps it ([`taken`]).
    Taken,
    /// A battle beginning (`battle.rs`), in a game whose look has a sound for it.
    Fight,
    /// A piece gone from one position to another, in a game whose look has a sound for it: another seat's as
    /// it sets out (`travel.rs`), or the player's own, on a board where nothing else sounds as it is ([`Moment`]).
    Move,
}

/// A sound of the look's own, by its file: of something that is no moment every game has (a
/// badge's piece put on the board or taken off it, `[badges] sounds`; a piece rising out of a
/// sea, its look's `sea`).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Own(pub String);

/// A sound of the look's own (`Own`), by its file, that is to die away wherever it is: what it
/// goes with has been cut short.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Hush(pub String);

/// A sound of the look's own being played: its file, and once it is hushed, how long since.
#[derive(Component, Debug, Clone, PartialEq)]
struct Playing {
    file: String,
    hushed: Option<f32>,
}

/// How long a sound hushed takes to die away.
const HUSH: f32 = 0.9;

impl Cue {
    const ALL: [Cue; 13] = [
        Cue::Lift,
        Cue::Put,
        Cue::Play,
        Cue::Win,
        Cue::Lose,
        Cue::Capture,
        Cue::Roll,
        Cue::Rise,
        Cue::Taken,
        Cue::Fight,
        Cue::Move,
        Cue::Point,
        Cue::Choose,
    ];

    /// The sound every game makes for it, unless its look gives another: synthesised by
    /// `assets-src/sounds/sounds.py`.
    pub fn default_file(self) -> &'static str {
        match self {
            Cue::Lift => "sounds/tick.ogg",
            Cue::Put => "sounds/thump.ogg",
            Cue::Play => "sounds/key.ogg",
            Cue::Win => "sounds/cheer.ogg",
            Cue::Lose => "sounds/groan.ogg",
            Cue::Capture => "sounds/tock.ogg",
            Cue::Point => "sounds/tick.ogg",
            Cue::Choose => "sounds/tock.ogg",
            Cue::Roll => "sounds/roll.ogg",
            Cue::Rise => "sounds/rise.ogg",
            Cue::Taken => "sounds/taken.ogg",
            // Only a look's own is played (`only_own`).
            Cue::Fight | Cue::Move => "sounds/thump.ogg",
        }
    }

    /// Its file: the one the game's look gives, or the default.
    pub fn file(self, look: Option<&SoundLook>) -> &str {
        look.and_then(|s| self.given(s))
            .unwrap_or(self.default_file())
    }

    /// Whether it is silent in a game whose look gives it no sound.
    fn only_own(self) -> bool {
        matches!(self, Cue::Fight | Cue::Move)
    }

    /// Its file, if the game's look gives one.
    fn given(self, sounds: &SoundLook) -> Option<&str> {
        match self {
            Cue::Lift => sounds.lift.as_deref(),
            Cue::Put => sounds.put.as_deref(),
            Cue::Play => sounds.play.as_deref(),
            Cue::Win => sounds.win.as_deref(),
            Cue::Lose => sounds.lose.as_deref(),
            Cue::Capture => sounds.capture.as_deref(),
            Cue::Roll => sounds.roll.as_deref(),
            Cue::Rise => sounds.rise.as_deref(),
            Cue::Taken => sounds.taken.as_deref(),
            Cue::Fight => sounds.fight.as_deref(),
            Cue::Move => sounds.moves.as_deref(),
            Cue::Point | Cue::Choose => None,
        }
    }
}

/// What of the turn makes sounds, at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moment {
    /// What is in hand and not yet put anywhere: where a piece was picked up from, or the kind
    /// of piece taken (from a bowl) to place.
    lifted: Option<String>,
    /// Where the move puts something new (a piece placed, an arrow shot).
    placed: Vec<String>,
    /// What the move takes from one position to another, where that is not heard as it lands
    /// (a crowd's piece is drawn where it went at once: `board::crowd_cells`).
    moved: Vec<(String, String)>,
    /// Whether the move has been sent.
    sent: bool,
}

impl Moment {
    /// The turn's moment. With `bowls`, a piece placed is carried from its bowl and sounds as it
    /// lands (`hand.rs`), so placing it is silent here; and so is moving one, but on a board whose pieces
    /// gather as a `crowd`.
    pub fn of(turn: Option<&Turn>, bowls: bool, crowd: bool) -> Self {
        let Some(turn) = turn else {
            return Moment::default();
        };
        let placements: Vec<&str> = turn.placements().map(|(cell, _)| cell).collect();
        Moment {
            // A piece in hand on the board: picked up, or lifted again part-way through a
            // chain once it may jump on.
            lifted: turn
                .held_at()
                .map(str::to_string)
                .or_else(|| turn.in_hand().map(|piece| format!("piece {piece}")))
                // Something taken up to put down (a fence from its bowl).
                .or_else(|| turn.taken().map(|_| "taken".to_string()))
                // A stack picked up, and each time the wheel changes how much of it.
                .or_else(|| {
                    let m = turn.stack_moves().pop()?;
                    (turn.stage == Stage::Choosing && m.drops.is_empty())
                        .then(|| format!("stack {} {}", m.from, m.count))
                }),
            placed: turn
                .placed()
                .filter(|cell| !bowls || !placements.contains(cell))
                .map(str::to_string)
                .collect(),
            moved: (turn.moved().iter().filter(|_| crowd))
                .filter(|m| m.from != m.to)
                .map(|m| (m.from.to_string(), m.to.to_string()))
                .collect(),
            sent: turn.stage == Stage::Sending,
        }
    }
}

/// How a game stands, for the sound of its end: which room, and how it ended for this client's
/// seat, once it has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    room: String,
    finished: bool,
    /// The seat's sound: won or lost. `None` for a draw, a game it has no seat in, or one going
    /// on.
    result: Option<Cue>,
}

impl Standing {
    pub fn of(table: Option<&Table>) -> Self {
        let Some(t) = table else {
            return Standing::default();
        };
        let s = &t.state;
        Standing {
            room: t.room_code.clone(),
            finished: t.finished(),
            result: result(
                t.yours().map(|y| y.seat),
                t.finished(),
                s.winner_seat,
                s.all_lost,
            ),
        }
    }
}

/// The pieces on the board as a move is shown, for the sound of one taken off: which room, the
/// selection whose event it was (none when the position was read rather than told: opened,
/// reloaded, an earlier one shown), and how many pieces of each color stand there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    room: String,
    told: Option<Tick>,
    pieces: BTreeMap<String, usize>,
    /// Pieces turn over to another color where they stand (a look's two-sided pieces): a color
    /// fewer is not one taken off, so only fewer in all is.
    flips: bool,
    /// Where pieces taken off are carried to a tray, which sounds as they land (`hand.rs`).
    trays: bool,
    /// How many of each kind and color stand at each position; and whether what the selection moved is heard
    /// otherwise: as it is carried (`travel.rs`), or as the player whose move it is made it.
    cells: BTreeMap<(String, String, String), usize>,
    heard: bool,
    /// How many pieces the seats keep of what they captured, where the look says which (`captives.rs`).
    kept: usize,
}

impl Shown {
    pub fn of(
        table: Option<&Table>,
        flips: bool,
        trays: bool,
        captives: Option<&CaptivesLook>,
    ) -> Self {
        let Some(t) = table else {
            return Shown::default();
        };
        let (mut pieces, mut cells) = (BTreeMap::new(), BTreeMap::new());
        for (cell, stack) in &t.state.state.cells {
            for piece in stack {
                *pieces.entry(piece.color.clone()).or_default() += 1;
                let one = (piece.piece.clone(), piece.color.clone(), cell.clone());
                *cells.entry(one).or_default() += 1;
            }
        }
        let mine: Vec<u32> = (t.game.seats.iter())
            .filter(|s| s.yours)
            .map(|s| s.seat)
            .collect();
        let heard = t.played.as_ref().is_some_and(|(_, played)| {
            let own = !played.made_for && played.seat.is_some_and(|s| mine.contains(&s));
            own || crate::travel::carried(played, &mine).is_some()
        });
        let kept = captives.map_or(0, |look| {
            let of = |seat| crate::captives::held(look, &t.state.state, seat).len();
            t.info.seats.iter().map(|s| of(s.seat)).sum()
        });
        Shown {
            room: t.room_code.clone(),
            // Nothing is told while an earlier position is shown (*Show again*, the history).
            told: t.tick().filter(|_| t.again.is_none()),
            pieces,
            flips,
            trays,
            cells,
            heard,
            kept,
        }
    }

    /// Whether this is the board after a move that was told, `before` being the one it was made on.
    fn follows(&self, before: &Shown) -> bool {
        self.told.is_some() && self.told != before.told && self.room == before.room
    }
}

/// Whether a move shown took a piece from one position to another that is not heard otherwise (several sent off at
/// once by one selection): fewer of a kind and color at one, and more of them at another.
pub fn went(before: &Shown, now: &Shown) -> bool {
    type One = (String, String, String);
    let of = |shown: &Shown, one: &One| shown.cells.get(one).copied().unwrap_or(0);
    let left = |one: &&One| of(now, one) < of(before, one);
    let came = |(kind, color, _): &One| {
        (now.cells.iter()).any(|(one, n)| (&one.0, &one.1) == (kind, color) && *n > of(before, one))
    };
    now.follows(before) && !now.heard && before.cells.keys().filter(left).any(came)
}

/// Whether a move shown took a piece off the board: told by an event of the table watched, with
/// fewer of some color on it than before (fewer in all, where pieces turn over), and nothing
/// carried to a tray. A move that puts a piece of a color on the board as it takes one of that
/// color off is not heard.
pub fn taken(before: &Shown, now: &Shown) -> bool {
    let told = now.follows(before);
    let fewer = if now.flips {
        now.pieces.values().sum::<usize>() < before.pieces.values().sum::<usize>()
    } else {
        before
            .pieces
            .iter()
            .any(|(color, n)| now.pieces.get(color).copied().unwrap_or(0) < *n)
    };
    told && fewer && !now.trays
}

/// Whether a move shown took a piece captive: the seats keep more than they did. It is heard as that,
/// and not as one taken off.
pub fn captured(before: &Shown, now: &Shown) -> bool {
    now.follows(before) && !now.trays && now.kept > before.kept
}

/// How a game ended for the seat `mine`, as a sound: won, lost (to another seat, or with every
/// seat), or nothing (a draw, no seat, not over).
pub fn result(
    mine: Option<u32>,
    finished: bool,
    winner: Option<u32>,
    all_lost: bool,
) -> Option<Cue> {
    let mine = mine.filter(|_| finished)?;
    match winner {
        Some(w) if w == mine => Some(Cue::Win),
        Some(_) => Some(Cue::Lose),
        None if all_lost => Some(Cue::Lose),
        None => None,
    }
}

/// The sound of a game's end: only as the game being watched ends, not when one already over is
/// opened.
pub fn ended(before: &Standing, now: &Standing) -> Option<Cue> {
    let ending = now.finished && !before.finished && now.room == before.room;
    now.result.filter(|_| ending)
}

/// The sounds a change of the turn makes: a piece newly in hand, something newly placed, the move
/// newly sent. A piece moved sounds when it lands (`hand.rs`), not here.
pub fn cues(before: &Moment, now: &Moment) -> Vec<Cue> {
    let mut out = Vec::new();
    if now.lifted.is_some() && now.lifted != before.lifted {
        out.push(Cue::Lift);
    }
    if now.placed.iter().any(|p| !before.placed.contains(p)) {
        out.push(Cue::Put);
    }
    let times = |m: &Moment, one| m.moved.iter().filter(|o| *o == one).count();
    if (now.moved.iter()).any(|one| times(now, one) > times(before, one)) {
        out.push(Cue::Move);
    }
    if now.sent && !before.sent {
        out.push(Cue::Play);
    }
    out
}

pub struct SoundsPlugin {
    /// Whether sounds are played (not with `--no-audio-devices`).
    pub on: bool,
}

impl Plugin for SoundsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Cue>()
            .add_message::<Own>()
            .add_message::<Hush>()
            .add_systems(
                Update,
                (listen.run_if(resource_changed::<WatchStatus>), say).chain(),
            );
        if self.on {
            app.init_resource::<Loaded>()
                .add_systems(Update, (load, play, hush).chain().after(listen));
        }
    }
}

/// The sounds of the game being watched, loaded before they are first wanted.
#[derive(Resource, Default)]
struct Loaded(HashMap<String, Handle<AudioSource>>);

fn listen(
    watch: Res<WatchStatus>,
    (appearances, graphics): (Res<Appearances>, Option<Res<crate::graphics::Graphics>>),
    mut before: Local<(Moment, Standing, Shown)>,
    mut cues_out: MessageWriter<Cue>,
) {
    let look = watch
        .table
        .as_ref()
        .and_then(|t| appearances.for_game(&t.info.id));
    // A piece placed from a bowl or a seat's supply is carried there, and sounds as it lands.
    let bowls = watch.table.as_ref().is_some_and(|t| {
        look.is_some_and(|look| look.bowls.is_some()) || !crate::supply::pools(&t.info).is_empty()
    });
    let crowd = look.is_some_and(|l| l.board.gather == Gather::Crowd);
    let flips = look.is_some_and(|l| l.pieces.values().any(|p| !p.sides.is_empty()));
    let trays = watch
        .table
        .as_ref()
        .is_some_and(|t| crate::trays::kept(&t.info, look.is_some_and(|l| l.score.is_some())));
    let now = (
        Moment::of(watch.turn.as_ref(), bowls, crowd),
        Standing::of(watch.table.as_ref()),
        Shown::of(
            watch.table.as_ref(),
            flips,
            trays,
            look.and_then(|l| l.captives.as_ref()),
        ),
    );
    // Taken under, they are heard as they go.
    let played = (watch.table.as_ref()).and_then(|t| t.played.as_ref());
    let under = !graphics.is_some_and(|g| g.still_pieces)
        && look
            .zip(played)
            .is_some_and(|(look, (_, played))| crate::board::takes_under(look, played));
    for cue in cues(&before.0, &now.0) {
        cues_out.write(cue);
    }
    if captured(&before.2, &now.2) {
        cues_out.write(Cue::Capture);
    } else if taken(&before.2, &now.2) && !under {
        cues_out.write(Cue::Taken);
    }
    if went(&before.2, &now.2) {
        cues_out.write(Cue::Move);
    }
    if let Some(cue) = ended(&before.1, &now.1) {
        cues_out.write(cue);
    }
    *before = now;
}

/// Says each sound in the log as it is to be heard, with or without a speaker.
fn say(
    (mut cues, mut own): (MessageReader<Cue>, MessageReader<Own>),
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
) {
    let sounds = sounds_of(&watch, &appearances);
    for cue in cues.read() {
        if !cue.only_own() || sounds.is_some_and(|s| cue.given(s).is_some()) {
            debug!("{cue:?}: {}", cue.file(sounds));
        }
    }
    for Own(file) in own.read() {
        debug!("the look's own: {file}");
    }
}

/// Every sound the game being watched may make: each cue's, and its look's own.
fn files_of<'a>(watch: &WatchStatus, appearances: &'a Appearances) -> Vec<&'a str> {
    let look = watch
        .table
        .as_ref()
        .and_then(|t| appearances.for_game(&t.info.id));
    let own = look.into_iter().flat_map(|l| l.badges.values());
    let seas = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.sea.as_ref());
    let snows = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.blizzard.as_ref());
    let bound = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.icebound.as_ref());
    let darks = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.umbra.as_ref());
    let mires = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.mire.as_ref());
    let masques = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.masque.as_ref());
    let abysses = look
        .into_iter()
        .flat_map(|l| l.pieces.values())
        .filter_map(|p| p.abyss.as_ref());
    let pieces = look.into_iter().flat_map(|l| l.pieces.values());
    let flag = (look.and_then(|l| l.battle.as_ref())).and_then(|b| b.flag.as_ref());
    let areas = look.and_then(|l| l.board.areas());
    let ice = areas.and_then(|a| a.ice.as_ref());
    let pit = areas.and_then(|a| a.pit.as_ref());
    let strike = pit.and_then(|p| p.strike.as_ref());
    Cue::ALL
        .iter()
        .map(|cue| cue.file(look.map(|l| &l.sounds)))
        .chain(own.flat_map(|b| b.sounds.files().map(String::as_str)))
        .chain(seas.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(snows.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(bound.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(darks.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(mires.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(masques.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(abysses.flat_map(|s| s.sounds.files().map(String::as_str)))
        .chain(ice.and_then(|i| i.sound.as_deref()))
        .chain(pit.and_then(|p| p.sound.as_deref()))
        .chain(
            strike
                .into_iter()
                .flat_map(|s| s.sounds.files().map(String::as_str)),
        )
        .chain(pieces.flat_map(|p| p.sounds.values().map(String::as_str)))
        .chain(flag.and_then(|f| f.sound.as_deref()))
        .collect()
}

/// The game's sounds the look gives.
fn sounds_of<'a>(watch: &WatchStatus, appearances: &'a Appearances) -> Option<&'a SoundLook> {
    let table = watch.table.as_ref()?;
    Some(&appearances.for_game(&table.info.id)?.sounds)
}

fn load(
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    server: Res<AssetServer>,
    mut loaded: ResMut<Loaded>,
) {
    if watch.table.is_none() {
        return;
    }
    for file in files_of(&watch, &appearances) {
        if !loaded.0.contains_key(file) {
            loaded
                .0
                .insert(file.to_string(), server.load(assets::path(file)));
        }
    }
}

/// How fast the `n`th sound of `cue` is played: a capture or a die a little higher or lower each
/// time, so several in a row are not one sound repeated; the others as they are.
pub fn speed(cue: Cue, n: u32) -> f32 {
    const CAPTURES: [f32; 5] = [1.0, 1.05, 0.96, 1.03, 0.98];
    const DICE: [f32; 7] = [1.0, 1.08, 0.93, 1.04, 0.97, 1.11, 0.9];
    match cue {
        Cue::Capture => CAPTURES[n as usize % CAPTURES.len()],
        Cue::Roll | Cue::Move => DICE[n as usize % DICE.len()],
        // Higher than a piece picked up, so the two are not mistaken.
        Cue::Point => 1.6,
        _ => 1.0,
    }
}

/// How loud `cue` is played, against its file: the pointer passing over what may be chosen is
/// heard often, so quietly.
pub fn loudness(cue: Cue) -> f32 {
    match cue {
        Cue::Point => 0.25,
        Cue::Choose => 0.7,
        _ => 1.0,
    }
}

fn play(
    mut commands: Commands,
    (mut cues_in, mut own_in): (MessageReader<Cue>, MessageReader<Own>),
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    server: Res<AssetServer>,
    mut loaded: ResMut<Loaded>,
    mut played: Local<u32>,
) {
    let sounds = sounds_of(&watch, &appearances);
    for cue in cues_in.read() {
        if cue.only_own() && sounds.and_then(|s| cue.given(s)).is_none() {
            continue;
        }
        let Some(handle) = loaded.0.get(cue.file(sounds)) else {
            continue;
        };
        *played = played.wrapping_add(1);
        commands.spawn((
            Name::new(format!("Sound of {cue:?}")),
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN
                .with_speed(speed(*cue, *played))
                .with_volume(bevy::audio::Volume::Linear(loudness(*cue))),
        ));
    }
    for Own(file) in own_in.read() {
        // One `files_of` does not list is late, not silent.
        let handle = (loaded.0.entry(file.clone()))
            .or_insert_with(|| server.load(assets::path(file)))
            .clone();
        commands.spawn((
            Name::new(format!("Sound {file}")),
            Playing {
                file: file.clone(),
                hushed: None,
            },
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN,
        ));
    }
}

/// Lets each sound that is hushed die away, and takes it away once it has.
fn hush(
    mut commands: Commands,
    time: Res<Time>,
    mut hushed: MessageReader<Hush>,
    mut playing: Query<(Entity, &mut Playing, Option<&mut AudioSink>)>,
) {
    for Hush(file) in hushed.read() {
        for (_, mut sound, _) in &mut playing {
            if sound.file == *file && sound.hushed.is_none() {
                sound.hushed = Some(0.0);
            }
        }
    }
    for (entity, mut sound, sink) in &mut playing {
        let Some(since) = sound.hushed else {
            continue;
        };
        let since = since + time.delta_secs();
        sound.hushed = Some(since);
        if since >= HUSH {
            commands.entity(entity).despawn();
        } else if let Some(mut sink) = sink {
            sink.set_volume(bevy::audio::Volume::Linear(1.0 - since / HUSH));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(lifted: Option<&str>, placed: &[&str], sent: bool) -> Moment {
        Moment {
            lifted: lifted.map(Into::into),
            placed: placed.iter().map(|p| p.to_string()).collect(),
            moved: Vec::new(),
            sent,
        }
    }

    #[test]
    fn a_sound_hushed_dies_away_and_no_other_does() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<Hush>()
            .add_systems(Update, hush)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ));
        let [rain, bell] = ["rain.ogg", "bell.ogg"].map(|file| {
            app.world_mut()
                .spawn(Playing {
                    file: file.into(),
                    hushed: None,
                })
                .id()
        });
        for _ in 0..20 {
            app.update();
        }
        assert!(app.world().get_entity(rain).is_ok(), "nothing hushed it");
        app.world_mut().write_message(Hush("rain.ogg".into()));
        for _ in 0..5 {
            app.update();
        }
        assert!(app.world().get_entity(rain).is_ok(), "not at once");
        for _ in 0..6 {
            app.update();
        }
        assert!(app.world().get_entity(rain).is_err());
        assert_eq!(app.world().get::<Playing>(bell).unwrap().hushed, None);
    }

    #[test]
    fn a_stack_picked_up_ticks_and_ticks_again_as_the_wheel_changes_how_much() {
        use crate::net::api::{Gesture, LegalSelection, Selections};
        let option = |count: &str| LegalSelection {
            notation: "m".into(),
            action: "move".into(),
            to: Some("b3".into()),
            from: Some("b2".into()),
            piece: None,
            aim: None,
            gestures: [("pos", "b2"), ("count", count), ("pos", "b3")]
                .iter()
                .chain(if count == "2" {
                    &[("pos", "b3")][..]
                } else {
                    &[]
                })
                .map(|(k, v)| Gesture {
                    kind: k.to_string(),
                    value: v.to_string(),
                })
                .collect(),
            captures: Vec::new(),
            converts_to: Default::default(),
            puts: None,
            path: Vec::new(),
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![option("1"), option("2")],
            complete: false,
            may_end: false,
            state: None,
        });
        let before = Moment::of(Some(&turn), true, false);
        turn.gesture(&Gesture::pos("b2"));
        let lifted = Moment::of(Some(&turn), true, false);
        assert_eq!(cues(&before, &lifted), [Cue::Lift]);
        turn.wheel(false, &Default::default());
        let fewer = Moment::of(Some(&turn), true, false);
        assert_eq!(cues(&lifted, &fewer), [Cue::Lift]);
        assert!(cues(&fewer, &fewer).is_empty());
    }

    #[test]
    fn a_piece_picked_up_placed_and_a_move_sent_each_sound_once() {
        let nothing = Moment::default();
        let held = moment(Some("d1"), &[], false);
        assert_eq!(cues(&nothing, &held), [Cue::Lift]);
        assert!(cues(&held, &held).is_empty(), "held still: no sound again");
        assert_eq!(
            cues(&held, &moment(Some("g1"), &[], false)),
            [Cue::Lift],
            "another piece picked up instead"
        );
        // Put down where it goes: it sounds when it lands, not here.
        let moved = moment(None, &[], false);
        assert!(cues(&held, &moved).is_empty());
        // An arrow shot, then another instead.
        let shot = moment(None, &["f5"], false);
        assert_eq!(cues(&moved, &shot), [Cue::Put]);
        assert_eq!(cues(&shot, &moment(None, &["d1"], false)), [Cue::Put]);
        // Sent: the move's sound, and nothing more as it waits.
        let sent = moment(None, &["f5"], true);
        assert_eq!(cues(&shot, &sent), [Cue::Play]);
        assert!(cues(&sent, &sent).is_empty());
        // The turn over, and taking back: no sounds.
        assert!(cues(&sent, &nothing).is_empty());
        assert!(cues(&shot, &moved).is_empty());
    }

    #[test]
    fn every_game_makes_the_default_sounds_unless_its_look_gives_others() {
        let sounds = SoundLook {
            lift: Some("a.ogg".into()),
            play: Some("c.ogg".into()),
            ..SoundLook::default()
        };
        assert_eq!(Cue::Lift.file(Some(&sounds)), "a.ogg");
        assert_eq!(Cue::Put.file(Some(&sounds)), Cue::Put.default_file());
        assert_eq!(Cue::Play.file(Some(&sounds)), "c.ogg");
        // A game with no look of its own, and one whose look says nothing of sounds.
        for look in [None, Some(&SoundLook::default())] {
            for cue in Cue::ALL {
                assert_eq!(cue.file(look), cue.default_file());
            }
        }
        // Each cue of the game its own sound, and every default one the client has. The action
        // panel's two are sounds of those, played otherwise (`speed`, `loudness`).
        let game = &Cue::ALL[..9];
        let files: std::collections::HashSet<_> = game.iter().map(|c| c.default_file()).collect();
        assert_eq!(files.len(), game.len());
        assert!(Cue::ALL.iter().all(|c| assets::exists(c.default_file())));
        assert_ne!(speed(Cue::Point, 0), speed(Cue::Lift, 0));
        assert!(loudness(Cue::Point) < loudness(Cue::Choose));
    }

    /// Every sound a look names is loaded before it is wanted: its ice's, its pits' and what strikes there too.
    #[test]
    fn a_look_s_own_sounds_are_all_loaded() {
        let made_up = crate::areas::MADE_UP.replace(
            "[board.areas.at.hook]",
            "[board.areas.ice]\nbadge = \"frozen\"\nsound = \"sounds/ice.ogg\"\n\n\
             [board.areas.pit]\nbadge = \"burnt\"\nsound = \"sounds/pit.ogg\"\n\
             strike = { sounds = { gathers = \"sounds/hum.ogg\", falls = \"sounds/bolt.ogg\" } }\n\n\
             [board.areas.at.hook]",
        );
        let mut look = crate::appearance::Appearance::parse(&format!(
            "{made_up}\n[pieces.p]\nmodel = \"models/ring.glb\"\n\
             [badges.flag]\npiece = \"p\"\nsounds = {{ arrives = \"sounds/flag.ogg\" }}\n"
        ))
        .unwrap();
        let table = Table::new(crate::net::tests::opened());
        look.games = vec![table.info.id.clone()];
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        let own: Vec<String> = (look.files_mut().into_iter())
            .filter(|f| f.ends_with(".ogg"))
            .map(|f| f.to_string())
            .collect();
        assert_eq!(own.len(), 5, "{own:?}");
        let looks = Appearances(vec![look]);
        let loaded = files_of(&watch, &looks);
        for file in &own {
            assert!(loaded.contains(&file.as_str()), "{file} is never heard");
        }
    }

    #[test]
    fn captures_in_a_row_each_sound_a_little_different_and_nothing_else_does() {
        let five: Vec<f32> = (0..5).map(|n| speed(Cue::Capture, n)).collect();
        for (i, a) in five.iter().enumerate() {
            assert!((0.9..=1.1).contains(a), "only a little: {a}");
            assert!(five[i + 1..].iter().all(|b| b != a), "{five:?}");
        }
        for cue in [
            Cue::Lift,
            Cue::Put,
            Cue::Play,
            Cue::Win,
            Cue::Lose,
            Cue::Taken,
        ] {
            assert_eq!(speed(cue, 3), 1.0);
        }
        // A battle's dice, a dozen at once: no two in a row alike.
        let dice: Vec<f32> = (0..12).map(|n| speed(Cue::Roll, n)).collect();
        assert!(dice.windows(2).all(|w| w[0] != w[1]), "{dice:?}");
        assert!(dice.iter().all(|s| (0.85..=1.15).contains(s)), "{dice:?}");
    }

    fn shown(room: &str, told: Option<u64>, pieces: &[(&str, usize)]) -> Shown {
        Shown {
            room: room.into(),
            told: told.map(Tick::from),
            pieces: pieces.iter().map(|(c, n)| (c.to_string(), *n)).collect(),
            flips: false,
            trays: false,
            ..Shown::default()
        }
    }

    #[test]
    fn a_figure_moved_on_the_board_is_heard_once_whoever_moves_it() {
        // The player's own, as the move being built takes it there, and again for another like it.
        let to = |n: usize| Moment {
            moved: vec![("a".to_string(), "b".to_string()); n],
            ..Moment::default()
        };
        assert_eq!(cues(&to(0), &to(1)), [Cue::Move]);
        assert!(cues(&to(1), &to(1)).is_empty());
        assert_eq!(cues(&to(1), &to(2)), [Cue::Move]);
        assert!(cues(&to(2), &to(0)).is_empty(), "taken back, or played");
        // Several another seat sent off at once, which nothing carries.
        let at = |told: u64, a: usize, b: usize| {
            let one = |cell: &str| ("imp".to_string(), "red".to_string(), cell.to_string());
            Shown {
                cells: [(one("a"), a), (one("b"), b)].into(),
                ..shown("AB12", Some(told), &[("red", a + b)])
            }
        };
        assert!(went(&at(7, 3, 0), &at(8, 1, 2)));
        assert!(!went(&at(7, 3, 0), &at(7, 1, 2)), "nothing told");
        assert!(!went(&at(7, 3, 0), &at(8, 2, 0)), "one taken off");
        assert!(!went(&at(7, 3, 0), &at(8, 3, 1)), "one put there");
        let carried = Shown {
            heard: true,
            ..at(8, 1, 2)
        };
        assert!(!went(&at(7, 3, 0), &carried), "heard as it lands");
        // One a seat now keeps was captured, and is heard as that; one it lets go is not.
        let kept = |told: u64, kept: usize| Shown {
            kept,
            ..shown("AB12", Some(told), &[("red", 5 - kept)])
        };
        assert!(captured(&kept(7, 0), &kept(8, 1)));
        assert!(taken(&kept(7, 0), &kept(8, 1)), "and it left the board");
        assert!(!captured(&kept(7, 0), &kept(7, 1)), "nothing told");
        assert!(!captured(&kept(7, 1), &kept(8, 1)));
        assert!(!captured(&kept(7, 2), &kept(8, 1)));
        // Silent in a game whose look has no sound for it.
        assert!(Cue::Move.only_own() && Cue::Move.given(&SoundLook::default()).is_none());
    }

    #[test]
    fn a_piece_taken_off_by_a_move_shown_sounds_once_and_nothing_else_does() {
        let before = shown("AB12", Some(7), &[("white", 16), ("black", 16)]);
        let took = shown("AB12", Some(8), &[("white", 16), ("black", 15)]);
        assert!(taken(&before, &took));
        assert!(!taken(&took, &took), "once");
        // A move that took nothing, and one that put one on as another went (Go's capture of
        // one stone, counted by color, is heard).
        assert!(!taken(
            &before,
            &shown("AB12", Some(8), &[("white", 16), ("black", 16)])
        ));
        let go = shown("AB12", Some(8), &[("white", 17), ("black", 15)]);
        assert!(taken(&before, &go));
        // Read rather than told (opened, reloaded, an earlier position shown), or another table.
        assert!(!taken(
            &before,
            &shown("AB12", None, &[("white", 16), ("black", 15)])
        ));
        assert!(!taken(&Shown::default(), &took));
        assert!(!taken(
            &shown("ZZ99", Some(7), &[("white", 16), ("black", 16)]),
            &took
        ));
        // Where pieces turn over, a color fewer is not one taken: only fewer in all is.
        let flips = |s: Shown| Shown { flips: true, ..s };
        let turned = flips(shown("AB12", Some(8), &[("white", 20), ("black", 13)]));
        assert!(!taken(&flips(before.clone()), &turned));
        let off = flips(shown("AB12", Some(9), &[("white", 18), ("black", 13)]));
        assert!(taken(&turned, &off));
        // Where a tray keeps what is taken, it sounds there as it lands.
        assert!(!taken(
            &before,
            &Shown {
                trays: true,
                ..took
            }
        ));
    }

    #[test]
    fn the_sounds_decode_as_the_client_plays_them_short_and_unclipped() {
        use bevy::audio::{Decodable, Source};

        for (cue, longest) in [
            (Cue::Lift, 0.2),
            (Cue::Put, 0.35),
            (Cue::Play, 0.7),
            (Cue::Win, 2.0),
            (Cue::Lose, 2.0),
            (Cue::Capture, 0.2),
            (Cue::Roll, 0.2),
            (Cue::Rise, 1.0),
            (Cue::Taken, 0.25),
        ] {
            let file = cue.default_file();
            let source = AudioSource {
                bytes: assets::FILES
                    .iter()
                    .find(|(f, _)| *f == file)
                    .map(|(_, bytes)| bytes.to_vec())
                    .expect("compiled in")
                    .into(),
            };
            let decoder = source.decoder();
            let rate = decoder.sample_rate().get() as f32;
            let samples: Vec<f32> = decoder.collect();
            let secs = samples.len() as f32 / rate;
            assert!(secs > 0.05 && secs < longest, "{file}: {secs} s");
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.1 && peak < 0.95, "{file}: peak {peak}");
        }
    }

    fn standing(room: &str, finished: bool, result: Option<Cue>) -> Standing {
        Standing {
            room: room.into(),
            finished,
            result,
        }
    }

    #[test]
    fn a_game_won_or_lost_sounds_as_it_ends_and_not_when_opened_over() {
        let playing = standing("AB12", false, None);
        let won = standing("AB12", true, Some(Cue::Win));
        let lost = standing("AB12", true, Some(Cue::Lose));
        assert_eq!(ended(&playing, &won), Some(Cue::Win));
        assert_eq!(ended(&playing, &lost), Some(Cue::Lose));
        assert_eq!(ended(&won, &won), None, "once");
        assert_eq!(
            ended(&playing, &standing("AB12", true, None)),
            None,
            "a draw"
        );
        // A game opened when it is over already, or another table's end: no sound.
        assert_eq!(ended(&Standing::default(), &won), None);
        assert_eq!(ended(&standing("ZZ99", false, None), &won), None);
    }

    #[test]
    fn how_a_game_ended_is_read_for_this_clients_seat() {
        assert_eq!(result(Some(1), false, None, false), None, "not over");
        assert_eq!(result(Some(1), true, Some(1), false), Some(Cue::Win));
        assert_eq!(result(Some(1), true, Some(2), false), Some(Cue::Lose));
        assert_eq!(
            result(Some(1), true, None, true),
            Some(Cue::Lose),
            "everybody lost"
        );
        assert_eq!(result(Some(1), true, None, false), None, "a draw");
        assert_eq!(
            result(None, true, Some(1), false),
            None,
            "watching others play"
        );
    }
}
