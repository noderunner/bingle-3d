//! The test room: a table with no game being played, where the player puts anything anywhere, has a
//! fight played out, sees what a piece does, and keeps a position to come back to or to play from.
//!
//! - **The server lays the position** (`POST …/arrange`, [`Arranged`]; Bingle's ADR 0187), for a client
//!   holds no rules: it is asked for each change ([`Ask`]), one at a time, and answers with the whole
//!   position, what may be put, set and fought next ([`ArrangeKit`]), and how to draw it. It keeps
//!   none of it: the position is here, with those before it ([`TestRoom::undo`]).
//! - **It is watched as a game is** (`Target::TestRoom`), by a table nobody sits at whose room no game
//!   has (`Table::test_room`), so all that draws a game draws it, and nothing asks anybody to play.
//!   There is no socket, no chat and no history.
//! - **What is shown happening is told to the table as a game's moves are**: a piece put down or moved,
//!   the moves of a fight as the server sent them (at the player's pace), and the scenes of a piece
//!   (`scenes.rs`). [`Beat`]s follow one another, each once the table is still; a change while they are
//!   shown ends them. The table is always left with the position as it is.
//! - **On the board** a click chooses an area, puts there what is in hand ([`Tool`]) or takes off what
//!   is clicked, and a piece is dragged to where it goes.
//! - The panel (`panel.rs`) is in the interface's plain buttons whatever the game's look: it is a tool.
//!   It stands where the game's panel would (`game_panel.rs`, which stands down for it).
//! - Positions are kept as files (`saved.rs`), and a game is started from one by the ordinary
//!   `start_state`, against bots or oneself.
//!
//! [`TestRoom`] has no Bevy systems in it. **Nothing here names a game or a rule**: what there is to
//! put, set and fight is the server's list, and what a piece can be seen doing its look's.

use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;

use bevy::picking::events::PointerPress;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::appearance::Appearances;
use crate::board::{BadgeAt, PieceAt, Places};
use crate::browser::{Action, GamesView, MainScreen};
use crate::cursor::{Locate, Located, Sense, Takes, Under};
use crate::escape_menu::{self, EscapeMenu};
use crate::globe;
use crate::map_zoom::MapZoom;
use crate::moment::Moment;
use crate::net::api::{
    ArrangeChange, ArrangeKit, ArrangeRequest, ArrangeThing, ArrangeWhat, Arranged, Event,
    GameState, PieceOnBoard, Played, Position,
};
use crate::net::session::{Problem, pick_bot};
use crate::net::{
    self, GameSettings, MovePace, Net, Paced, Request, RoomStart, ServerStatus, Target, WatchStatus,
};
use crate::new_game::{Form, NewGame};
use crate::pace::Pace;
use crate::play::{Hovering, Spot};

pub mod panel;
pub mod saved;
pub mod scenes;

use saved::Kept;
use scenes::{Actor, Beat, Scene};

pub struct TestRoomPlugin;

impl Plugin for TestRoomPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TestRoom>()
            .init_resource::<RoomAim>()
            .init_resource::<Pressed>()
            .add_plugins(panel::PanelPlugin)
            .add_observer(on_room_action)
            .add_observer(on_press)
            .add_systems(
                Update,
                (
                    (run, let_go, aim).chain().before(net::Released),
                    read_as_shown.run_if(resource_changed::<MainScreen>),
                    sense.in_set(Sense),
                    locate.in_set(Locate).run_if(crate::cursor::asked),
                ),
            );
    }
}

/// The most positions gone back to.
const MOST_UNDO: usize = 200;
/// How long the table is still before the next thing is shown, in seconds: a piece away before it
/// comes, and what it did seen before the position is put back.
const BEFORE: f32 = 0.6;
const AFTER: f32 = 1.2;

/// What a position laid by hand is at a table: nobody's turn, and not over.
pub fn at_rest(position: Position) -> GameState {
    GameState {
        state: position,
        status: "active".into(),
        ..Default::default()
    }
}

/// What a click on the board does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Tool {
    /// Chooses the area, and a drag moves the piece.
    #[default]
    Choose,
    /// Puts one of these there ([`ArrangeThing::id`], and whose).
    Put { thing: String, color: String },
    /// Takes off what is clicked.
    TakeOff,
}

/// The pages of the panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Pieces,
    Values,
    Battles,
    Animations,
    Saved,
}

/// What the test room's buttons do, on the main screen and on its panel.
#[derive(Debug, Clone, PartialEq)]
pub enum RoomAct {
    /// Open the form that chooses a game's map and who is in it.
    SetUp {
        def_id: String,
        name: String,
    },
    /// Open the room the form set up.
    Enter,
    /// Open one at the position the last was left at.
    Return,
    Page(Page),
    Tool(Tool),
    /// Whose pieces are offered, by color.
    Whose(String),
    /// Whose values are shown: a seat's, or (0) the game's.
    Values(u32),
    /// Put one more of a thing in the area chosen, or take one off.
    More {
        thing: String,
        color: String,
    },
    Fewer {
        thing: String,
        color: String,
    },
    Set {
        setting: String,
        seat: u32,
        value: i64,
    },
    Turn(u32),
    Undo,
    Redo,
    Clear,
    StartAgain,
    Fight(String),
    FightAgain,
    /// The piece whose scenes are offered, in the area chosen.
    Actor(PieceOnBoard),
    Scene(Scene),
    Save,
    Load(PathBuf),
    /// Ask whether to delete it, or (none) not after all; and delete it.
    Deleting(Option<PathBuf>),
    Delete(PathBuf),
    /// The seat the player takes in a game from here, and starting one.
    PlayAs(u32),
    Play {
        alone: bool,
    },
    AnotherMap,
}

/// Something asked of the server.
#[derive(Debug, Clone, PartialEq)]
struct Ask {
    /// The position it is asked of, where not the one that is.
    from: From,
    changes: Vec<ArrangeChange>,
    /// What it is shown as, once answered.
    shows: Shows,
}

#[derive(Debug, Clone, Default, PartialEq)]
enum From {
    /// The position as it is.
    #[default]
    Here,
    /// The game's own start.
    Start,
    /// Another, whose turn it is there with it.
    Other(serde_json::Value, u32),
}

/// How a change is shown.
#[derive(Debug, Clone, PartialEq)]
enum Shows {
    /// The position is simply there.
    Laid,
    /// As this having been done.
    Told(Played),
    /// As a fight's moves, from the position it began in.
    Fight(String),
}

/// A fight played out, to have it again: its id, and the position it began in.
#[derive(Debug, Clone, PartialEq)]
struct Fought {
    id: String,
    before: Box<Arranged>,
}

/// The test room, while one is open, and what the main screen has of it.
#[derive(Resource, Debug, Default)]
pub struct TestRoom {
    /// The watch it is (`WatchStatus::id`).
    watch: Option<u64>,
    /// The position, as the server last laid it.
    laid: Option<Arranged>,
    undo: Vec<Arranged>,
    redo: Vec<Arranged>,
    /// What is asked for and not answered yet, by its number; and what is to be asked next.
    asking: Option<(u64, Ask)>,
    asked: u64,
    queue: VecDeque<Ask>,
    /// Why the last thing asked was not done, in the player's words.
    problem: Option<String>,
    /// What is to be shown, each once the table has been still so long; 0 at once.
    beats: VecDeque<(f32, Beat)>,
    /// They are new: what is still shown of the last ends.
    cut: bool,
    /// Something is being shown: nothing is lit over it.
    plays: bool,
    page: Page,
    tool: Tool,
    /// The area chosen, and the piece in it whose scenes are offered.
    at: Option<String>,
    actor: Option<PieceOnBoard>,
    whose: Option<String>,
    values: u32,
    fought: Option<Fought>,
    /// The positions kept, as last read, the one asked about before it is deleted, and the name
    /// typed for this one.
    kept: Vec<(PathBuf, Kept)>,
    deleting: Option<PathBuf>,
    name: String,
    /// How often it was given a name other than by typing it: the field is another then.
    named: u32,
    /// The position as the last room was left, for this run.
    left: Option<RoomStart>,
    /// What saving came to.
    note: Option<String>,
    play_as: u32,
    /// The form it was set up with, to choose another map.
    form: Option<Form>,
}

impl TestRoom {
    /// Whether this watch is the test room's.
    pub fn is_open(&self, watch: u64) -> bool {
        self.watch == Some(watch) && self.laid.is_some()
    }

    /// The server opened one, for this watch.
    pub fn opened(&mut self, watch: u64, laid: Arranged) {
        *self = TestRoom {
            watch: Some(watch),
            play_as: laid.seat,
            laid: Some(laid),
            kept: std::mem::take(&mut self.kept),
            left: self.left.take(),
            form: self.form.take(),
            // A number of its own: an answer for the last room is not taken for this one's.
            asked: self.asked,
            ..Default::default()
        };
    }

    /// It is not watched any more. What was made of its position can be come back to.
    fn leave(&mut self) {
        let changed = !self.undo.is_empty();
        let left = self.laid.take().filter(|_| changed).map(|laid| RoomStart {
            game_def_id: laid.game_def_id,
            options: None,
            position: Some(laid.position),
            seat: Some(laid.seat),
        });
        *self = TestRoom {
            kept: std::mem::take(&mut self.kept),
            left: left.or(self.left.take()),
            form: self.form.take(),
            asked: self.asked,
            ..Default::default()
        };
    }

    /// The server answered the `asked`th.
    pub fn arranged(&mut self, asked: u64, result: Result<Box<Arranged>, Problem>) {
        let Some((_, ask)) = self.asking.take_if(|(n, _)| *n == asked) else {
            return;
        };
        let mut now = match result {
            Ok(now) => *now,
            Err(problem) => {
                // What was to follow it was asked of a position that is not to be.
                self.queue.clear();
                self.problem = Some(match problem {
                    Problem::Refused { message, .. } => message,
                    other => other.message(),
                });
                return;
            }
        };
        self.problem = None;
        let moves = std::mem::take(&mut now.moves);
        let (before, after) = (self.laid.clone(), Box::new(now.state.clone()));
        let beats = match ask.shows {
            Shows::Laid => vec![(0.0, Beat::Lay(after))],
            Shows::Told(played) => vec![(0.0, Beat::Tell(after, Box::new(played)))],
            Shows::Fight(id) => {
                let from = match (&self.fought, &ask.from) {
                    (Some(fought), From::Other(..)) => Some(fought.before.clone()),
                    _ => before.clone().map(Box::new),
                };
                let first = from.as_ref().map(|b| Box::new(b.state.clone()));
                self.fought = from.map(|before| Fought { id, before });
                let mut beats: Vec<_> = first.map(|p| (0.0, Beat::Lay(p))).into_iter().collect();
                beats.push((BEFORE, Beat::Fight(moves)));
                beats.push((AFTER, Beat::Lay(after)));
                beats
            }
        };
        if let Some(before) = before {
            self.keep(before);
        }
        self.redo.clear();
        self.laid = Some(now);
        self.forget_gone();
        self.show(beats);
    }

    fn keep(&mut self, before: Arranged) {
        self.undo.push(before);
        if self.undo.len() > MOST_UNDO {
            self.undo.remove(0);
        }
    }

    /// Shows these in place of whatever is still being shown.
    fn show(&mut self, beats: Vec<(f32, Beat)>) {
        self.beats = beats.into();
        self.cut = true;
    }

    /// The piece chosen may have gone from the area.
    fn forget_gone(&mut self) {
        let here = self.here();
        if self.actor.as_ref().is_some_and(|a| !here.contains(a)) {
            self.actor = None;
        }
    }

    /// The pieces in the area chosen.
    fn here(&self) -> Vec<PieceOnBoard> {
        let cells = self.laid.as_ref().map(|l| &l.state.cells);
        cells
            .zip(self.at.as_ref())
            .and_then(|(cells, at)| cells.get(at).cloned())
            .unwrap_or_default()
    }

    fn kit(&self) -> Option<&ArrangeKit> {
        self.laid.as_ref().map(|l| &l.kit)
    }

    /// The thing of the kit a piece is.
    fn thing_of(&self, piece: &PieceOnBoard) -> Option<&ArrangeThing> {
        let same = |t: &&ArrangeThing| t.piece == piece.piece && t.color == piece.color;
        self.kit()?.things.iter().find(same)
    }

    /// The thing of the kit a badge is.
    fn thing_marked(&self, badge: &str) -> Option<&ArrangeThing> {
        self.kit()?.things.iter().find(|t| t.badge == badge)
    }

    fn ask(&mut self, changes: Vec<ArrangeChange>, shows: Shows) {
        self.ask_from(From::Here, changes, shows);
    }

    fn ask_from(&mut self, from: From, changes: Vec<ArrangeChange>, shows: Shows) {
        self.problem = None;
        // A value clicked on and on is asked for as it is last, not each on the way.
        if let ([c], Some(last)) = (&changes[..], self.queue.back_mut())
            && let [l] = &mut last.changes[..]
            && c.what == ArrangeWhat::Set
            && (l.what, &l.setting, l.seat) == (c.what, &c.setting, c.seat)
        {
            l.value = c.value;
            return;
        }
        self.queue.push_back(Ask {
            from,
            changes,
            shows,
        });
    }

    /// What to send the server next, if nothing is being waited for.
    fn next_request(&mut self) -> Option<Request> {
        let (watch, laid) = (self.watch?, self.laid.as_ref()?);
        if self.asking.is_some() {
            return None;
        }
        let ask = self.queue.pop_front()?;
        self.asked += 1;
        let (position, seat) = match &ask.from {
            From::Here => (Some(laid.position.clone()), Some(laid.seat)),
            From::Start => (None, None),
            From::Other(position, seat) => (Some(position.clone()), Some(*seat)),
        };
        let body = ArrangeRequest {
            options: None,
            position,
            seat,
            changes: ask.changes.clone(),
            play: matches!(ask.shows, Shows::Fight(_)),
        };
        let request = Request::Arrange {
            watch,
            asked: self.asked,
            game_def_id: laid.game_def_id.clone(),
            body: Box::new(body),
        };
        self.asking = Some((self.asked, ask));
        Some(request)
    }

    /// Puts one of a thing at a position. A piece is then the one chosen there.
    fn put(&mut self, thing: &str, color: &str, at: &str) {
        let piece = self
            .kit()
            .and_then(|k| k.things.iter().find(|t| t.id == thing && t.color == color))
            .map(|t| t.piece.clone())
            .unwrap_or_default();
        // A mark is told of as nothing a piece did: it is there, as it comes in a game.
        let played = if piece.is_empty() {
            Played::default()
        } else {
            self.actor = Some(PieceOnBoard {
                piece: piece.clone(),
                color: color.to_string(),
            });
            Played {
                piece,
                color: color.to_string(),
                to: at.to_string(),
                ..Default::default()
            }
        };
        let put = change(ArrangeWhat::Put, thing, color, at);
        self.ask(vec![put], Shows::Told(played));
    }

    fn take(&mut self, thing: &str, color: &str, at: &str) {
        self.ask(
            vec![change(ArrangeWhat::Take, thing, color, at)],
            Shows::Laid,
        );
    }

    /// A piece is let go over another position than its own.
    fn carry(&mut self, piece: &PieceOnBoard, from: &str, to: &str) {
        let Some(thing) = self.thing_of(piece).map(|t| t.id.clone()) else {
            return;
        };
        let moved = ArrangeChange {
            to: to.to_string(),
            ..change(ArrangeWhat::Move, &thing, &piece.color, from)
        };
        let told = Played {
            piece: piece.piece.clone(),
            color: piece.color.clone(),
            from: from.to_string(),
            to: to.to_string(),
            ..Default::default()
        };
        self.ask(vec![moved], Shows::Told(told));
        self.at = Some(to.to_string());
        self.actor = Some(piece.clone());
    }

    /// A click on the board, on what stands there if on something.
    fn click(&mut self, at: &str, on: Option<&Clicked>) {
        match self.tool.clone() {
            Tool::Choose => {
                let same = self.at.as_deref() == Some(at);
                self.at = Some(at.to_string());
                let there = self.here();
                self.actor = match on {
                    Some(Clicked::Piece(piece)) => Some(piece.clone()),
                    // The only kind there is the one meant.
                    _ if there.iter().all(|p| *p == there[0]) => there.first().cloned(),
                    _ => self.actor.take().filter(|_| same),
                };
            }
            Tool::Put { thing, color } => {
                self.put(&thing, &color, at);
                self.at = Some(at.to_string());
            }
            Tool::TakeOff => {
                let thing = match on {
                    Some(Clicked::Piece(piece)) => self.thing_of(piece),
                    Some(Clicked::Badge(badge)) => self.thing_marked(badge),
                    None => None,
                };
                if let Some((id, color)) = thing.map(|t| (t.id.clone(), t.color.clone())) {
                    self.take(&id, &color, at);
                }
            }
        }
    }

    /// Goes back to the position before the last change, or on again.
    fn step(&mut self, back: bool) {
        self.queue.clear();
        self.asking = None;
        self.problem = None;
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(next) = from.pop() else {
            return;
        };
        let shown = Beat::Lay(Box::new(next.state.clone()));
        to.extend(self.laid.replace(next));
        self.forget_gone();
        self.show(vec![(0.0, shown)]);
    }

    /// Has the piece chosen do something.
    fn play_scene(&mut self, scene: &Scene) {
        let (Some(laid), Some(piece), Some(at)) = (&self.laid, &self.actor, &self.at) else {
            return;
        };
        let actor = Actor {
            piece: piece.clone(),
            at: at.clone(),
        };
        let real = Beat::Lay(Box::new(laid.state.clone()));
        let beats = scenes::play(&laid.state, &actor, scene);
        // What is still shown may be another scene's.
        let first = (!matches!(beats.first(), Some(Beat::Lay(_)))).then_some((0.0, real));
        let rest = beats.into_iter().enumerate().map(|(i, beat)| {
            let still = match beat {
                Beat::Lay(_) if i == 0 => 0.0,
                Beat::Lay(_) => AFTER,
                _ => BEFORE,
            };
            (still, beat)
        });
        let beats = first.into_iter().chain(rest).collect();
        self.show(beats);
    }

    /// Reads again what positions are kept.
    pub fn read_kept(&mut self) {
        self.kept = saved::folder().map(|f| saved::all(&f)).unwrap_or_default();
        self.deleting = None;
    }

    /// Keeps the position under the name typed.
    fn save(&mut self, game_name: &str) {
        let Some(laid) = &self.laid else { return };
        if self.name.trim().is_empty() {
            self.note = Some("Give it a name first.".into());
            return;
        }
        let game = (laid.game_def_id.as_str(), game_name);
        let kept = Kept::new(&self.name, game, laid.seat, laid.position.clone());
        let done = saved::folder()
            .ok_or_else(|| std::io::Error::other("this client keeps nothing"))
            .and_then(|folder| saved::save(&folder, &kept));
        self.note = Some(match done {
            Ok(_) => format!("Saved as \"{}\".", kept.name),
            Err(e) => format!("It could not be saved: {e}."),
        });
        self.read_kept();
    }

    /// The things of another color are listed: what is in hand is that color's of the same kind, and
    /// nothing where it has none.
    fn show_whose(&mut self, color: &str) {
        self.whose = Some(color.to_string());
        if let Tool::Put { thing, .. } = &self.tool {
            let has = |k: &ArrangeKit| k.things.iter().any(|t| t.id == *thing && t.color == color);
            self.tool = if self.kit().is_some_and(has) {
                Tool::Put {
                    thing: thing.clone(),
                    color: color.to_string(),
                }
            } else {
                Tool::Choose
            };
        }
    }

    /// The game to start from the position: the player in the seat chosen, and a bot in each other,
    /// or the player in all.
    fn game(&self, seats: &[u32], bot: Option<&str>) -> Option<GameSettings> {
        let laid = self.laid.as_ref()?;
        let mine = seats
            .iter()
            .copied()
            .find(|s| *s == self.play_as)
            .or(seats.first().copied())?;
        let others = seats.iter().copied().filter(|s| *s != mine);
        let (also, bots) = match bot {
            None => (others.collect(), Default::default()),
            Some(bot) => (vec![], others.map(|s| (s, bot.to_string())).collect()),
        };
        Some(GameSettings {
            game_def_id: laid.game_def_id.clone(),
            seat: Some(mine),
            also,
            bots,
            start_state: Some(laid.position.clone()),
            start_seat: Some(laid.seat),
            ..Default::default()
        })
    }
}

fn change(what: ArrangeWhat, thing: &str, color: &str, at: &str) -> ArrangeChange {
    ArrangeChange {
        what,
        thing: thing.to_string(),
        color: color.to_string(),
        at: at.to_string(),
        ..Default::default()
    }
}

/// The moves of a fight are counted from one, as those of a game that begins with it: at a table that
/// has been told of `base` things already they are counted on from there, with the entries of the log
/// that tells of each by its number.
fn counted_on(event: &mut Event, base: u64) {
    let Event::Move {
        seq,
        state,
        impulse,
        ..
    } = event
    else {
        return;
    };
    *seq += base;
    *impulse += base;
    state.move_seq += base;
    state.ply += base;
    let log = state
        .state
        .ext
        .get_mut("log")
        .and_then(|l| l.as_array_mut());
    for entry in log.into_iter().flatten() {
        if let Some(ply) = entry.get("ply").and_then(|p| p.as_u64()) {
            entry["ply"] = (ply + base).into();
        }
    }
}

/// Sends what is asked, and shows what is to be shown.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn run(
    mut commands: Commands,
    time: Res<Time>,
    net: Res<Net>,
    mut watch: ResMut<WatchStatus>,
    mut room: ResMut<TestRoom>,
    (mut paced, pace): (Option<ResMut<Paced>>, Option<Res<MovePace>>),
    moment: Option<Res<Moment>>,
    pieces: Query<(Entity, &PieceAt)>,
    screen: Option<ResMut<MainScreen>>,
    mut still: Local<f32>,
) {
    let id = watch.id();
    if room.watch.is_none() {
        return;
    }
    if room.watch != Some(id) || !watch.is_watching() {
        room.leave();
        // The main screen shows what it was opened from.
        if let Some(mut screen) = screen {
            screen.games = GamesView::TestRoom;
        }
        return;
    }
    if room.asking.is_none()
        && !room.queue.is_empty()
        && let Some(request) = room.next_request()
    {
        net.send(request);
    }
    // Its table comes once the game's look is here.
    let Some(table) = watch.bypass_change_detection().table.as_mut() else {
        return;
    };
    // What follows is no news to the panel.
    let room = room.bypass_change_detection();
    if std::mem::take(&mut room.cut) {
        if let Some(paced) = paced.as_deref_mut() {
            paced.forget(id);
        }
        table.end_stages();
        *still = 0.0;
    }
    let busy = moment.is_some_and(|m| m.plays || m.fresh || m.staged)
        || table.staged().is_some()
        || paced.as_ref().is_some_and(|p| p.waiting() > 0 || p.held());
    *still = if busy {
        0.0
    } else {
        *still + time.delta_secs()
    };
    room.plays = busy || !room.beats.is_empty();
    let Some((wait, _)) = room.beats.front() else {
        return;
    };
    if *still < *wait {
        return;
    }
    let (_, beat) = room.beats.pop_front().expect("there is one");
    *still = 0.0;
    match beat {
        Beat::Lay(position) => {
            table.lay(*position);
            watch.set_changed();
        }
        Beat::Tell(position, played) => {
            let n = table.counted() + 1;
            table.seq = Some(n - 1);
            table.apply(&Event::Move {
                seq: n,
                state: GameState {
                    move_seq: n,
                    ply: n,
                    ..at_rest(*position)
                },
                by: None,
                impulse: n,
                made_for: false,
                played: *played,
            });
            // Nobody's last move is marked.
            table.last_move = None;
            watch.set_changed();
        }
        Beat::Go(selections) => {
            let first = table.counted() + 1;
            table.seq = Some(first - 1);
            for (n, (position, played)) in (first..).zip(selections) {
                table.apply(&Event::Move {
                    seq: n,
                    state: GameState {
                        move_seq: n,
                        ply: n,
                        ..at_rest(position)
                    },
                    by: None,
                    impulse: first,
                    made_for: false,
                    played,
                });
            }
            table.last_move = None;
            watch.set_changed();
        }
        Beat::Clip(actor, moment) => {
            let its = |(_, p): &(Entity, &PieceAt)| p.cell == actor.at && p.piece == actor.piece;
            if let Some((entity, _)) = pieces.iter().find(its) {
                commands.entity(entity).insert(crate::rig::Play(moment));
            }
        }
        Beat::Fight(moves) => {
            let base = table.counted();
            table.seq = Some(base);
            let pace = pace.map_or(Pace::Off, |p| p.0);
            for data in moves {
                match Event::of_move(data) {
                    Ok(mut event) => {
                        counted_on(&mut event, base);
                        net::tell(&mut watch, &net, paced.as_deref_mut(), pace, event);
                    }
                    Err(e) => warn!("a move of the fight cannot be read: {e}"),
                }
            }
        }
    }
}

/// The positions the test room lights on the board (`board::show_turn`): the area chosen, and with
/// something in hand the one a click would put it in.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct RoomAim(pub BTreeSet<String>);

fn aim(
    room: Res<TestRoom>,
    watch: Res<WatchStatus>,
    hovering: Res<Hovering>,
    pressed: Res<Pressed>,
    mut aim: ResMut<RoomAim>,
) {
    let mut lit = BTreeSet::new();
    if room.is_open(watch.id()) && watch.table.is_some() {
        lit.extend(room.at.clone().filter(|_| !room.plays));
        let carried = pressed.0.as_ref().is_some_and(|p| p.carries.is_some());
        if carried || matches!(room.tool, Tool::Put { .. }) {
            lit.extend(hovering.0.clone());
        }
    }
    aim.set_if_neq(RoomAim(lit));
}

/// What was clicked at a position.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Clicked {
    Piece(PieceOnBoard),
    Badge(String),
}

/// The button is down on a position.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Press {
    pointer: PointerId,
    at: String,
    on: Option<Clicked>,
    /// The piece a drag from there moves.
    carries: Option<PieceOnBoard>,
}

#[derive(Resource, Debug, Default)]
struct Pressed(Option<Press>);

fn on_press(
    press: On<PointerPress>,
    spots: Query<(&Spot, Option<&PieceAt>, Option<&BadgeAt>)>,
    watch: Res<WatchStatus>,
    room: Option<Res<TestRoom>>,
    menu: Option<Res<EscapeMenu>>,
    mut pressed: ResMut<Pressed>,
) {
    if press.button != PointerButton::Primary
        || !room.as_ref().is_some_and(|r| r.is_open(watch.id()))
        || !escape_menu::closed(menu.as_deref())
    {
        return;
    }
    let Ok((spot, piece, badge)) = spots.get(press.entity) else {
        return;
    };
    let choosing = room.is_some_and(|r| r.tool == Tool::Choose);
    pressed.0 = Some(Press {
        pointer: press.pointer.id,
        at: spot.0.clone(),
        on: piece
            .map(|p| Clicked::Piece(p.piece.clone()))
            .or(badge.map(|b| Clicked::Badge(b.key.clone()))),
        carries: piece.filter(|_| choosing).map(|p| p.piece.clone()),
    });
}

/// The button is let go: on the position it went down on it is a click there, on another it moves the
/// piece it went down on.
fn let_go(
    mut inputs: MessageReader<PointerInput>,
    hovering: Res<Hovering>,
    watch: Res<WatchStatus>,
    globe: Option<Res<globe::Hold>>,
    mut pressed: ResMut<Pressed>,
    mut room: ResMut<TestRoom>,
) {
    // A globe that was turned was not clicked.
    if (pressed.0.as_ref()).is_some_and(|p| globe.is_some_and(|g| g.turns_with(p.pointer))) {
        pressed.0 = None;
    }
    let Some(pointer) = pressed.0.as_ref().map(|p| p.pointer) else {
        inputs.clear();
        return;
    };
    let up = inputs.read().any(|i| {
        i.pointer_id == pointer
            && matches!(i.action, PointerAction::Release(PointerButton::Primary))
    });
    // Every input is read, so none is left for the next press.
    inputs.clear();
    if !up {
        return;
    }
    let press = pressed.0.take().expect("a press");
    if !room.is_open(watch.id()) {
        return;
    }
    match (&hovering.0, &press.carries) {
        (Some(over), _) if *over == press.at => room.click(&press.at, press.on.as_ref()),
        (Some(over), Some(piece)) => room.carry(piece, &press.at, over),
        _ => {}
    }
}

/// Says whether a click on the board under the pointer would do something (`cursor.rs`).
fn sense(
    under: Res<Under>,
    spots: Query<(&Spot, Has<PieceAt>, Has<BadgeAt>)>,
    (watch, room): (Res<WatchStatus>, Res<TestRoom>),
    mut takes: ResMut<Takes>,
) {
    if !room.is_open(watch.id()) || under.ui {
        return;
    }
    let Some((_, piece, badge)) = under.chain.iter().find_map(|e| spots.get(*e).ok()) else {
        return;
    };
    // There may be nothing there to take off.
    let nothing = matches!(room.tool, Tool::TakeOff) && !piece && !badge;
    takes.set_if_neq(Takes(!nothing));
}

/// Every position of the board is one to go to with a controller's pad.
fn locate(
    (watch, room): (Res<WatchStatus>, Res<TestRoom>),
    (places, zoom): (Places, Option<Res<MapZoom>>),
    mut located: ResMut<Located>,
) {
    let Some(table) = watch.table.as_ref().filter(|_| room.is_open(watch.id())) else {
        return;
    };
    let ids = table.info.board.positions.iter().map(|p| p.id.as_str());
    let at = ids.filter_map(|id| Some(places.position(id)?.0));
    let drawn = at.filter_map(|at| match &zoom {
        Some(zoom) => Some(zoom.on_table(at)).filter(|at| zoom.is_seen(*at)),
        None => Some(at),
    });
    located.at.extend(drawn);
}

fn on_room_action(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    mut watch: ResMut<WatchStatus>,
    mut status: ResMut<ServerStatus>,
    mut new_game: ResMut<NewGame>,
    mut room: ResMut<TestRoom>,
) {
    let Ok(Action::Room(act)) = actions.get(activate.entity) else {
        return;
    };
    let set_up = |new_game: &mut NewGame, def_id: &str, name: &str| {
        new_game.form = Some(Form::for_test_room(def_id, name));
        net.send(Request::Setup {
            game_def_id: def_id.to_string(),
        });
    };
    let info = watch.table.as_ref().map(|t| &t.info);
    match act {
        RoomAct::SetUp { def_id, name } => set_up(&mut new_game, def_id, name),
        RoomAct::Enter => {
            let Some(form) = &new_game.form else { return };
            if let Some(start) = form.room() {
                room.form = Some(form.clone());
                enter(&net, &mut watch, start);
            }
        }
        RoomAct::Return => {
            if let Some(start) = room.left.clone() {
                enter(&net, &mut watch, start);
            }
        }
        RoomAct::Page(page) => {
            room.page = *page;
            if *page == Page::Saved {
                room.read_kept();
                room.note = None;
            }
        }
        RoomAct::Tool(tool) => {
            // What is in hand is put away by another click on it.
            room.tool = if room.tool == *tool {
                Tool::Choose
            } else {
                tool.clone()
            };
        }
        RoomAct::Whose(color) => room.show_whose(color),
        RoomAct::Values(seat) => room.values = *seat,
        RoomAct::More { thing, color } => {
            if let Some(at) = room.at.clone() {
                room.put(thing, color, &at);
            }
        }
        RoomAct::Fewer { thing, color } => {
            if let Some(at) = room.at.clone() {
                room.take(thing, color, &at);
            }
        }
        RoomAct::Set {
            setting,
            seat,
            value,
        } => {
            // Shown as set at once: a value is stepped on faster than the server answers.
            let mut kit = room.laid.iter_mut().flat_map(|l| &mut l.kit.settings);
            if let Some(s) = kit.find(|s| s.id == *setting && s.seat == *seat) {
                s.value = *value;
            }
            let set = ArrangeChange {
                what: ArrangeWhat::Set,
                setting: setting.clone(),
                seat: (*seat != 0).then_some(*seat),
                value: *value,
                ..Default::default()
            };
            room.ask(vec![set], Shows::Laid);
        }
        RoomAct::Turn(seat) => {
            let turn = ArrangeChange {
                what: ArrangeWhat::Turn,
                seat: Some(*seat),
                ..Default::default()
            };
            room.ask(vec![turn], Shows::Laid);
        }
        RoomAct::Undo => room.step(true),
        RoomAct::Redo => room.step(false),
        RoomAct::Clear => {
            let clear = change(ArrangeWhat::Clear, "", "", "");
            room.ask(vec![clear], Shows::Laid);
        }
        RoomAct::StartAgain => room.ask_from(From::Start, vec![], Shows::Laid),
        RoomAct::Fight(id) => {
            let fight = ArrangeChange {
                what: ArrangeWhat::Fight,
                fight: id.clone(),
                ..Default::default()
            };
            room.ask(vec![fight], Shows::Fight(id.clone()));
        }
        RoomAct::FightAgain => {
            if let Some(Fought { id, before }) = room.fought.clone() {
                let from = From::Other(before.position.clone(), before.seat);
                let fight = ArrangeChange {
                    what: ArrangeWhat::Fight,
                    fight: id.clone(),
                    ..Default::default()
                };
                room.ask_from(from, vec![fight], Shows::Fight(id));
            }
        }
        RoomAct::Actor(piece) => room.actor = Some(piece.clone()),
        RoomAct::Scene(scene) => room.play_scene(scene),
        RoomAct::Save => {
            let name = info.map(|i| crate::families::plain_name(&i.name).to_string());
            room.save(&name.unwrap_or_default());
        }
        RoomAct::Load(path) => match saved::read(path) {
            // Of the same game it is another position here; of another, another room.
            Ok(kept)
                if room
                    .laid
                    .as_ref()
                    .is_some_and(|l| l.game_def_id == kept.game_def_id) =>
            {
                room.name.clone_from(&kept.name);
                room.named += 1;
                let from = From::Other(kept.position, kept.seat);
                room.ask_from(from, vec![], Shows::Laid);
            }
            Ok(kept) => enter(&net, &mut watch, kept.start()),
            Err(e) => room.note = Some(format!("It could not be read: {e}.")),
        },
        RoomAct::Deleting(path) => room.deleting = path.clone(),
        RoomAct::Delete(path) => {
            let gone = std::fs::remove_file(path);
            room.note = gone.err().map(|e| format!("It could not be deleted: {e}."));
            room.read_kept();
        }
        RoomAct::PlayAs(seat) => room.play_as = *seat,
        RoomAct::Play { alone } => {
            let Some(table) = &watch.table else { return };
            let seats: Vec<u32> = table.info.seats.iter().map(|s| s.seat).collect();
            let bot = pick_bot(&table.bots).filter(|_| !alone);
            if bot.is_none() && !alone {
                room.problem = Some("The server has no bots to play.".into());
                return;
            }
            if let Some(settings) = room.game(&seats, bot) {
                net::watch(&net, &mut watch, Target::Start(Box::new(settings)));
            }
        }
        RoomAct::AnotherMap => {
            let form = room.form.take();
            let whole = info.map(|i| (i.id.clone(), i.name.clone()));
            net::stop_watching(&net, &mut watch);
            net::reconnect(&net, &mut status);
            match (form, whole) {
                (Some(form), _) => new_game.form = Some(form),
                (None, Some((id, name))) => {
                    let base = id.split('~').next().unwrap_or(&id).to_string();
                    set_up(&mut new_game, &base, &name);
                }
                (None, None) => {}
            }
        }
    }
}

/// Whether the main screen's list of what there is to open has changed: never while one is open, when
/// the list is not seen.
pub fn lists_changed(room: Res<TestRoom>) -> bool {
    room.is_changed() && room.watch.is_none()
}

/// The positions kept are read as the main screen comes to show them.
fn read_as_shown(screen: Res<MainScreen>, mut room: ResMut<TestRoom>, mut shown: Local<bool>) {
    let now = screen.games == GamesView::TestRoom;
    if now && !*shown {
        room.read_kept();
    }
    *shown = now;
}

/// What `--test-room` opens: a position kept, where it names a file that holds one, or a game's own
/// start.
pub fn start_of(what: &str) -> RoomStart {
    let path = std::path::Path::new(what);
    if path.is_file() {
        match saved::read(path) {
            Ok(kept) => return kept.start(),
            Err(e) => error!("--test-room: the position cannot be read: {e}"),
        }
    }
    RoomStart {
        game_def_id: what.to_string(),
        ..Default::default()
    }
}

/// Opens a test room, in place of whatever is watched.
pub fn enter(net: &Net, watch: &mut WatchStatus, start: RoomStart) {
    net::watch(net, watch, Target::TestRoom(Box::new(start)));
}

/// What the scenes of the piece chosen are, as its game's look has them.
fn offered(room: &TestRoom, appearances: &Appearances) -> Vec<(String, Scene)> {
    let (Some(laid), Some(actor), Some(at)) = (&room.laid, &room.actor, &room.at) else {
        return Vec::new();
    };
    let badges = laid.state.badges().remove(at).unwrap_or_default();
    let named = |badge: &str| {
        room.thing_marked(badge)
            .map_or_else(|| badge.to_string(), |t| t.label.clone())
    };
    let look = appearances.for_game(&laid.game_def_id);
    scenes::of(look, &actor.piece, &badges, &room.here(), named)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::mpsc::Receiver;

    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::pointer::Location;
    use bevy::window::WindowRef;
    use serde_json::json;

    use super::*;
    use crate::net::session::test_room_code;
    use crate::table::Table;

    /// A position with a rider at the mill, `riders` of them, and what may be put, set and fought.
    pub(crate) fn laid(riders: usize, tide: i64) -> Arranged {
        let cells = json!({ "mill": vec![json!({"piece": "rider", "color": "red"}); riders] });
        serde_json::from_value(json!({
            "game_def_id": "g~x",
            "position": { "whole": [riders, tide] },
            "state": { "cells": cells, "ext": { "view": { "badges": { "mill": ["bridge"] } } } },
            "seat": 2,
            "kit": {
                "things": [
                    { "id": "rider", "label": "Rider", "color": "red", "piece": "rider",
                      "group": "Horse", "left": 3 },
                    { "id": "bridge", "label": "Bridge", "badge": "bridge", "group": "On the map" },
                ],
                "settings": [
                    { "id": "tide", "label": "Tide", "value": tide, "most": 30 },
                    { "id": "flag", "label": "Flag", "seat": 1, "value": 0, "most": 1 },
                ],
                "fights": [{ "id": "1:2:mill", "label": "Red attacks Blue", "at": "mill", "seat": 1 }],
            },
        }))
        .unwrap()
    }

    pub(crate) fn opened(at: Arranged) -> TestRoom {
        let mut room = TestRoom::default();
        room.opened(1, at);
        room
    }

    /// What it asks the server for next.
    fn asks(room: &mut TestRoom) -> Option<ArrangeRequest> {
        room.next_request().map(|r| match r {
            Request::Arrange { body, .. } => *body,
            _ => panic!("not that"),
        })
    }

    fn answer(room: &mut TestRoom, with: Arranged) {
        room.arranged(room.asked, Ok(Box::new(with)));
    }

    fn set(room: &mut TestRoom, value: i64) {
        let tide = ArrangeChange {
            what: ArrangeWhat::Set,
            setting: "tide".into(),
            value,
            ..Default::default()
        };
        room.ask(vec![tide], Shows::Laid);
    }

    /// A value stepped on faster than the server answers is asked for as it is last.
    #[test]
    fn one_change_is_asked_for_at_a_time() {
        let mut room = opened(laid(1, 0));
        room.put("rider", "red", "mill");
        let first = asks(&mut room).unwrap();
        assert_eq!(first.changes[0].what, ArrangeWhat::Put);
        assert_eq!(first.position, Some(laid(1, 0).position));
        assert_eq!(first.seat, Some(2));
        for value in 1..=3 {
            set(&mut room, value);
        }
        assert!(asks(&mut room).is_none(), "the first is not answered yet");
        answer(&mut room, laid(2, 0));
        let next = asks(&mut room).unwrap();
        assert_eq!(next.position, Some(laid(2, 0).position), "of the new one");
        assert_eq!(next.changes.len(), 1);
        assert_eq!(next.changes[0].value, 3);
        answer(&mut room, laid(2, 3));
        assert!(asks(&mut room).is_none());
    }

    #[test]
    fn what_the_server_refuses_is_said_and_what_was_to_follow_is_not_asked() {
        let mut room = opened(laid(1, 0));
        room.put("rider", "red", "mill");
        room.put("rider", "red", "ford");
        asks(&mut room).unwrap();
        let refused = Problem::Refused {
            status: 400,
            message: "There are no more of them.".into(),
        };
        room.arranged(room.asked, Err(refused));
        assert_eq!(room.problem.as_deref(), Some("There are no more of them."));
        assert!(asks(&mut room).is_none());
        assert_eq!(room.laid, Some(laid(1, 0)));
        // An answer to another than the last asked is no answer.
        answer(&mut room, laid(2, 0));
        assert_eq!(room.laid, Some(laid(1, 0)));
        // The next thing asked is a new start.
        room.put("rider", "red", "mill");
        assert!(room.problem.is_none());
    }

    #[test]
    fn undo_goes_back_and_redo_on_again() {
        let mut room = opened(laid(1, 0));
        for riders in 2..=3 {
            room.put("rider", "red", "mill");
            asks(&mut room).unwrap();
            answer(&mut room, laid(riders, 0));
        }
        room.step(true);
        assert_eq!(room.laid, Some(laid(2, 0)));
        room.step(true);
        room.step(true);
        assert_eq!(room.laid, Some(laid(1, 0)), "no further than the first");
        room.step(false);
        assert_eq!(room.laid, Some(laid(2, 0)));
        // What is changed from there is where it goes on: nothing is before it any more.
        room.put("rider", "red", "mill");
        asks(&mut room).unwrap();
        answer(&mut room, laid(5, 0));
        room.step(false);
        assert_eq!(room.laid, Some(laid(5, 0)));
        room.step(true);
        assert_eq!(room.laid, Some(laid(2, 0)));
    }

    /// An answer on its way when the player goes back would bring back what they left.
    #[test]
    fn an_answer_after_undo_changes_nothing() {
        let mut room = opened(laid(1, 0));
        room.put("rider", "red", "mill");
        asks(&mut room).unwrap();
        answer(&mut room, laid(2, 0));
        room.put("rider", "red", "mill");
        asks(&mut room).unwrap();
        room.step(true);
        answer(&mut room, laid(3, 0));
        assert_eq!(room.laid, Some(laid(1, 0)));
    }

    #[test]
    fn a_click_does_what_is_in_hand() {
        let rider = Clicked::Piece(PieceOnBoard {
            piece: "rider".into(),
            color: "red".into(),
        });
        let mut room = opened(laid(1, 0));
        room.click("ford", None);
        assert_eq!((room.at.as_deref(), &room.actor), (Some("ford"), &None));
        room.click("mill", None);
        assert!(room.actor.is_some(), "the only kind there");
        assert!(room.queue.is_empty(), "nothing was changed");

        room.tool = Tool::TakeOff;
        room.click("mill", Some(&rider));
        room.click("mill", Some(&Clicked::Badge("bridge".into())));
        room.click("mill", None);
        let taken: Vec<_> = (room.queue.iter())
            .map(|a| (a.changes[0].what, a.changes[0].thing.as_str()))
            .collect();
        let take = ArrangeWhat::Take;
        assert_eq!(taken, [(take, "rider"), (take, "bridge")]);

        room.queue.clear();
        room.tool = Tool::Put {
            thing: "bridge".into(),
            color: String::new(),
        };
        room.click("ford", None);
        let put = &room.queue[0].changes[0];
        assert_eq!((put.what, put.at.as_str()), (ArrangeWhat::Put, "ford"));
    }

    #[test]
    fn what_is_in_hand_is_of_the_color_chosen() {
        let put = |color: &str| Tool::Put {
            thing: "rider".into(),
            color: color.into(),
        };
        let mut at = laid(1, 0);
        let blue = ArrangeThing {
            color: "blue".into(),
            ..at.kit.things[0].clone()
        };
        at.kit.things.push(blue);
        let mut room = opened(at);
        room.show_whose("blue");
        assert_eq!(room.tool, Tool::Choose);
        room.tool = put("red");
        room.show_whose("blue");
        assert_eq!(room.tool, put("blue"));
        room.show_whose("");
        assert_eq!(room.tool, Tool::Choose, "nobody has a rider");
        room.tool = Tool::TakeOff;
        room.show_whose("red");
        assert_eq!(room.tool, Tool::TakeOff);
    }

    #[test]
    fn a_game_begins_with_the_position_and_whose_turn_it_is() {
        let mut room = opened(laid(1, 0));
        room.play_as = 3;
        let game = room.game(&[1, 2, 3], Some("mcts")).unwrap();
        assert_eq!(game.game_def_id, "g~x");
        assert_eq!((game.seat, game.start_seat), (Some(3), Some(2)));
        assert_eq!(game.bots.keys().copied().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(game.start_state, Some(laid(1, 0).position));
        let alone = room.game(&[1, 2, 3], None).unwrap();
        assert!(alone.bots.is_empty());
        assert_eq!(alone.also, [1, 2]);
    }

    /// A client in the test room, with what it asks of the server.
    fn app() -> (App, Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut table = crate::table::tests::table(4);
        let mut watch = WatchStatus::default();
        let id = watch.start_for_test();
        table.room_code = test_room_code(id);
        table.lay(laid(1, 0).state);
        watch.table = Some(table);
        let mut room = TestRoom::default();
        room.opened(id, laid(1, 0));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .insert_resource(watch)
            .insert_resource(room)
            .init_resource::<Paced>()
            .init_resource::<Pressed>()
            .init_resource::<Hovering>()
            .init_resource::<RoomAim>()
            .add_message::<PointerInput>()
            .add_systems(Update, (run, let_go, aim).chain());
        app.update();
        (app, requests)
    }

    fn room(app: &mut App) -> Mut<'_, TestRoom> {
        app.world_mut().resource_mut::<TestRoom>()
    }

    fn table(app: &App) -> &Table {
        let watch = app.world().resource::<WatchStatus>();
        watch.table.as_ref().unwrap()
    }

    #[test]
    fn a_piece_put_down_is_told_to_the_table_as_a_move() {
        let (mut app, requests) = app();
        let before = table(&app).counted();
        room(&mut app).put("rider", "red", "mill");
        app.update();
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::Arrange { watch: 1, .. })
        ));
        answer(&mut room(&mut app), laid(2, 0));
        app.update();
        let now = table(&app);
        assert_eq!(now.state.state.cells["mill"].len(), 2);
        let (seq, played) = now.played.as_ref().unwrap();
        assert_eq!((*seq, played.to.as_str()), (before + 1, "mill"));
        assert_eq!(now.state.move_seq, before + 1, "one move on");
        assert!(now.last_move.is_none(), "and nobody's last");

        // Gone back from, it is simply not there.
        room(&mut app).step(true);
        app.update();
        let now = table(&app);
        assert_eq!(now.state.state.cells["mill"].len(), 1);
        assert!(now.played.is_none());
        assert!(now.counted() > before + 1);
    }

    /// The moves of a fight come numbered from one, whatever the table was told before.
    #[test]
    fn a_fight_is_told_move_by_move_and_its_end_laid() {
        let moved = |seq: u64, riders: usize| {
            json!({
                "seq": seq, "ply": 1, "seat": 1, "ends_impulse": seq == 2, "status": "active",
                "state": { "cells": { "mill": vec![json!({"piece": "rider", "color": "red"}); riders] },
                           "ext": { "log": [{ "ply": seq, "lines": ["It goes on."] }] } },
            })
        };
        let (mut app, _requests) = app();
        let before = table(&app).counted();
        let fight = change(ArrangeWhat::Fight, "", "", "");
        room(&mut app).ask(vec![fight], Shows::Fight("1:2:mill".into()));
        app.update();
        let mut end = laid(4, 0);
        end.moves = vec![moved(1, 2), moved(2, 3)];
        answer(&mut room(&mut app), end);
        for (wait, _) in &mut room(&mut app).beats {
            *wait = 0.0;
        }
        app.update();
        app.update();
        let now = table(&app);
        assert_eq!(
            now.state.state.cells["mill"].len(),
            3,
            "all of it at once: no pace"
        );
        // The position it begins from was laid first, and is one of what is counted.
        assert_eq!(now.played.as_ref().unwrap().0, before + 3);
        assert_eq!(now.state.state.ext["log"][0]["ply"], before + 3);
        app.update();
        assert_eq!(table(&app).state.state.cells["mill"].len(), 4);
        // It can be had again, from where it began.
        let room = room(&mut app);
        assert_eq!(
            room.fought.as_ref().unwrap().before.position,
            laid(1, 0).position
        );
        assert!(room.laid.as_ref().unwrap().moves.is_empty());
    }

    #[test]
    fn a_piece_let_go_over_another_position_goes_there() {
        let (mut app, requests) = app();
        let release = || {
            let location = Location {
                target: NormalizedRenderTarget::Window(
                    WindowRef::Primary
                        .normalize(Some(Entity::PLACEHOLDER))
                        .unwrap(),
                ),
                position: Vec2::ZERO,
            };
            let up = PointerAction::Release(PointerButton::Primary);
            PointerInput::new(PointerId::Mouse, location, up)
        };
        let rider = PieceOnBoard {
            piece: "rider".into(),
            color: "red".into(),
        };
        let press = Press {
            pointer: PointerId::Mouse,
            at: "mill".into(),
            on: Some(Clicked::Piece(rider.clone())),
            carries: Some(rider.clone()),
        };
        app.world_mut().resource_mut::<Pressed>().0 = Some(press.clone());
        app.world_mut().resource_mut::<Hovering>().0 = Some("ford".into());
        app.update();
        assert!(requests.try_recv().is_err(), "not while it is held");
        let lit = &app.world().resource::<RoomAim>().0;
        assert!(lit.contains("ford"), "where it would go");
        app.world_mut().write_message(release());
        app.update();
        app.update();
        let Ok(Request::Arrange { body, .. }) = requests.try_recv() else {
            panic!("the move is asked for");
        };
        let moved = &body.changes[0];
        assert_eq!(moved.what, ArrangeWhat::Move);
        assert_eq!((moved.at.as_str(), moved.to.as_str()), ("mill", "ford"));
        answer(&mut room(&mut app), laid(1, 0));
        app.update();

        // Let go where it stood, it is chosen; off the board, nothing.
        for (over, chosen) in [(None, "ford"), (Some("mill"), "mill")] {
            app.world_mut().resource_mut::<Pressed>().0 = Some(press.clone());
            app.world_mut().resource_mut::<Hovering>().0 = over.map(String::from);
            app.world_mut().write_message(release());
            app.update();
            assert_eq!(room(&mut app).at.as_deref(), Some(chosen));
        }
        app.update();
        assert!(requests.try_recv().is_err());
        assert_eq!(room(&mut app).actor, Some(rider));

        // A press that turned the globe that position is chooses nothing.
        app.insert_resource(globe::Hold::turning_for_test(PointerId::Mouse));
        app.world_mut().resource_mut::<Pressed>().0 = Some(Press {
            at: "ford".into(),
            ..press
        });
        app.world_mut().resource_mut::<Hovering>().0 = Some("ford".into());
        app.update();
        app.world_mut().write_message(release());
        app.update();
        assert_eq!(room(&mut app).at.as_deref(), Some("mill"));
    }

    #[test]
    fn a_room_left_is_forgotten_but_for_what_was_kept() {
        let (mut app, _requests) = app();
        room(&mut app).form = Some(Form::for_test_room("g", "A game"));
        room(&mut app).put("rider", "red", "mill");
        app.update();
        answer(&mut room(&mut app), laid(2, 0));
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        app.update();
        let mut room = room(&mut app);
        assert!(room.watch.is_none() && room.laid.is_none());
        assert!(room.form.is_some());
        let left = room
            .left
            .clone()
            .expect("what was made can be come back to");
        assert_eq!(left.position, Some(laid(2, 0).position));
        assert_eq!((left.game_def_id.as_str(), left.seat), ("g~x", Some(2)));
        // Another in which nothing is done leaves nothing.
        room.opened(7, laid(9, 0));
        room.leave();
        assert_eq!(room.left, Some(left));
    }
}
