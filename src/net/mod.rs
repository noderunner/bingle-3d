//! The connection to a Bingle server.
//!
//! All network I/O happens on one thread of its own, with blocking calls, so no Bevy system ever
//! waits on the network. Systems send it [`Request`]s; it answers with what happened, which
//! [`poll_network`] turns into the [`ServerStatus`] and [`WatchStatus`] resources the screens draw
//! from.
//!
//! A game this client plays a seat of is watched too: its turn ([`crate::play::Turn`]) lives
//! beside the table in [`WatchStatus`], and asks for the legal selections and sends the move
//! through the same thread.
//!
//! While a game is watched, its WebSocket is read in the same loop, with a short timeout
//! ([`socket::POLL`]), so requests are still answered in between and there is still one thread.
//! So is the signed-in account's own socket (`/ws-dm`), which says when its friends list changes;
//! and while an account is signed in, the thread tells the server every minute that it is here,
//! so that its friends see it online.
//!
//! A game's look from the server is fetched in the same loop, a range of a file at a time
//! (`downloads::fetch`), whenever there is no request to answer.

mod again;
pub mod api;
pub mod past;
pub mod server_url;
pub mod session;
pub mod socket;
pub mod tls;

pub use again::AgainRun;
pub use past::LookBack;

use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use bevy::input_focus::InputFocus;
use bevy::prelude::*;

use crate::banners::ConfirmTurns;
use crate::config::Store;
use crate::pace::{CAP, Cap, Pace, Pacer, TIMED_CAP};
use crate::play::{Outcome, Turn};
use crate::table::{Step, Table};
use api::{
    AccountEvent, BotInfo, ChatLine, DirectCall, DirectMessage, DirectRead, DirectSignal,
    DirectThread, Event, FriendSettings, FriendsList, GameInfo, GameSeat, GameState, IceServer,
    OpenGame, OwnGame, Selections, VoiceEvent, VoicePeer,
};
use std::collections::BTreeMap;

use crate::call::DirectCalling;
use crate::downloads::Downloads;
use crate::downloads::cache::Cache;
use crate::downloads::fetch::Fetcher;
use crate::friends::{self, Friends};
use crate::login::{LoginScreen, Screen};
use crate::new_game::NewGame;
use crate::sign_in::Signing;
use crate::voice_chat::VoiceChat;
use session::{Code, Listed, Opened, Problem, Session, SignIn, Snapshot};
use socket::Socket;
use tls::Fingerprint;

pub struct NetPlugin {
    /// A server for this run, in place of the configured one.
    pub server: Option<String>,
    /// Skip the login screen this run (the command line asked for something on the server),
    /// or show it whatever the config says (`--sign-in`).
    pub start: Start,
    /// A server's setup file named on the command line (`setup.rs`); one beside the program is
    /// taken without being named.
    pub setup: Option<std::path::PathBuf>,
    /// The link the run was started from (`--link`), or why it was refused.
    pub link: Option<Result<crate::link::Link, crate::link::LinkError>>,
}

/// Where a run starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// As the config says: the main screen if it logs in by itself, else the login screen.
    AsConfigured,
    /// On the main screen, with what is kept.
    StraightIn,
    /// On the login screen.
    Login,
}

/// Where the moves that waited are shown (`pace.rs`): whoever reads what the table shows of the
/// move shown last in the same frame does so after this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Released;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        let mut store = Store::load(Store::default_dir());
        let mut notices = store.problems().to_vec();
        // A server's setup file says which server and who to be there, before anything connects.
        let setup = crate::setup::take(&mut store, self.setup.as_deref());
        notices.extend(setup.notices);
        // A link is set aside when a setup file was taken, which says who to be as well.
        let link = match self.link.clone() {
            Some(Err(why)) => {
                notices.push(format!(
                    "The link this client was opened with was refused: {why}."
                ));
                None
            }
            Some(Ok(_)) if setup.taken => {
                notices.push(
                    "The link was not used, since a setup file was taken in: open it again.".into(),
                );
                None
            }
            Some(Ok(link)) => {
                let used = store.has_used(&link.server.origin());
                Some(crate::link_open::LinkOpen::new(link, used))
            }
            None => None,
        };
        for notice in &notices {
            warn!("{notice}");
        }
        // Its server is the run's: its sign-in code is good nowhere else.
        // A link's server is the run's once it is one this client has used; one never used
        // is asked about first, and nothing is sent there until then (`link_open.rs`).
        let link_server = link
            .as_ref()
            .filter(|open| open.used)
            .map(crate::link_open::LinkOpen::address);
        let server = if setup.taken {
            if self.server.is_some() {
                warn!("--server is left aside: the setup file names the server");
            }
            None
        } else if link.is_some() {
            link_server.as_deref()
        } else {
            self.server.as_deref()
        };
        let auto_login = store.config.auto_login;
        // Where the table stands is the scene's to build; the config is this thread's to keep.
        app.insert_resource(crate::environment::Kept(store.config.environment.clone()))
            .insert_resource(crate::frame_pace::Kept {
                max_fps: store.config.max_fps,
                vr_refresh_rate: store.config.vr_refresh_rate,
            })
            .insert_resource(crate::window_rests::Kept(
                crate::window_rests::Shows::asked(store.config.vr_window, store.config.vr_mirror),
            ))
            .insert_resource(crate::vr_trades::Kept(store.config.vr_trade.clone()))
            .insert_resource(crate::display::Kept {
                fullscreen: store.config.fullscreen,
                resolution: store.config.resolution.as_deref().and_then(|r| {
                    let size = crate::display::parse(r);
                    if size.is_none() {
                        warn!("config.toml: resolution {r:?} is not a size like 1920x1080");
                    }
                    size
                }),
            });
        let c = &store.config;
        let (graphics, problems) = crate::graphics::Graphics::read(
            c.ambient_occlusion.as_deref(),
            c.anti_aliasing.as_deref(),
            c.depth_of_field,
            c.bloom,
            c.shadows.as_deref(),
            c.contact_shadows,
            c.still_pieces,
        );
        for problem in &problems {
            warn!("{problem}");
        }
        let (controller, problems) = crate::gamepad::Controller::read(&c.controller);
        for problem in &problems {
            warn!("config.toml: {problem}");
        }
        app.insert_resource(controller);
        app.insert_resource(crate::graphics::Kept(graphics))
            .insert_resource(crate::chess_clock::Kept(store.config.chess_clock))
            .insert_resource(crate::banners::Kept(store.config.banners))
            .insert_resource(crate::follow::Kept(store.config.camera_follows))
            .insert_resource(crate::status_board::collapse::Kept(
                store.config.panel_collapsed,
            ))
            .insert_resource(crate::awakening::Kept(store.config.atmospheric_awakening))
            .insert_resource(crate::other_layout::Kept(
                store.config.other_layouts.clone(),
            ))
            .insert_resource(crate::banners::ConfirmTurns(
                store.config.confirm_turns.unwrap_or(false),
            ))
            .insert_resource(crate::vr_hud::Kept {
                shown: store.config.hud,
                reach: store.config.hud_reach,
            })
            .insert_resource(crate::hand_slate::Kept(store.config.vr_slate_size))
            .insert_resource(crate::table_size::Kept(store.config.vr_table_size))
            .insert_resource(crate::globe::Kept(store.config.vr_globe))
            .insert_resource(crate::slab_tooltip::ActionTips::from_word(
                store.config.vr_action_tips.as_deref(),
            ))
            .insert_resource(MovePace(Pace::from_word(store.config.move_pace.as_deref())))
            .insert_resource(crate::ambience::Ambience(
                crate::ambience::Level::from_word(store.config.ambience.as_deref()),
            ))
            .insert_resource(crate::music::MusicOn(store.config.music.unwrap_or(true)))
            .insert_resource(crate::music::MusicVolume::kept(store.config.music_volume));
        // The games the private folder has a look for are shown, though the server marks them
        // private (`appearance.rs` reads the folder before this).
        let private_looks = app
            .world()
            .get_resource::<crate::appearance::Appearances>()
            .map(|a| a.private_games())
            .unwrap_or_default();
        let session = Session::new(server, store).with_private_looks(private_looks);
        let status = ServerStatus {
            server: session.server(),
            connection: Connection::Connecting,
            notices,
            retry_in: None,
        };
        let mut login = LoginScreen::new(&session.server(), auto_login);
        let net = Net::spawn(session);
        let straight_in = match self.start {
            Start::AsConfigured => auto_login,
            Start::StraightIn => true,
            Start::Login => false,
        };
        let screen = if let Some(open) = link {
            // Through the login screen's check: once it is good, the link goes on.
            if open.stage == crate::link_open::Stage::Probing {
                login.probe(&net, true);
            }
            app.insert_resource(open);
            Screen::Login
        } else if let Some(pending) = setup.pending {
            // The file's sign-in code is spent first, from the login screen: signed in, the
            // main screen follows; refused, the player is where they can sign in.
            info!("signing in with the setup file's code");
            login.entering = true;
            // Kept once signed in, with the rest of what the login screen remembers.
            login.auto_login = true;
            net.send(Request::SetupSignIn {
                code: pending.code,
                file: pending.file,
            });
            login.probe(&net, true);
            Screen::Login
        } else if straight_in {
            net.send(Request::Connect);
            Screen::Main
        } else {
            login.probe(&net, true);
            Screen::Login
        };
        app.insert_resource(net)
            .insert_resource(screen)
            .insert_resource(login)
            .insert_resource(status)
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .init_resource::<Paced>()
            .init_resource::<again::AgainRun>()
            .init_resource::<LookBack>()
            .add_systems(PreUpdate, poll_network)
            .add_systems(
                Update,
                (
                    (retry_later, refresh_now, refresh_games).run_if(on_main),
                    rewatch_later,
                    (show_the_rest, release_moves).chain().in_set(Released),
                    (again::end_on_input, again::advance, ask_moves, past::keep).chain(),
                ),
            );
    }
}

/// What a screen can ask of the network thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Connect, or connect again: index, version, guest key, games.
    Connect,
    /// The player has looked at this certificate's fingerprint and says it is the server's.
    Trust(Fingerprint),
    /// Start watching, in place of any game watched before. `watch` numbers the attempt, so
    /// that what arrives for an earlier one is recognised and dropped.
    Watch { target: Target, watch: u64 },
    /// Change the position of the test room watched. `asked` numbers the changes asked for.
    Arrange {
        watch: u64,
        asked: u64,
        game_def_id: String,
        body: Box<api::ArrangeRequest>,
    },
    /// Read the watched game's state again (a move was missed).
    Reload { watch: u64 },
    /// Read the watched game's moves (`GET …/moves`: the others' since the player's last are
    /// marked from them).
    Moves { watch: u64 },
    /// Read the position after `ply` moves, for frame `frame` of *Show again* `run`.
    StateAt {
        watch: u64,
        run: u64,
        frame: usize,
        ply: u64,
    },
    /// Read the position after `ply` moves as `viewer` sees it, to look back at.
    Past {
        watch: u64,
        asked: u64,
        ply: u64,
        viewer: Option<String>,
    },
    /// Read what each move did, in the game's words (`GET …/history`).
    Told { watch: u64 },
    /// What the seat on impulse may select after `made`. `asked_at` is the turn's, and comes
    /// back with the answer.
    Selections {
        watch: u64,
        asked_at: u64,
        made: Vec<String>,
        ply: Option<u64>,
    },
    /// Play a whole move for the seat `player_name` sits at.
    Play {
        watch: u64,
        asked_at: u64,
        player_name: String,
        notation: String,
        ply: u64,
    },
    /// When the seat `player_name` sits at is asked about its reactions (`reactions.rs`): read,
    /// or changed.
    Reactions {
        watch: u64,
        player_name: String,
        change: Option<crate::reactions::ReactionChange>,
    },
    /// Give up the watched game for the seat `player_name` sits at.
    Resign { watch: u64, player_name: String },
    /// Before the watched game starts, do this for the seat `player_name` sits at.
    Lobby {
        watch: u64,
        player_name: String,
        call: LobbyCall,
    },
    /// Close the watched game's socket.
    StopWatching,
    /// The unfinished games that match `query`. `asked` comes back with the answer.
    Games { query: GameQuery, asked: u64 },
    /// What setting up a game of this needs (its seats, the bots).
    Setup { game_def_id: String },
    /// Save a setup of a game, and read the saved ones again.
    SaveSetup {
        family: String,
        save: api::SaveSetupRequest,
    },
    /// Delete a saved setup of this game, and read the others again.
    DeleteSetup { family: String, id: i64 },
    /// A game as the rules see it, for the picture on its card, which a script has drawn (`card_pictures.rs`).
    GameInfo { game_def_id: String },
    /// A game's book of reference, from the file of its assets its look names (`codex.rs`).
    Codex { game_def_id: String, file: String },
    /// Sign in to an account: the handle and the password.
    SignIn { handle: String, password: String },
    /// The second step of signing in, with what the first answered.
    SecondFactor { pending: String, code: Code },
    /// Sign in with the code of a server's setup file (`setup.rs`), and delete the file once
    /// the code is spent or refused. If the server is not reached, the file stays.
    SetupSignIn {
        code: String,
        file: std::path::PathBuf,
    },
    /// Trade a link's one-time code with the server now used, for who to be there
    /// (`link.rs`). Sent only once the player has agreed to the server and to being who the
    /// link makes them; the code is never tried again.
    TradeLinkCode { code: crate::link::Code },
    /// End the account's session.
    SignOut,
    /// The login screen's server: use this address from now on, and say whether it is there,
    /// can be used, and who this client would be there. `asked` comes back with the answer.
    Probe { address: String, asked: u64 },
    /// Go on as a guest: any account's session ended, and this guest key taken if one is given
    /// (else the one kept, or a new one); then connect.
    ContinueAsGuest { key: Option<String> },
    /// Go back to the guest a link's code set aside for this server (the one held set aside in
    /// its turn), then connect.
    RestoreGuest,
    /// Remember the server used (if `server`) and whether to log in by itself next time.
    Remember { server: bool, auto_login: bool },
    /// Keep where the table stands (an environment's id) for the next run, or that it follows
    /// the game's look (`None`).
    RememberEnvironment(Option<String>),
    /// Remember how the window stands (`display.rs`).
    RememberDisplay {
        fullscreen: bool,
        resolution: Option<(u32, u32)>,
    },
    /// Remember which effects are on (`graphics.rs`).
    /// What `keep` names stays as it is kept: the run holds it off (`--no-bloom`, `--no-dof`).
    RememberGraphics {
        graphics: crate::graphics::Graphics,
        keep: crate::graphics::HeldOff,
    },
    /// Remember the most frames a second to draw, 0 for the monitor's pace.
    RememberMaxFps(u32),
    /// Remember whether game links open this program (`link_open.rs`).
    RememberOpenLinks(bool),
    /// Whether a timed game of two seats has a chess clock on the table, kept in the config.
    RememberChessClock(bool),
    /// Whether banners fade in over the table (`banners.rs`).
    RememberBanners(bool),
    /// Whether the camera follows what the other seats play (`follow.rs`).
    RememberCameraFollows(bool),
    /// Whether the column on the right is put away (`status_board/collapse.rs`).
    RememberPanelCollapsed(bool),
    /// Whether a stage is set for a piece that awakens (`awakening.rs`).
    RememberAtmosphericAwakening(bool),
    /// The other layouts of a board's areas asked for, by name (`other_layout.rs`).
    RememberOtherLayouts(Vec<String>),
    /// Whether each turn of another seat waits to be confirmed (`banners.rs`).
    RememberConfirmTurns(bool),
    /// How fast moves that arrive together are shown (`pace.rs`), kept in the config.
    RememberMovePace(&'static str),
    /// How loud the place's ambience is (`ambience.rs`), kept in the config.
    RememberAmbience(&'static str),
    /// Whether the place's music is played (`music.rs`), kept in the config.
    RememberMusic(bool),
    /// How loud the place's music is, 0 to 100 (`music.rs`), kept in the config.
    RememberMusicVolume(u8),
    /// What a controller's buttons do and how its sticks feel (`gamepad.rs`), kept in the config.
    RememberController(crate::gamepad::Kept),
    /// Whether a headset's HUD is shown, and where its gadgets stand (`vr_hud.rs`), kept in
    /// the config.
    RememberHud {
        shown: bool,
        reach: crate::vr_hud::HudReach,
    },
    /// How large the slate in a headset player's left hand is, against its own size
    /// (`hand_slate/size.rs`), kept in the config.
    RememberSlateSize(f32),
    /// How large a headset player has made the table (`table_size.rs`), kept in the config.
    RememberTableSize(f32),
    /// Where a headset player has put a globe over the board, and how large (`globe/in_hand.rs`), kept in the config;
    /// none for where the look has it.
    RememberGlobe(Option<[f32; 4]>),
    /// Where a headset tells what an action button does (`slab_tooltip.rs`), kept in the config.
    RememberActionTips(&'static str),
    /// Read the account's friends list.
    Friends,
    /// Change the friends list, or answer an invitation.
    Friend(FriendCall),
    /// Read the friends settings, or change them to these.
    FriendSettings(Option<FriendSettings>),
    /// The latest lines of this game's chat.
    Chat { room: String },
    /// Say something in this game's chat, as the player at a seat, or (none) as one who watches
    /// the table these seats are at.
    Say {
        room: String,
        player_name: Option<String>,
        seats: Vec<GameSeat>,
        text: String,
    },
    /// Open the global chat's socket (and read the chat each time it opens), or close it.
    GlobalChatSocket(bool),
    /// Say something in the global chat.
    SayGlobal { text: String },
    /// Whether this client may write in the global chat.
    MaySayGlobal,
    /// The newest line of the global chat shown: kept for the server.
    KeepChatSeen(u64),
    /// What was said with this address.
    Messages { with: String },
    /// How much of each conversation is unread.
    DirectThreads,
    /// The conversation with this address is read up to this message.
    MarkRead { with: String, id: u64 },
    /// Write to this address.
    Write { to: String, text: String },
    /// Ring a friend at this address, or answer them; with `join` false, hang up.
    Call { to: String, join: bool },
    /// The ICE servers for a call about to start.
    IceServers,
    /// One WebRTC message for the friend called.
    Signal {
        to: String,
        kind: String,
        data: serde_json::Value,
    },
    /// What the server offers of this client's own builds (`update`): sent once a run, by a
    /// player's start that holds the link channel.
    LookForUpdate,
    /// The player's answer to the update's question (`update::Call`).
    Update(crate::update::Call),
    /// Fetch this of the look the server offers for a game (`downloads`).
    FetchLook {
        game: String,
        scope: crate::downloads::Scope,
    },
    /// Stop fetching a game's look.
    AbandonLook { game: String },
    /// Join the voice chat of a game, for the seat `player_name` sits at, in place of any other.
    JoinVoice { room: String, player_name: String },
    /// Leave the game's voice chat.
    LeaveVoice,
    /// One WebRTC message for a seat in the game's voice chat.
    VoiceSignal {
        to: u32,
        kind: String,
        data: serde_json::Value,
    },
}

/// What a signed-in account can do with its friends list. The server decides whether it may (a
/// game it has a seat in, a friend who takes invitations).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendCall {
    /// Ask this handle to be a friend.
    Ask(String),
    /// Answer their request.
    Answer { handle: String, accept: bool },
    /// No longer friends, or take back a request.
    Remove(String),
    /// Invite a friend to a game this account has a seat in.
    Invite { handle: String, room: String },
    /// Answer an invitation to a game.
    AnswerInvite { room: String, accept: bool },
    /// Put away an invitation, or its news.
    Dismiss(String),
}

/// A new game as the player set it up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameSettings {
    pub game_def_id: String,
    /// This client's seat; none where a bot has every seat, to watch.
    pub seat: Option<u32>,
    /// More seats this client plays.
    pub also: Vec<u32>,
    /// A built-in bot in each of these seats, by seat; any other seat waits for a person.
    pub bots: BTreeMap<u32, String>,
    pub time: TimeControl,
    /// It waits for this client's start, even once every seat is taken.
    pub lobby: bool,
    /// Seats kept for friends, by seat: their handles (signed in only).
    pub reserved: BTreeMap<u32, String>,
    /// Left out of every list of games.
    pub invite_only: bool,
    pub real_time: Option<api::RealTime>,
    pub schedule: Option<api::Schedule>,
    /// The game's own setup choices.
    pub options: Option<serde_json::Value>,
    /// Of a table of bots: the pause between moves, in milliseconds.
    pub delay_ms: Option<u32>,
    /// The position it starts from, where not the game's own start, and whose turn it is there.
    pub start_state: Option<serde_json::Value>,
    pub start_seat: Option<u32>,
}

/// What setting up a game needs from the server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameSetup {
    pub info: GameInfo,
    /// The game this is a layout of.
    pub family: String,
    pub bots: Vec<BotInfo>,
    /// The minutes the game suggests for a clock, 0 where it suggests none.
    pub clock_minutes: u64,
    /// What its tables can be set up with, for a game that has such a catalogue.
    pub catalog: Option<api::SetupCatalog>,
    /// The setups saved for it.
    pub profiles: Vec<api::SetupProfile>,
}

/// What a player at the table may do before the game starts. The server decides whether they
/// may (only the host starts the game or clears a seat), and refuses otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyCall {
    /// The host starts a game that waits in its lobby.
    Start,
    /// Move to this open seat.
    Sit(u32),
    /// Put this built-in bot in this open seat.
    Bot { seat: u32, bot: String },
    /// An open seat, or this client's own at a table whose players choose, is this faction.
    Faction { seat: u32, faction: String },
    /// The host clears this seat, a person's or a bot's.
    Remove(u32),
    /// Give up this client's seat.
    Leave,
}

/// How a game is timed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TimeControl {
    #[default]
    None,
    /// A game clock: each seat has `seconds` in all, and gains `increment` with every move.
    Clock { seconds: u64, increment: u64 },
    /// Each move may take `seconds`.
    PerMove { seconds: u64 },
}

/// Which of the server's unfinished games to list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameQuery {
    /// Only this game and its other layouts (a definition's `family`, or its id without one).
    pub family: Option<String>,
    /// Only games with a seat free.
    pub open_seats: bool,
}

/// What to watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A new match between two of the server's bots, in this game.
    Bots { game_def_id: String },
    /// A new game in which this client plays the first seat and the server's bots the others.
    AgainstBots { game_def_id: String },
    /// A new game in which this client plays the first seat and waits for people to join.
    Host { game_def_id: String },
    /// A new game set up by the player.
    Start(Box<GameSettings>),
    /// The game in this room, from an open seat if it is waiting for players and has one;
    /// watched otherwise.
    Join(String),
    /// A game already being played.
    Room(String),
    /// No game: a position laid by hand (`test_room.rs`).
    TestRoom(Box<RoomStart>),
}

/// What a test room opens with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoomStart {
    pub game_def_id: String,
    /// The game's own setup choices, with its own id.
    pub options: Option<serde_json::Value>,
    /// A position kept, and the seat whose turn it is there; the game's own start without one.
    pub position: Option<serde_json::Value>,
    pub seat: Option<u32>,
}

enum Reply {
    /// What the update came to (`update::News`).
    Update(crate::update::News),
    Connected(Snapshot),
    Failed(Problem),
    Probed {
        asked: u64,
        result: Result<session::Probe, Problem>,
    },
    Opened {
        watch: u64,
        opened: Box<Opened>,
        /// Of a test room: the position it opens with, as the server laid it.
        laid: Option<Box<api::Arranged>>,
    },
    /// The test room's position, changed.
    Arranged {
        watch: u64,
        asked: u64,
        result: Result<Box<api::Arranged>, Problem>,
    },
    Event {
        watch: u64,
        event: Box<Event>,
    },
    Reloaded {
        watch: u64,
        state: Box<GameState>,
    },
    Moves {
        watch: u64,
        result: Result<Vec<crate::moves::MoveRecord>, Problem>,
    },
    StateAt {
        watch: u64,
        run: u64,
        frame: usize,
        result: Result<Box<GameState>, Problem>,
    },
    Past {
        watch: u64,
        asked: u64,
        result: Result<Box<GameState>, Problem>,
    },
    Told {
        watch: u64,
        result: Result<Vec<api::HistoryEntry>, Problem>,
    },
    WatchFailed {
        watch: u64,
        problem: Problem,
    },
    Selections {
        watch: u64,
        asked_at: u64,
        made: Vec<String>,
        result: Result<Box<Selections>, Problem>,
    },
    Played {
        watch: u64,
        asked_at: u64,
        result: Result<(), Problem>,
    },
    Resigned {
        watch: u64,
        result: Result<(), Problem>,
    },
    Reactions {
        watch: u64,
        /// It answers a change, rather than a reading.
        changed: bool,
        result: Result<crate::reactions::ReactionSettings, Problem>,
    },
    Lobby {
        watch: u64,
        call: LobbyCall,
        result: Result<(), Problem>,
    },
    Games {
        asked: u64,
        result: Result<Listed, Problem>,
    },
    Setup {
        game_def_id: String,
        result: Result<Box<GameSetup>, Problem>,
    },
    /// The setups saved for a game, once one was saved or deleted.
    SetupProfiles {
        family: String,
        result: Result<Vec<api::SetupProfile>, Problem>,
    },
    GameInfo {
        game_def_id: String,
        result: Result<Box<GameInfo>, Problem>,
    },
    Codex {
        game_def_id: String,
        file: String,
        result: Result<Box<crate::codex::Codex>, Problem>,
    },
    SignIn(Result<SignIn, Problem>),
    /// A setup file's sign-in code was tried. `notice` is what the player should know of the
    /// file itself: it is kept for the next start, or could not be deleted.
    SetupSignIn {
        result: Result<SignIn, Problem>,
        notice: Option<String>,
    },
    /// A link's code was traded, or why not.
    LinkTraded(Result<session::Traded, Problem>),
    SignedOut(Result<(), Problem>),
    Friends(Result<FriendsList, Problem>),
    /// A friends call was made; the list as it stands afterwards, or why it was not.
    FriendDone {
        call: FriendCall,
        result: Result<FriendsList, Problem>,
    },
    FriendSettings(Result<FriendSettings, Problem>),
    /// The account's own address, as its socket said when it opened.
    AccountAddress(String),
    Messages {
        with: String,
        result: Result<Vec<DirectMessage>, Problem>,
    },
    DirectThreads(Result<Vec<DirectThread>, Problem>),
    Written {
        to: String,
        result: Result<DirectMessage, Problem>,
    },
    /// The latest lines of a game's chat.
    Chat {
        room: String,
        result: Result<Vec<ChatLine>, Problem>,
    },
    /// Somebody said something in the watched game's chat. Apart from the game's own events:
    /// it waits for no pace, and changes nothing of the game.
    ChatLine {
        room: String,
        line: Box<ChatLine>,
    },
    /// What this client said in a game's chat, or why not.
    Said {
        room: String,
        result: Result<Box<ChatLine>, Problem>,
    },
    /// The global chat's latest lines, read as its socket opened, and how far it was read last
    /// (kept for this server).
    GlobalChat {
        result: Result<Vec<ChatLine>, Problem>,
        seen: Option<u64>,
    },
    /// Somebody said something in the global chat.
    GlobalLine(Box<ChatLine>),
    /// What this client said in the global chat, or why not.
    GlobalSaid(Result<Box<ChatLine>, Problem>),
    /// Whether this client may write in the global chat, or why that is not known.
    MayGlobal(Result<bool, Problem>),
    /// A message arrived on the account's socket.
    Message(Box<DirectMessage>),
    /// A device of this account read a conversation.
    DirectRead(DirectRead),
    /// A call was rung, answered or hung up (`join`), or why not.
    Called {
        to: String,
        join: bool,
        result: Result<(), Problem>,
    },
    IceServers(Result<Vec<IceServer>, Problem>),
    /// A call rang or ended, on the account's socket.
    CallEvent(DirectCall),
    /// A WebRTC message of a call, on the account's socket.
    CallSignal(Box<DirectSignal>),
    /// The game's voice chat was joined: the ICE servers and who is in it; or why not.
    VoiceJoined {
        room: String,
        result: Result<(Vec<IceServer>, Vec<VoicePeer>), Problem>,
    },
    /// Who is in the game's voice chat, as the heartbeat (or the socket reopened) said.
    VoicePeers {
        room: String,
        peers: Vec<VoicePeer>,
    },
    /// Somebody joined or left the game's voice chat, or signals this seat.
    Voice {
        room: String,
        event: VoiceEvent,
    },
    /// How fetching a game's look is going, or that it is done.
    Look(crate::downloads::News),
}

#[derive(Resource)]
pub struct Net {
    requests: Sender<Request>,
    // A `Mutex` only to make the receiver `Sync`, as a resource must be; only `poll_network`
    // locks it.
    replies: Mutex<Receiver<Reply>>,
}

impl Net {
    fn spawn(session: Session) -> Self {
        let (requests, inbox) = mpsc::channel::<Request>();
        let (outbox, replies) = mpsc::channel::<Reply>();
        std::thread::Builder::new()
            .name("bingle-net".into())
            .spawn(move || run(session, inbox, outbox))
            .expect("the network thread starts");
        Net {
            requests,
            replies: Mutex::new(replies),
        }
    }

    /// A `Net` with no thread behind it, and the receiving end of its requests.
    #[cfg(test)]
    pub fn for_test() -> (Self, Receiver<Request>) {
        let (net, inbox, _) = Net::for_test_with_replies();
        (net, inbox)
    }

    /// The same, with the sending end of its replies, to answer as the thread would.
    #[cfg(test)]
    fn for_test_with_replies() -> (Self, Receiver<Request>, Sender<Reply>) {
        let (requests, inbox) = mpsc::channel();
        let (outbox, replies) = mpsc::channel();
        let net = Net {
            requests,
            replies: Mutex::new(replies),
        };
        (net, inbox, outbox)
    }

    pub fn send(&self, request: Request) {
        // Fails only if the thread has gone, which `poll_network` reports.
        let _ = self.requests.send(request);
    }
}

/// The socket of the game being watched, on the network thread.
struct Watching {
    watch: u64,
    room_code: String,
    socket: Socket,
    /// The seats this client holds, in a game that may keep secrets from a seat: the socket
    /// carries the position as everybody sees it, so each is read again as the player's own
    /// (`own_view`).
    held: Vec<(u32, String)>,
}

/// The network thread: requests in, replies out, and the watched game's socket read in between.
/// Ends when the app drops its sender, or stops listening.
fn run(mut session: Session, inbox: Receiver<Request>, outbox: Sender<Reply>) {
    let mut watching: Option<Watching> = None;
    let mut account = AccountLink::default();
    let mut voice: Option<VoiceLink> = None;
    let mut global = GlobalLink::default();
    let cache = Cache::new(Cache::default_dir(), crate::downloads::cache::CAP);
    let mut fetcher = Fetcher::new(cache);
    let mut updater = crate::update::Updater::default();
    loop {
        // With a socket to read or a look to fetch, the inbox is only looked at between reads;
        // signed in without one (waiting to open it again), or with the global chat wanted and its
        // socket not open, it is waited on a little, so that
        // the account is still looked after; otherwise there is nothing to do until a request
        // comes.
        let busy = watching.is_some()
            || account.socket.is_some()
            || global.socket.is_some()
            || voice.is_some();
        let request = if busy || fetcher.busy() || updater.busy() {
            match inbox.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        } else if session.has_account() || global.wanted {
            match inbox.recv_timeout(ACCOUNT_WAIT) {
                Ok(r) => Some(r),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match inbox.recv() {
                Ok(r) => Some(r),
                Err(_) => break,
            }
        };
        let replies = match request {
            Some(Request::LookForUpdate) => vec![Reply::Update(updater.look(&session))],
            Some(Request::Update(call)) => {
                updater.call(call).map(Reply::Update).into_iter().collect()
            }
            Some(Request::FetchLook { game, scope }) => {
                fetcher.add(game, scope);
                Vec::new()
            }
            Some(Request::AbandonLook { game }) => {
                fetcher.abandon(&game);
                Vec::new()
            }
            Some(Request::JoinVoice { room, player_name }) => {
                if let Some(old) = voice.take() {
                    old.leave(&mut session);
                }
                let (link, reply) = VoiceLink::join(&mut session, room, player_name);
                voice = link;
                vec![reply]
            }
            Some(Request::GlobalChatSocket(on)) => {
                global.wanted = on;
                Vec::new()
            }
            Some(Request::LeaveVoice) => {
                if let Some(old) = voice.take() {
                    old.leave(&mut session);
                }
                Vec::new()
            }
            Some(Request::VoiceSignal { to, kind, data }) => {
                if let Some(link) = &voice
                    && let Err(problem) =
                        session.voice_signal(&link.room, &link.name, to, &kind, data)
                {
                    // The other seat left, or this one did: the call's list says so.
                    info!(
                        "a {kind} for seat {to} was not relayed: {}",
                        problem.message()
                    );
                }
                Vec::new()
            }
            Some(request) => handle(&mut session, &mut watching, request)
                .into_iter()
                .collect(),
            None => {
                let mut replies: Vec<Reply> = read_socket(&mut session, &mut watching)
                    .into_iter()
                    .collect();
                replies.extend(fetcher.step(&session).map(Reply::Look));
                let mut say = |news| {
                    let _ = outbox.send(Reply::Update(news));
                };
                replies.extend(updater.step(&session, &mut say).map(Reply::Update));
                replies.extend(account.tick(&mut session, Instant::now()));
                replies.extend(global.tick(&mut session, Instant::now()));
                if let Some(link) = voice.as_mut() {
                    replies.extend(link.tick(&mut session, Instant::now()));
                }
                replies
            }
        };
        if replies.into_iter().any(|r| outbox.send(r).is_err()) {
            break;
        }
    }
    if let Some(w) = watching {
        w.socket.close();
    }
    if let Some(s) = account.socket {
        s.close();
    }
    if let Some(s) = global.socket {
        s.close();
    }
    if let Some(link) = voice {
        link.leave(&mut session);
    }
}

/// How often a seat in a game's voice chat says it is still there: its place lapses after 45 s.
pub const VOICE_EVERY: Duration = Duration::from_secs(15);

/// How long joining waits for the voice socket's `joined`.
const VOICE_JOINED_WAIT: Duration = Duration::from_secs(4);

/// The game's voice chat this client is in, on the network thread: its own socket, and the
/// heartbeat.
struct VoiceLink {
    room: String,
    name: String,
    socket: Option<Socket>,
    beat_at: Instant,
    retry_at: Option<Instant>,
}

impl VoiceLink {
    /// Joins, as the page does: the socket first, and the seat announced once the server says it
    /// listens, since the others offer the moment they hear of it, and a message for a seat
    /// nobody listens for is lost.
    fn join(session: &mut Session, room: String, name: String) -> (Option<VoiceLink>, Reply) {
        let failed = |room: String, problem| {
            (
                None,
                Reply::VoiceJoined {
                    room,
                    result: Err(problem),
                },
            )
        };
        let mut socket = match session.voice_socket(&room, &name) {
            Ok(s) => s,
            Err(problem) => return failed(room, problem),
        };
        let deadline = Instant::now() + VOICE_JOINED_WAIT;
        while Instant::now() < deadline {
            match socket.next() {
                Ok(Some(text)) if matches!(VoiceEvent::parse(&text), Ok(VoiceEvent::Joined)) => {
                    break;
                }
                Ok(_) => {}
                Err(e) => return failed(room, session.socket_failed(e)),
            }
        }
        let ice = session.ice_servers().unwrap_or_else(|problem| {
            warn!("the ICE servers: {}", problem.message());
            Vec::new()
        });
        match session.voice(&room, &name, true) {
            Ok(peers) => {
                info!("joined the voice chat of {room}");
                let reply = Reply::VoiceJoined {
                    room: room.clone(),
                    result: Ok((ice, peers)),
                };
                let link = VoiceLink {
                    room,
                    name,
                    socket: Some(socket),
                    beat_at: Instant::now() + VOICE_EVERY,
                    retry_at: None,
                };
                (Some(link), reply)
            }
            Err(problem) => {
                socket.close();
                failed(room, problem)
            }
        }
    }

    fn leave(self, session: &mut Session) {
        if let Some(s) = self.socket {
            s.close();
        }
        if let Err(problem) = session.voice(&self.room, &self.name, false) {
            warn!("leaving the voice chat: {}", problem.message());
        }
    }

    /// The heartbeat, and what the socket says; the socket opened again if it dropped.
    fn tick(&mut self, session: &mut Session, now: Instant) -> Vec<Reply> {
        let mut replies = Vec::new();
        let room = self.room.clone();
        if now >= self.beat_at {
            self.beat_at = now + VOICE_EVERY;
            match session.voice(&room, &self.name, true) {
                Ok(peers) => replies.push(Reply::VoicePeers { room, peers }),
                Err(problem) => warn!("the voice chat's heartbeat: {}", problem.message()),
            }
            return replies;
        }
        let Some(socket) = self.socket.as_mut() else {
            if self.retry_at.is_none_or(|t| now >= t) {
                match session.voice_socket(&room, &self.name) {
                    Ok(socket) => {
                        self.socket = Some(socket);
                        self.retry_at = None;
                        // Whatever was said while it was closed is in the list.
                        if let Ok(peers) = session.voice_peers(&room) {
                            replies.push(Reply::VoicePeers { room, peers });
                        }
                    }
                    Err(problem) => {
                        warn!("the voice chat's socket: {}", problem.message());
                        self.retry_at = Some(now + RETRY_AFTER);
                    }
                }
            }
            return replies;
        };
        match socket.next() {
            Ok(Some(text)) => match VoiceEvent::parse(&text) {
                Ok(VoiceEvent::Joined | VoiceEvent::Other(_)) => {}
                Ok(event) => replies.push(Reply::Voice { room, event }),
                Err(e) => warn!("skipped a voice event this client cannot read: {e}"),
            },
            Ok(None) => {}
            Err(e) => {
                warn!("the voice chat's socket closed: {e}");
                self.socket = None;
                self.retry_at = Some(now + Duration::from_secs(1));
            }
        }
        replies
    }
}

/// How often a signed-in account says it is here: the server forgets it after two and a half
/// minutes.
pub const HERE_EVERY: Duration = Duration::from_secs(60);

/// How long the thread waits for a request when it has no socket to read but an account to
/// look after.
const ACCOUNT_WAIT: Duration = Duration::from_millis(250);

/// The signed-in account's own socket, and when it last said it was here, on the network thread.
#[derive(Default)]
struct AccountLink {
    socket: Option<Socket>,
    /// When to open the socket again, after it failed.
    retry_at: Option<Instant>,
    /// When to say next that the account is here; `None` until it is signed in.
    here_at: Option<Instant>,
}

impl AccountLink {
    /// Keeps the socket open and the account here while it is signed in, and lets both go once
    /// it is not. Reports a friends list read again (the socket opened, or said it changed).
    fn tick(&mut self, session: &mut Session, now: Instant) -> Option<Reply> {
        if !session.has_account() {
            if let Some(s) = self.socket.take() {
                s.close();
            }
            self.retry_at = None;
            self.here_at = None;
            return None;
        }
        // The socket first: once the account says it is here, friends may ring it, and what the
        // server sends before the socket listens is lost.
        let mut opened = false;
        if self.socket.is_none() && !self.retry_at.is_some_and(|t| now < t) {
            match session.account_socket() {
                Ok(Some(socket)) => {
                    info!("the account's socket is open");
                    self.socket = Some(socket);
                    self.retry_at = None;
                    opened = true;
                }
                Ok(None) => {}
                Err(problem) => {
                    warn!("the account's socket: {}", problem.message());
                    self.retry_at = Some(now + RETRY_AFTER);
                }
            }
        }
        if self.here_at.is_none_or(|t| now >= t) {
            if let Err(problem) = session.here(true) {
                warn!("saying the account is here: {}", problem.message());
            }
            self.here_at = Some(now + HERE_EVERY);
        }
        if opened {
            // Whatever changed while it was closed.
            return Some(Reply::Friends(session.friends()));
        }
        let socket = self.socket.as_mut()?;
        match socket.next() {
            Ok(None) => None,
            Ok(Some(text)) => match AccountEvent::parse(&text) {
                Ok(AccountEvent::Friends) => {
                    info!("the friends list changed");
                    Some(Reply::Friends(session.friends()))
                }
                Ok(AccountEvent::Ready { address }) => Some(Reply::AccountAddress(address)),
                Ok(AccountEvent::Message(message)) => Some(Reply::Message(Box::new(message))),
                Ok(AccountEvent::Read(read)) => Some(Reply::DirectRead(read)),
                Ok(AccountEvent::Call(call)) => Some(Reply::CallEvent(call)),
                Ok(AccountEvent::Signal(signal)) => Some(Reply::CallSignal(Box::new(signal))),
                Ok(AccountEvent::Other(_)) => None,
                Err(e) => {
                    warn!("skipped an account event this client cannot read: {e}");
                    None
                }
            },
            Err(e) => {
                warn!("the account's socket closed: {e}");
                self.socket = None;
                self.retry_at = Some(now + RETRY_AFTER);
                None
            }
        }
    }
}

/// The global chat's socket on the network thread: open while the main screen shows (so unread
/// is right), closed in a game. Each time it opens the chat is read, so what was said while it
/// was closed is there; lines that arrive on it are merged by their ids on the screen's side.
#[derive(Default)]
struct GlobalLink {
    wanted: bool,
    socket: Option<Socket>,
    /// The server and key it was opened with: another closes it, and it opens again.
    opened_for: Option<(String, Option<String>)>,
    /// When to open it again, after it failed.
    retry_at: Option<Instant>,
}

impl GlobalLink {
    fn close(&mut self) {
        if let Some(s) = self.socket.take() {
            s.close();
        }
        self.opened_for = None;
    }

    fn tick(&mut self, session: &mut Session, now: Instant) -> Vec<Reply> {
        if !self.wanted {
            self.close();
            self.retry_at = None;
            return Vec::new();
        }
        if self.socket.is_some() && self.opened_for != session.chat_identity() {
            self.close();
            self.retry_at = None;
        }
        let mut replies = Vec::new();
        if self.socket.is_none() && !self.retry_at.is_some_and(|t| now < t) {
            // The socket first, then the reading: what is said between is in both, and merged.
            match session.chat_socket() {
                Ok(socket) => {
                    info!("the global chat's socket is open");
                    self.socket = Some(socket);
                    self.retry_at = None;
                    let result = session.global_chat();
                    // After the reading, which may make the guest key the socket goes on with.
                    self.opened_for = session.chat_identity();
                    if result.is_err() {
                        self.close();
                        self.retry_at = Some(now + RETRY_AFTER);
                    }
                    replies.push(Reply::GlobalChat {
                        result,
                        seen: session.chat_seen(),
                    });
                }
                Err(problem) => {
                    warn!("the global chat's socket: {}", problem.message());
                    self.retry_at = Some(now + RETRY_AFTER);
                    replies.push(Reply::GlobalChat {
                        result: Err(problem),
                        seen: None,
                    });
                }
            }
        }
        let Some(socket) = self.socket.as_mut() else {
            return replies;
        };
        match socket.next() {
            Ok(None) => {}
            Ok(Some(text)) => match Event::parse(&text) {
                Ok(Event::Chat(line)) => replies.push(Reply::GlobalLine(Box::new(line))),
                // A translation, or a kind added later.
                Ok(_) => {}
                Err(e) => warn!("skipped a global chat event this client cannot read: {e}"),
            },
            Err(e) => {
                warn!("the global chat's socket closed: {e}");
                self.close();
                self.retry_at = Some(now + RETRY_AFTER);
            }
        }
        replies
    }
}

fn handle(
    session: &mut Session,
    watching: &mut Option<Watching>,
    request: Request,
) -> Option<Reply> {
    match request {
        Request::Connect => Some(connected(session.connect())),
        Request::Probe { address, asked } => {
            session.use_server(&address);
            Some(Reply::Probed {
                asked,
                result: session.probe(),
            })
        }
        Request::RestoreGuest => {
            if let Err(problem) = session.restore_guest() {
                return Some(Reply::Failed(problem));
            }
            Some(connected(session.connect()))
        }
        Request::ContinueAsGuest { key } => {
            // A guest: no account's session is kept (nor left on the server).
            if let Err(problem) = session.sign_out() {
                warn!("signing out: {}", problem.message());
            }
            if let Some(key) = key
                && let Err(problem) = session.adopt_guest_key(&key)
            {
                return Some(Reply::Failed(problem));
            }
            Some(connected(session.connect()))
        }
        Request::Remember { server, auto_login } => {
            session.remember(server, auto_login);
            None
        }
        Request::RememberEnvironment(id) => {
            session.remember_environment(id.as_deref());
            None
        }
        Request::RememberDisplay {
            fullscreen,
            resolution,
        } => {
            session.remember_display(fullscreen, resolution);
            None
        }
        Request::RememberGraphics { graphics, keep } => {
            session.remember_graphics(&graphics, keep);
            None
        }
        Request::RememberOpenLinks(on) => {
            session.remember_open_links(on);
            None
        }
        Request::RememberMaxFps(fps) => {
            session.remember_max_fps(fps);
            None
        }
        Request::RememberChessClock(on) => {
            session.remember_chess_clock(on);
            None
        }
        Request::RememberBanners(on) => {
            session.remember_banners(on);
            None
        }
        Request::RememberCameraFollows(on) => {
            session.remember_camera_follows(on);
            None
        }
        Request::RememberPanelCollapsed(on) => {
            session.remember_panel_collapsed(on);
            None
        }
        Request::RememberAtmosphericAwakening(on) => {
            session.remember_atmospheric_awakening(on);
            None
        }
        Request::RememberOtherLayouts(on) => {
            session.remember_other_layouts(on);
            None
        }
        Request::RememberConfirmTurns(on) => {
            session.remember_confirm_turns(on);
            None
        }
        Request::RememberMovePace(pace) => {
            session.remember_move_pace(pace);
            None
        }
        Request::RememberAmbience(level) => {
            session.remember_ambience(level);
            None
        }
        Request::RememberMusic(on) => {
            session.remember_music(on);
            None
        }
        Request::RememberMusicVolume(volume) => {
            session.remember_music_volume(volume);
            None
        }
        Request::RememberController(kept) => {
            session.remember_controller(kept);
            None
        }
        Request::RememberHud { shown, reach } => {
            session.remember_hud(shown, reach);
            None
        }
        Request::RememberSlateSize(size) => {
            session.remember_slate_size(size);
            None
        }
        Request::RememberTableSize(size) => {
            session.remember_table_size(size);
            None
        }
        Request::RememberGlobe(place) => {
            session.remember_globe(place);
            None
        }
        Request::RememberActionTips(tips) => {
            session.remember_action_tips(tips);
            None
        }
        Request::Trust(fp) => Some(connected(session.trust(fp))),
        Request::Watch { target, watch } => {
            if let Some(old) = watching.take() {
                old.socket.close();
            }
            let opened = match target {
                // Nothing of it is on the server: there is no socket to read.
                Target::TestRoom(start) => {
                    return Some(match session.open_test_room(&start, watch) {
                        Ok((opened, laid)) => Reply::Opened {
                            watch,
                            opened: Box::new(opened),
                            laid: Some(Box::new(laid)),
                        },
                        Err(problem) => Reply::WatchFailed { watch, problem },
                    });
                }
                Target::Room(code) => session.open_game(&code),
                Target::Bots { game_def_id } => session
                    .start_bot_match(&game_def_id)
                    .and_then(|code| session.open_game(&code)),
                Target::AgainstBots { game_def_id } => session
                    .start_game_against_bots(&game_def_id)
                    .and_then(|code| session.open_game(&code)),
                Target::Host { game_def_id } => session
                    .host_game(&game_def_id)
                    .and_then(|code| session.open_game(&code)),
                Target::Start(settings) => session
                    .start_game(&settings)
                    .and_then(|code| session.open_game(&code)),
                Target::Join(code) => session
                    .join_game(&code)
                    .and_then(|()| session.open_game(&code)),
            };
            Some(match opened {
                Ok((opened, socket)) => {
                    *watching = Some(Watching {
                        watch,
                        room_code: opened.room_code.clone(),
                        socket,
                        held: session::held(&opened.info, &opened.game.seats),
                    });
                    Reply::Opened {
                        watch,
                        opened: Box::new(opened),
                        laid: None,
                    }
                }
                Err(problem) => Reply::WatchFailed { watch, problem },
            })
        }
        Request::Arrange {
            watch,
            asked,
            game_def_id,
            body,
        } => Some(Reply::Arranged {
            watch,
            asked,
            result: session.arrange(&game_def_id, &body).map(Box::new),
        }),
        Request::Reload { watch } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            let (room_code, held) = (w.room_code.clone(), w.held.clone());
            Some(match session.state_seen(&room_code, &held) {
                Ok(state) => Reply::Reloaded {
                    watch,
                    state: Box::new(state),
                },
                Err(problem) => Reply::WatchFailed { watch, problem },
            })
        }
        Request::Moves { watch } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            Some(Reply::Moves {
                watch,
                result: session.moves(&w.room_code),
            })
        }
        Request::StateAt {
            watch,
            run,
            frame,
            ply,
        } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            // As the player's own seat sees it, where a game keeps secrets from a seat.
            let viewer = w.held.first().map(|(_, name)| name.as_str());
            let result = session.state_at(&w.room_code, ply, viewer).map(Box::new);
            Some(Reply::StateAt {
                watch,
                run,
                frame,
                result,
            })
        }
        Request::Past {
            watch,
            asked,
            ply,
            viewer,
        } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            // Only as a seat held, whatever was asked for.
            let viewer = viewer
                .as_deref()
                .filter(|v| w.held.iter().any(|(_, name)| name == v));
            Some(Reply::Past {
                watch,
                asked,
                result: session.state_at(&w.room_code, ply, viewer).map(Box::new),
            })
        }
        Request::Told { watch } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            Some(Reply::Told {
                watch,
                result: session.told(&w.room_code),
            })
        }
        Request::Selections {
            watch,
            asked_at,
            made,
            ply,
        } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            let result = session.selections(&w.room_code, &made, ply).map(Box::new);
            Some(Reply::Selections {
                watch,
                asked_at,
                made,
                result,
            })
        }
        Request::Play {
            watch,
            asked_at,
            player_name,
            notation,
            ply,
        } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            // The moves come on the socket, as everybody else's do; the answer only says it
            // was taken.
            let result = session
                .play(&w.room_code, &player_name, &notation, ply)
                .map(drop);
            Some(Reply::Played {
                watch,
                asked_at,
                result,
            })
        }
        Request::Resign { watch, player_name } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            // The game's end comes on the socket, as a state event.
            let result = session.resign(&w.room_code, &player_name);
            Some(Reply::Resigned { watch, result })
        }
        Request::Reactions {
            watch,
            player_name,
            change,
        } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            Some(Reply::Reactions {
                watch,
                changed: change.is_some(),
                result: session.reactions(&w.room_code, &player_name, change.as_ref()),
            })
        }
        Request::Lobby {
            watch,
            player_name,
            call,
        } => {
            let w = watching.as_ref().filter(|w| w.watch == watch)?;
            // Who sits where afterwards comes on the socket, as a state event.
            let result = session.lobby(&w.room_code, &player_name, &call);
            Some(Reply::Lobby {
                watch,
                call,
                result,
            })
        }
        Request::StopWatching => {
            if let Some(old) = watching.take() {
                old.socket.close();
            }
            None
        }
        Request::Games { query, asked } => Some(Reply::Games {
            asked,
            result: session.games(&query),
        }),
        Request::Setup { game_def_id } => Some(Reply::Setup {
            result: session.game_setup(&game_def_id).map(Box::new),
            game_def_id,
        }),
        Request::SaveSetup { family, save } => Some(Reply::SetupProfiles {
            result: session.save_setup(&family, &save),
            family,
        }),
        Request::DeleteSetup { family, id } => Some(Reply::SetupProfiles {
            result: session.delete_setup(&family, id),
            family,
        }),
        Request::GameInfo { game_def_id } => Some(Reply::GameInfo {
            result: session.game_def(&game_def_id).map(Box::new),
            game_def_id,
        }),
        Request::Codex { game_def_id, file } => Some(Reply::Codex {
            result: session.codex(&game_def_id, &file).map(Box::new),
            game_def_id,
            file,
        }),
        Request::SignIn { handle, password } => {
            Some(Reply::SignIn(session.sign_in(&handle, &password)))
        }
        Request::SecondFactor { pending, code } => {
            Some(Reply::SignIn(session.second_factor(&pending, &code)))
        }
        Request::SetupSignIn { code, file } => {
            let result = session.sign_in_with_code(&code);
            // Spent or refused, the code is worth nothing more, and the file goes. Anything
            // else (nothing answered, a certificate to look at first) leaves it to be tried.
            let notice = if setup_code_used(&result) {
                crate::setup::delete(&file)
            } else {
                Some(format!(
                    "The setup file {} is kept: its sign-in code will be tried at the next start.",
                    file.display()
                ))
            };
            Some(Reply::SetupSignIn { result, notice })
        }
        Request::TradeLinkCode { code } => Some(Reply::LinkTraded(session.trade_link_code(&code))),
        Request::SignOut => Some(Reply::SignedOut(session.sign_out())),
        Request::Friends => Some(Reply::Friends(session.friends())),
        Request::Friend(call) => {
            let result = session.friend(&call).and_then(|()| session.friends());
            Some(Reply::FriendDone { call, result })
        }
        Request::FriendSettings(new) => Some(Reply::FriendSettings(session.friend_settings(new))),
        Request::Chat { room } => Some(Reply::Chat {
            result: session.chat(&room),
            room,
        }),
        Request::Say {
            room,
            player_name,
            seats,
            text,
        } => Some(Reply::Said {
            result: session
                .say(&room, player_name.as_deref(), &seats, &text)
                .map(Box::new),
            room,
        }),
        Request::SayGlobal { text } => {
            Some(Reply::GlobalSaid(session.say_global(&text).map(Box::new)))
        }
        Request::MaySayGlobal => Some(Reply::MayGlobal(session.may_say_global())),
        Request::KeepChatSeen(id) => {
            session.keep_chat_seen(id);
            None
        }
        Request::Messages { with } => Some(Reply::Messages {
            result: session.history(&with),
            with,
        }),
        Request::DirectThreads => Some(Reply::DirectThreads(session.direct_threads())),
        Request::MarkRead { with, id } => {
            // Lost, it is marked again once the socket has opened again.
            if let Err(problem) = session.mark_read(&with, id) {
                warn!("marking messages read: {}", problem.message());
            }
            None
        }
        Request::Write { to, text } => Some(Reply::Written {
            result: session.write(&to, &text),
            to,
        }),
        Request::Call { to, join } => Some(Reply::Called {
            result: session.direct_call(&to, join),
            to,
            join,
        }),
        Request::IceServers => Some(Reply::IceServers(session.ice_servers())),
        // Taken by `run`, with the voice chat's link, the fetcher and the update.
        Request::JoinVoice { .. }
        | Request::LeaveVoice
        | Request::GlobalChatSocket(_)
        | Request::VoiceSignal { .. }
        | Request::FetchLook { .. }
        | Request::AbandonLook { .. }
        | Request::LookForUpdate
        | Request::Update(_) => None,
        Request::Signal { to, kind, data } => {
            // A message the other end does not need any more (the call ended) is refused; the
            // call itself says so.
            if let Err(problem) = session.direct_signal(&to, &kind, data) {
                info!(
                    "a {kind} for the call was not relayed: {}",
                    problem.message()
                );
            }
            None
        }
    }
}

fn connected(result: Result<Snapshot, Problem>) -> Reply {
    match result {
        Ok(snapshot) => Reply::Connected(snapshot),
        Err(problem) => Reply::Failed(problem),
    }
}

/// Whether a position read again is the one the event tells of. Of a move of several
/// selections the server may be further on than the event though no more moves are played
/// (`move_seq` counts those): then the seat on impulse, or the last selection of its log, is
/// another.
fn same_moment(own: &GameState, event: &GameState) -> bool {
    let last = |state: &GameState| {
        let log = state.state.ext["log"].as_array()?;
        log.last()?["ply"].as_u64()
    };
    own.move_seq == event.move_seq
        && own.impulse_seat == event.impulse_seat
        && last(own) == last(event)
}

/// Puts this client's own view of the position in an event that carries everybody's: in a
/// game that may keep secrets, for the seat it holds (the one on impulse, of several). Left as
/// it came when the server cannot be asked, or has moved on: the next event says more.
fn own_view(session: &mut Session, w: &mut Watching, event: &mut Event) {
    let state = match event {
        Event::Move { state, .. } => state,
        Event::State { state, seats, .. } => {
            if !seats.is_empty() {
                w.held = session::held_now(&w.held, seats);
            }
            state
        }
        Event::Joined { .. } | Event::Chat(_) | Event::Other(_) => return,
    };
    let Some(name) = session::viewer(&w.held, state.impulse_seat) else {
        return;
    };
    match session.state(&w.room_code, Some(name)) {
        Ok(own) if same_moment(&own, state) => state.state = own.state,
        Ok(_) => {}
        Err(problem) => warn!("the seat's own view was not read: {}", problem.message()),
    }
}

fn read_socket(session: &mut Session, watching: &mut Option<Watching>) -> Option<Reply> {
    let w = watching.as_mut()?;
    match w.socket.next() {
        Ok(None) => None,
        Ok(Some(text)) => match Event::parse(&text) {
            Ok(Event::Other(_)) => None,
            Ok(Event::Chat(line)) => Some(Reply::ChatLine {
                room: w.room_code.clone(),
                line: Box::new(line),
            }),
            Ok(mut event) => {
                own_view(session, w, &mut event);
                Some(Reply::Event {
                    watch: w.watch,
                    event: Box::new(event),
                })
            }
            Err(e) => {
                warn!("skipped a game event this client cannot read: {e}");
                None
            }
        },
        Err(e) => {
            let watch = w.watch;
            let problem = session.socket_failed(e);
            *watching = None;
            Some(Reply::WatchFailed { watch, problem })
        }
    }
}

/// Where things stand with the server, for screens to draw.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct ServerStatus {
    /// The address, as the player would write it.
    pub server: String,
    pub connection: Connection,
    /// Things worth telling the player that are not about the server (a config file that could
    /// not be read).
    pub notices: Vec<String>,
    /// When an unreachable server will be tried again by itself.
    pub retry_in: Option<Timer>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Connection {
    Connecting,
    Ready(Snapshot),
    Failed(Problem),
}

/// How long to wait before trying an unreachable server again.
pub const RETRY_AFTER: Duration = Duration::from_secs(5);

/// The screen up, the login screen, and a link the run was started from.
type Screens<'w> = (
    Option<Res<'w, Screen>>,
    Option<ResMut<'w, LoginScreen>>,
    Option<ResMut<'w, crate::link_open::LinkOpen>>,
);

/// The player's pace (`pace.rs`): what *Settings* changes, kept in `config.toml`.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MovePace(pub Pace);

/// The moves held back to be shown one at a time (`pace.rs`), for the watch they came on.
#[derive(Resource, Debug, Default)]
pub struct Paced {
    watch: u64,
    pacer: Pacer<Event>,
    /// Another seat's turn is over and waits to be confirmed on its banner: nothing more is
    /// shown until it is.
    gated: bool,
    /// So does a battle that is over, on its card.
    fought: bool,
    /// A move was shown that the banners have not looked at yet: the next waits, since it may
    /// have ended a turn. Only where turns are confirmed.
    unlooked: bool,
    /// A click asked for the rest of the turn at once.
    hurried: bool,
}

impl Paced {
    /// The pacer of this watch: another watch's moves are dropped.
    fn of(&mut self, watch: u64) -> &mut Pacer<Event> {
        if self.watch != watch {
            *self = Paced {
                watch,
                ..Default::default()
            };
        }
        &mut self.pacer
    }

    /// How many moves wait to be shown.
    pub fn waiting(&self) -> usize {
        self.pacer.waiting()
    }

    /// Whatever waits to be shown on this watch is not shown after all: a test room's position was
    /// changed under it.
    pub fn forget(&mut self, watch: u64) {
        self.of(watch).flush(Instant::now());
    }

    /// What the table shows of the move shown last (a battle's parts, a piece carried, the
    /// words its banner says) wants `secs` more, at the player's pace (`Pace::dwell`, which
    /// the caller has reckoned with): the next waits for it, within `pace::MOST_HOLD`.
    pub fn hold(&mut self, secs: f32) {
        if secs > 0.0 {
            self.pacer
                .hold(Instant::now() + Duration::from_secs_f32(secs.min(60.0)));
        }
    }

    /// The table shows all the selections of this impulse as one scene (`depths.rs`): the rest of them come
    /// at once.
    pub fn together(&mut self, impulse: u64) {
        self.pacer.together(impulse);
    }

    /// Whether what the table shows of the move shown last still holds the next back.
    pub fn held(&self) -> bool {
        self.pacer.held(Instant::now())
    }

    /// The banners have looked at the move shown last: `gated` where a turn waits to be
    /// confirmed.
    pub fn looked(&mut self, gated: bool) {
        self.unlooked = false;
        self.gated = gated;
        self.hurried &= !gated;
    }

    /// Whether a battle that is over waits to be confirmed on its card.
    pub fn fought(&mut self, waits: bool) {
        if self.fought != waits {
            self.fought = waits;
            self.hurried &= !waits;
        }
    }

    /// Whether a click asked for the rest of the turn at once.
    pub fn hurried(&self) -> bool {
        self.hurried
    }

    /// Another stage of the move shown last is shown (`stages.rs`), which the banners have not
    /// looked at yet; or, all of them `over`, the position it led to: the next move waits its gap
    /// from now.
    pub fn staged(&mut self, over: bool) {
        self.unlooked = true;
        if over {
            self.pacer.restart(Instant::now());
        }
    }

    /// Whether neither a turn nor a battle waits to be confirmed, nor may yet (`looked`).
    pub fn confirmed(&self) -> bool {
        !self.gated && !self.fought && !self.unlooked
    }

    /// The turn waiting is confirmed: the next waits its gap from now, and `secs` for what the
    /// table shows first.
    pub fn go_on(&mut self, secs: f32) {
        self.gated = false;
        self.pacer.restart(Instant::now());
        self.hold(secs);
    }
}

/// Whether the player confirms the other seats' turns at this table (`banners::ConfirmTurns`):
/// where this client has one seat of several, in a game being played.
pub fn confirms_at(table: &Table) -> bool {
    table.state.status == "active"
        && table.info.seats.len() >= 2
        && table.game.seats.iter().filter(|s| s.yours).count() == 1
}

/// The pace's gaps at this table, or none where each move is shown as it comes (Bingle's
/// ADR 0178): a game for one seat, one played against oneself, and a table of bots alone (a bot
/// match, which the server paces); and while the player looks back, as none of them is seen.
fn gaps_at(table: &Table, pace: Pace) -> Option<(Duration, Duration)> {
    let seats = &table.game.seats;
    if table.again.as_ref().is_some_and(|a| a.look)
        || table.info.seats.len() < 2
        || seats.iter().filter(|s| s.yours).count() > 1
        || (!seats.is_empty() && seats.iter().all(|s| !s.bot.is_empty()))
    {
        return None;
    }
    pace.gaps()
}

/// How long a finished trick stays in place at this table (Bingle's ADR 0182): the pace's gap
/// between two impulses, and none where moves are not paced (*At once*, a table of one seat or
/// of bots alone).
pub fn hold_gap(table: &Table, pace: Pace) -> Option<Duration> {
    gaps_at(table, pace).map(|(impulse, _)| impulse)
}

/// How long a catch-up may last at this table: all of it, where the clock does not wait for
/// the board (ADR 0178); else each seat's turn, so that a round of several is seen turn by turn.
fn cap_at(table: &Table) -> Cap {
    if table.timed_game() {
        Cap::Whole(TIMED_CAP)
    } else {
        Cap::Each(CAP)
    }
}

/// Shows events: the table takes each, in order, and is read again where one was missed.
fn show_events(watch: &mut ResMut<WatchStatus>, net: &Net, events: Vec<Event>) {
    let id = watch.id;
    let Some(table) = watch.bypass_change_detection().table.as_mut() else {
        return;
    };
    let mut changed = false;
    let mut other_game = false;
    for event in events {
        // Who a seat is changed, and with it the game (its id, its start): it is opened again.
        other_game |= matches!(&event, Event::State { reason, .. } if reason == "faction");
        match table.apply(&event) {
            Step::Changed => changed = true,
            Step::Unchanged => {}
            Step::Reload => net.send(Request::Reload { watch: id }),
        }
    }
    if other_game {
        watch.retry_in = Some(Timer::new(Duration::ZERO, TimerMode::Once));
    }
    if changed {
        watch.set_changed();
    }
}

/// An event as it arrives: a move goes through the pace (the player's own at once, with what
/// waits ahead of it), and anything else shows what waits first, then itself.
fn take_event(
    watch: &mut ResMut<WatchStatus>,
    net: &Net,
    paced: Option<&mut Paced>,
    (pace, confirm): (Pace, bool),
    event: Event,
) {
    let id = watch.id;
    let (Some(paced), Some(table)) = (paced, watch.bypass_change_detection().table.as_mut()) else {
        return show_events(watch, net, vec![event]);
    };
    let now = Instant::now();
    let confirm = confirm && confirms_at(table);
    let waiting = paced.of(id).waiting() > 0;
    let staged = table.staged().is_some();
    let pacer = &mut paced.pacer;
    let due = match &event {
        Event::Move {
            seq,
            state,
            by,
            impulse,
            made_for,
            ..
        } => {
            // The clocks follow the server, whatever the board shows.
            table.arrived(*seq, state);
            let own = !made_for
                && by.is_some_and(|by| table.game.seats.iter().any(|s| s.seat == by && s.yours));
            let (impulse, gaps, cap) = (*impulse, gaps_at(table, pace), cap_at(table));
            if (confirm || staged) && !own {
                // Shown by `release_moves`, no further than the end of a turn, and once every
                // stage of the last has been.
                pacer.wait(event, impulse);
                return;
            }
            pacer.push(event, impulse, now, own, gaps, cap)
        }
        // Nothing passes a turn that waits to be confirmed, nor a move with stages to show.
        _ if (confirm || staged) && waiting => {
            pacer.wait_behind(event);
            return;
        }
        _ => {
            let mut all = pacer.flush(now);
            all.push(event);
            all
        }
    };
    show_events(watch, net, due);
}

/// Tells a test room's table of something that happens in it (`test_room.rs`), as a game's is told
/// of a move: at the player's pace, after what waits.
pub fn tell(
    watch: &mut ResMut<WatchStatus>,
    net: &Net,
    paced: Option<&mut Paced>,
    pace: Pace,
    event: Event,
) {
    take_event(watch, net, paced, (pace, false), event);
}

/// Asks for the moves of a table that marks those since the player's last, once.
fn ask_moves(net: Res<Net>, mut watch: ResMut<WatchStatus>) {
    let id = watch.id;
    let Some(table) = watch
        .bypass_change_detection()
        .table
        .as_mut()
        .filter(|t| t.wants_moves())
    else {
        return;
    };
    table.moves_asked = true;
    net.send(Request::Moves { watch: id });
}

/// Shows the moves held back that are due.
fn release_moves(
    net: Res<Net>,
    mut watch: ResMut<WatchStatus>,
    mut paced: ResMut<Paced>,
    pace: Option<Res<MovePace>>,
    confirm: Option<Res<ConfirmTurns>>,
) {
    if paced.waiting() == 0 {
        return;
    }
    let pace = pace.map_or(Pace::Off, |p| p.0);
    let Some(table) = watch.table.as_ref() else {
        return;
    };
    if table.staged().is_some() {
        return;
    }
    let id = watch.id;
    let due = if confirm.is_some_and(|c| c.0) && confirms_at(table) {
        // One at a time, each looked at before the next, so that none passes the end of a
        // turn; and none while the player looks back, for they would not see it.
        paced.of(id);
        if !paced.confirmed() || table.again.as_ref().is_some_and(|a| a.look) {
            return;
        }
        let gaps = pace.gaps().filter(|_| !paced.hurried);
        let one = paced.pacer.one(Instant::now(), gaps);
        paced.unlooked = one.is_some();
        one.into_iter().collect()
    } else {
        let (gaps, cap) = (gaps_at(table, pace), cap_at(table));
        paced.of(id).due(Instant::now(), gaps, cap)
    };
    if !due.is_empty() {
        show_events(&mut watch, &net, due);
    }
}

/// While moves wait, or stages of the last (`stages.rs`), a click or a key shows them all. While they wait, the seat on impulse in
/// the position shown is another's, so the board offers nothing a click would choose. Turning
/// or sliding the camera to watch them (the right and middle buttons, `camera::KEYS`) does not.
fn show_the_rest(
    net: Res<Net>,
    mut watch: ResMut<WatchStatus>,
    mut paced: ResMut<Paced>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Option<Res<InputFocus>>,
    confirm: Option<Res<ConfirmTurns>>,
) {
    let staged = watch.table.as_ref().is_some_and(|t| t.staged().is_some());
    if paced.waiting() == 0 && !staged {
        paced.hurried = false;
        return;
    }
    let clicked = mouse.is_some_and(|m| m.just_pressed(MouseButton::Left));
    // Not a key typed in a field, nor one that moves the camera.
    let pressed = focus.is_none_or(|f| f.get().is_none())
        && keys.is_some_and(|k| {
            k.get_just_pressed()
                .any(|key| !crate::camera::KEYS.contains(key))
        });
    if !clicked && !pressed {
        return;
    }
    if confirm.is_some_and(|c| c.0) && watch.table.as_ref().is_some_and(confirms_at) {
        // The rest of this turn, and no further.
        paced.hurried = !paced.gated && !paced.fought;
        return;
    }
    let id = watch.id;
    let all = paced.of(id).flush(Instant::now());
    if staged && let Some(table) = &mut watch.table {
        table.end_stages();
    }
    show_events(&mut watch, &net, all);
}

// A system: each resource it fills is a parameter.
/// What a reply may change of the looks: a look the server offers, the pictures on the games'
/// cards, and the book of the game watched.
type Looks<'w> = (
    Option<ResMut<'w, Downloads>>,
    Option<Res<'w, crate::appearance::Appearances>>,
    Option<ResMut<'w, crate::card_pictures::Making>>,
    Option<ResMut<'w, crate::codex::Library>>,
    Option<ResMut<'w, crate::stock::Stock>>,
);

/// How the moves of the game watched are shown: those that wait, the player's pace, and whether
/// they confirm each turn.
type Pacing<'w> = (
    Option<ResMut<'w, Paced>>,
    Option<Res<'w, MovePace>>,
    Option<Res<'w, ConfirmTurns>>,
);

/// What stands beside a game: *Show again*, its chat, and looking back; or a test room, which is
/// none.
type Beside<'w> = (
    Option<ResMut<'w, again::AgainRun>>,
    Option<ResMut<'w, crate::chat::GameChat>>,
    Option<ResMut<'w, LookBack>>,
    Option<ResMut<'w, crate::reactions::Reactions>>,
    Option<ResMut<'w, crate::test_room::TestRoom>>,
);

/// What is said outside a game: the global chat, and with friends.
type Talking<'w> = (
    Option<ResMut<'w, crate::global_chat::GlobalChat>>,
    Option<ResMut<'w, crate::direct_messages::DirectMessages>>,
);

/// The server's answer to what the turn may select next.
fn take_selections(
    net: &Net,
    watch: &mut ResMut<WatchStatus>,
    asked_at: u64,
    made: &[String],
    result: Result<Box<Selections>, Problem>,
) {
    let w = watch.bypass_change_detection();
    let Some(turn) = w.turn.as_mut().filter(|t| {
        t.asked_at == asked_at
            && t.stage == crate::play::Stage::Asking
            && t.made_notations() == made
    }) else {
        // For a question no longer asked: the player went back, or the game moved on.
        return;
    };
    let outcome = match result {
        Ok(selections) => turn.answered(*selections),
        Err(problem) => {
            warn!("could not read the legal selections: {}", problem.message());
            turn.ask_failed(problem);
            Outcome::Changed
        }
    };
    watch.set_changed();
    crate::play::follow(net, watch, outcome);
}

/// The turn's move was refused.
fn take_refusal(net: &Net, watch: &mut ResMut<WatchStatus>, asked_at: u64, problem: Problem) {
    let Some(turn) = watch.turn.as_mut().filter(|t| t.asked_at == asked_at) else {
        return;
    };
    warn!("the move was refused: {}", problem.message());
    // Refused because the game moved on: read where it stands.
    let moved_on = matches!(problem, Problem::Refused { status: 409, .. });
    turn.send_failed(problem);
    ask(net, watch);
    if moved_on {
        net.send(Request::Reload { watch: watch.id });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn poll_network(
    net: Res<Net>,
    mut status: ResMut<ServerStatus>,
    mut watch: ResMut<WatchStatus>,
    mut list: ResMut<GameList>,
    mut new_game: ResMut<NewGame>,
    mut signing: ResMut<Signing>,
    mut friends: ResMut<Friends>,
    mut call: ResMut<DirectCalling>,
    mut voice: ResMut<VoiceChat>,
    (screen, mut login, mut link): Screens,
    (mut downloads, appearances, mut making, mut library, mut stock): Looks,
    mut update: Option<ResMut<crate::update::panel::UpdateState>>,
    (mut paced, pace, confirm): Pacing,
    (mut again, mut chat, mut back, mut reactions, mut test_room): Beside,
    (mut global, mut direct): Talking,
) {
    let pace = pace.map_or(Pace::Off, |p| p.0);
    let on_login = screen.as_deref() == Some(&Screen::Login);
    let replies = net.replies.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        match replies.try_recv() {
            Ok(Reply::Opened {
                watch: id,
                opened,
                laid,
            }) if id == watch.id => {
                if let (Some(room), Some(laid)) = (test_room.as_mut(), laid) {
                    room.opened(id, *laid);
                }
                // A game whose look the server offers waits for it (`downloads`).
                if let (Some(downloads), Some(appearances)) = (downloads.as_mut(), &appearances)
                    && downloads.wants(&opened.info, appearances)
                {
                    now_in(&mut watch, &opened);
                    watch.problem = None;
                    downloads.hold(&net, id, opened);
                    continue;
                }
                // One whose table is not laid yet waits for what it is drawn with (`stock`).
                if let (Some(stock), Some(appearances)) = (stock.as_mut(), &appearances)
                    && watch.table.is_none()
                    && stock.wants(&opened.info, appearances)
                {
                    new_game.form = None;
                    now_in(&mut watch, &opened);
                    watch.problem = None;
                    stock.hold(crate::stock::Held::new(id, opened));
                    continue;
                }
                // Opened again: the turn that waited under *Show again* goes on.
                if let Some(again) = again.as_mut() {
                    again.end(&mut watch);
                }
                // What was set up is made: nothing to go back to.
                new_game.form = None;
                open_table(&mut watch, *opened);
                ask_reopened(&net, &watch);
            }
            Ok(Reply::Event { watch: id, event }) if id == watch.id => {
                if watch.table.is_none() {
                    // A game held for its look reads what it missed once it is drawn.
                    if let Some(downloads) = downloads.as_mut().filter(|d| d.holds(id)) {
                        downloads.missed(id, &event);
                    }
                    if let Some(stock) = stock.as_mut() {
                        stock.missed(id, &event);
                    }
                    continue;
                }
                let how = (pace, confirm.as_ref().is_some_and(|c| c.0));
                take_event(&mut watch, &net, paced.as_deref_mut(), how, *event);
            }
            Ok(Reply::Arranged {
                watch: id,
                asked,
                result,
            }) if id == watch.id => {
                if let Some(room) = test_room.as_mut() {
                    room.arranged(asked, result);
                }
            }
            Ok(Reply::Reloaded { watch: id, state }) if id == watch.id => {
                // Read again, the game stands where it is: what waited is shown first.
                if let Some(paced) = paced.as_deref_mut() {
                    let waited = paced.of(id).flush(Instant::now());
                    show_events(&mut watch, &net, waited);
                }
                if let Some(table) = watch.bypass_change_detection().table.as_mut()
                    && table.reloaded(*state)
                {
                    watch.set_changed();
                }
            }
            Ok(Reply::Moves { watch: id, result }) if id == watch.id => match result {
                Ok(list) => {
                    if let Some(table) = watch.bypass_change_detection().table.as_mut() {
                        table.set_moves(list);
                        watch.set_changed();
                    }
                }
                // Not asked for again: the last move is marked, as at a table of two.
                Err(problem) => {
                    warn!("could not read the moves: {}", problem.message());
                    if let Some(back) = back.as_mut() {
                        back.list_problem = Some(problem);
                    }
                }
            },
            Ok(Reply::Past {
                watch: id,
                asked,
                result,
            }) if id == watch.id => {
                if let Some(back) = back.as_mut() {
                    back.arrived(&net, &mut watch, asked, result);
                }
            }
            Ok(Reply::Told { watch: id, result }) if id == watch.id => {
                if let Some(back) = back.as_mut() {
                    back.told_arrived(result);
                }
            }
            Ok(Reply::StateAt {
                watch: id,
                run,
                frame,
                result,
            }) if id == watch.id => {
                if let Some(again) = again.as_mut() {
                    again.arrived(run, frame, result);
                }
            }
            Ok(Reply::WatchFailed { watch: id, problem }) if id == watch.id => {
                let over = watch.table.as_ref().is_some_and(Table::finished);
                if over {
                    // A finished game's socket may close; there is nothing more to see.
                    continue;
                }
                warn!("watching: {}", problem.message());
                // A game that was showing is opened again by itself; one that never opened waits
                // for the player.
                watch.retry_in = (watch.table.is_some() || problem.worth_retrying())
                    .then(|| Timer::new(RETRY_AFTER, TimerMode::Once));
                watch.problem = Some(problem);
            }
            Ok(Reply::Selections {
                watch: id,
                asked_at,
                made,
                result,
            }) if id == watch.id => {
                let take = |watch: &mut ResMut<WatchStatus>| {
                    take_selections(&net, watch, asked_at, &made, result)
                };
                match again.as_mut() {
                    Some(again) => again.with_turn(&mut watch, take),
                    None => take(&mut watch),
                }
            }
            Ok(Reply::Played {
                watch: id,
                asked_at,
                result,
            }) if id == watch.id => {
                let Err(problem) = result else {
                    // Taken: the turn ends when the move arrives on the socket.
                    continue;
                };
                let take =
                    |watch: &mut ResMut<WatchStatus>| take_refusal(&net, watch, asked_at, problem);
                match again.as_mut() {
                    Some(again) => again.with_turn(&mut watch, take),
                    None => take(&mut watch),
                }
            }
            Ok(Reply::Resigned { watch: id, result }) if id == watch.id => {
                watch.resign = match result {
                    // Done when the game's end arrives on the socket.
                    Ok(()) => Resign::Sent,
                    Err(problem) => {
                        warn!("could not resign: {}", problem.message());
                        Resign::Failed(problem)
                    }
                };
            }
            Ok(Reply::Reactions {
                watch: id,
                changed,
                result,
            }) if id == watch.id => {
                if let Some(reactions) = reactions.as_mut() {
                    reactions.arrived(changed, result);
                }
            }
            Ok(Reply::Lobby {
                watch: id,
                call,
                result,
            }) if id == watch.id => match result {
                // Done when the seats arrive on the socket; having left, there is nothing more
                // to do at this table.
                Ok(()) if call == LobbyCall::Leave => {
                    stop_watching(&net, &mut watch);
                    reconnect(&net, &mut status);
                }
                Ok(()) => {}
                Err(problem) => {
                    warn!("the lobby: {}", problem.message());
                    watch.lobby_problem = Some(problem);
                }
            },
            // For a watch that has since been replaced.
            Ok(
                Reply::Opened { .. }
                | Reply::Event { .. }
                | Reply::Arranged { .. }
                | Reply::Reloaded { .. }
                | Reply::Moves { .. }
                | Reply::StateAt { .. }
                | Reply::Past { .. }
                | Reply::Told { .. }
                | Reply::WatchFailed { .. }
                | Reply::Selections { .. }
                | Reply::Played { .. }
                | Reply::Resigned { .. }
                | Reply::Reactions { .. }
                | Reply::Lobby { .. },
            ) => {}
            Ok(Reply::Games { asked, result }) => {
                if asked != list.asked {
                    // For a query since replaced.
                    continue;
                }
                match result {
                    Ok(Listed { games, own }) => {
                        if list.games != games || list.own != own || list.problem.is_some() {
                            list.games = games;
                            list.own = own;
                            list.problem = None;
                        }
                    }
                    Err(problem) => {
                        warn!("could not list the games: {}", problem.message());
                        if list.problem.as_ref() != Some(&problem) {
                            list.problem = Some(problem);
                        }
                    }
                }
            }
            Ok(Reply::GameInfo {
                game_def_id,
                result,
            }) => {
                if let Some(making) = making.as_mut() {
                    making.answered(game_def_id, result.map(|info| *info));
                }
            }
            Ok(Reply::Codex {
                game_def_id,
                file,
                result,
            }) => {
                if let Some(library) = library.as_mut() {
                    library.arrived(game_def_id, file, result);
                }
            }
            Ok(Reply::Setup {
                game_def_id,
                result,
            }) => {
                if let Some(form) = new_game.form.as_mut().filter(|f| f.def_id == game_def_id) {
                    match result {
                        Ok(setup) => form.prepared(*setup),
                        Err(problem) => {
                            warn!("could not set up a game: {}", problem.message());
                            form.problem = Some(problem);
                        }
                    }
                }
            }
            Ok(Reply::SetupProfiles { family, result }) => {
                if let Some(form) = new_game.form.as_mut().filter(|f| f.family == family) {
                    form.saved(result);
                }
            }
            Ok(Reply::SignIn(result)) => {
                if let Some(SignIn::Done(_)) = signing.answered(result) {
                    // Who the client is has changed, and with it what it may see: read it all
                    // again, as that account.
                    reconnect(&net, &mut status);
                    // Logged in from the login screen: in once connected.
                    if let Some(login) = login.as_mut() {
                        login.entering = on_login;
                    }
                }
            }
            Ok(Reply::SetupSignIn { result, notice }) => {
                if let Some(notice) = notice {
                    warn!("{notice}");
                    status.notices.push(notice);
                }
                match result {
                    // As a sign-in typed on the login screen: in once connected.
                    Ok(_) => {
                        reconnect(&net, &mut status);
                        if let Some(login) = login.as_mut() {
                            login.entering = on_login;
                        }
                    }
                    Err(problem) => {
                        warn!("the setup file's sign-in code: {}", problem.message());
                        if let Some(login) = login.as_mut() {
                            login.entering = false;
                            login.problem = Some(problem);
                        }
                    }
                }
            }
            Ok(Reply::LinkTraded(result)) => {
                if let Some((title, body)) = crate::link::traded_notice(&result) {
                    warn!("{title}. {body}");
                    // Said over whatever shows by then, the game itself most often.
                    match link.as_mut() {
                        Some(open) => open.said = Some((title, body)),
                        None => status.notices.push(format!("{title}. {body}")),
                    }
                }
            }
            Ok(Reply::SignedOut(result)) => {
                if let Err(problem) = &result {
                    warn!("signing out: {}", problem.message());
                }
                signing.signed_out(result);
                // Logged out to the login screen: nothing to read until the player goes in.
                if !on_login {
                    reconnect(&net, &mut status);
                }
            }
            Ok(Reply::Friends(result)) => {
                if let Err(problem) = &result {
                    warn!("reading the friends list: {}", problem.message());
                }
                if friends.bypass_change_detection().read(result) {
                    friends.set_changed();
                }
            }
            Ok(Reply::FriendDone { call, result }) => {
                if let Err(problem) = &result {
                    warn!("friends: {}", problem.message());
                }
                if result.is_ok() {
                    friends::accepted(&net, &mut watch, &call);
                }
                friends.done(&call, result);
            }
            Ok(Reply::FriendSettings(result)) => match result {
                Ok(settings) => friends.settings = Some(settings),
                Err(problem) => {
                    warn!("friends settings: {}", problem.message());
                    friends.problem = Some(problem);
                }
            },
            Ok(Reply::AccountAddress(address)) => {
                if let Some(direct) = direct.as_mut() {
                    direct.ready(&net, address);
                }
            }
            Ok(Reply::Messages { with, result }) => {
                if let Err(problem) = &result {
                    warn!("reading the messages: {}", problem.message());
                }
                if let Some(direct) = direct.as_mut() {
                    direct.history(&with, result);
                }
            }
            Ok(Reply::DirectThreads(result)) => match result {
                Ok(threads) => {
                    if let Some(direct) = direct.as_mut() {
                        direct.threads(threads);
                    }
                }
                Err(problem) => {
                    warn!("reading what is unread: {}", problem.message());
                    if let Some(direct) = direct.as_mut() {
                        direct.threads_failed();
                    }
                }
            },
            Ok(Reply::DirectRead(read)) => {
                if let Some(direct) = direct.as_mut() {
                    direct.read_elsewhere(&net, read);
                }
            }
            Ok(Reply::Chat { room, result }) => {
                if let Some(chat) = chat.as_mut().filter(|c| c.is_in(&room)) {
                    chat.read(result);
                }
            }
            Ok(Reply::ChatLine { room, line }) => {
                if let Some(chat) = chat.as_mut().filter(|c| c.is_in(&room)) {
                    chat.arrived(*line);
                }
            }
            Ok(Reply::Said { room, result }) => {
                if let Some(chat) = chat.as_mut().filter(|c| c.is_in(&room)) {
                    chat.said(result);
                }
            }
            Ok(Reply::GlobalChat { result, seen }) => {
                if let Some(global) = global.as_mut() {
                    global.read(result, seen);
                }
            }
            Ok(Reply::GlobalLine(line)) => {
                if let Some(global) = global.as_mut() {
                    global.arrived(*line);
                }
            }
            Ok(Reply::GlobalSaid(result)) => {
                if let Some(global) = global.as_mut() {
                    global.said(result);
                }
            }
            Ok(Reply::MayGlobal(result)) => {
                if let Some(global) = global.as_mut() {
                    global.may(result);
                }
            }
            Ok(Reply::Written { to, result }) => {
                if let Some(direct) = direct.as_mut() {
                    direct.written(&to, result);
                }
            }
            Ok(Reply::Message(message)) => {
                if let Some(direct) = direct.as_mut() {
                    direct.received(*message);
                }
            }
            Ok(Reply::Called { to, join, result }) => {
                if let Err(problem) = &result {
                    warn!("the call: {}", problem.message());
                }
                call.called(&net, &to, join, result);
            }
            Ok(Reply::IceServers(result)) => {
                let me = direct.as_ref().and_then(|d| d.address());
                call.ice_servers(&net, me, result)
            }
            Ok(Reply::CallEvent(event)) => call.event(&net, event),
            Ok(Reply::CallSignal(signal)) => call.signal(*signal),
            Ok(Reply::VoiceJoined { room, result }) => voice.joined(&net, &room, result),
            Ok(Reply::VoicePeers { room, peers }) => voice.peers(&room, &peers),
            Ok(Reply::Voice { room, event }) => voice.event(&room, event),
            Ok(Reply::Update(news)) => {
                if let Some(update) = update.as_mut() {
                    update.news(news);
                }
            }
            Ok(Reply::Look(news)) => {
                if let Some(downloads) = downloads.as_mut() {
                    downloads.push(news);
                }
            }
            Ok(Reply::Connected(snapshot)) => {
                status.retry_in = None;
                // The connection lists every game; a narrower list is asked for again.
                if list.query == GameQuery::default() {
                    list.asked += 1;
                    if list.games != snapshot.games
                        || list.own != snapshot.own
                        || list.problem.is_some()
                    {
                        list.games = snapshot.games.clone();
                        list.own = snapshot.own.clone();
                        list.problem = None;
                    }
                } else {
                    ask_games(&net, &mut list);
                }
                // Only touch the resource when something changed, so screens rebuild only then.
                if status.connection != Connection::Ready(snapshot.clone()) {
                    status.connection = Connection::Ready(snapshot);
                }
            }
            Ok(Reply::Probed { asked, result }) => {
                if let Some(login) = login.as_mut() {
                    login.probed(asked, result);
                }
            }
            Ok(Reply::Failed(problem)) => {
                warn!("{}", problem.message());
                status.retry_in = problem
                    .worth_retrying()
                    .then(|| Timer::new(RETRY_AFTER, TimerMode::Once));
                status.connection = Connection::Failed(problem);
            }
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                let problem = Problem::Unreachable("The network thread stopped.".into());
                if status.connection != Connection::Failed(problem.clone()) {
                    error!("the network thread stopped");
                    status.connection = Connection::Failed(problem);
                    status.retry_in = None;
                }
                break;
            }
        }
    }
    if let Some(again) = again.as_mut() {
        again.end_with_table(&mut watch);
    }
}

/// Whether the main screen shows (rather than the login screen), for what only it does: trying
/// a lost server again, reading the list of games.
fn on_main(screen: Option<Res<Screen>>) -> bool {
    screen.as_deref() != Some(&Screen::Login)
}

fn retry_later(time: Res<Time>, net: Res<Net>, mut status: ResMut<ServerStatus>) {
    let Some(timer) = status.bypass_change_detection().retry_in.as_mut() else {
        return;
    };
    if timer.tick(time.delta()).just_finished() {
        status.retry_in = None;
        status.connection = Connection::Connecting;
        net.send(Request::Connect);
    }
}

/// F5 connects again, as in a browser.
fn refresh_now(keys: Res<ButtonInput<KeyCode>>, net: Res<Net>, mut status: ResMut<ServerStatus>) {
    if keys.just_pressed(KeyCode::F5) {
        reconnect(&net, &mut status);
    }
}

/// How often the list of games is read again while it is on screen.
pub const GAMES_EVERY: Duration = Duration::from_secs(5);

/// The server's unfinished games, as the list shows them: what was asked for and what came back.
#[derive(Resource, Debug)]
pub struct GameList {
    pub query: GameQuery,
    /// The name of the game `query.family` stands for, to show.
    pub family_name: String,
    pub games: Vec<OpenGame>,
    /// The unfinished games this client has a seat in, whether or not `games` has them.
    pub own: Vec<OwnGame>,
    /// Only those: the games of `own`, by the *My Games* filter. It is the client's own narrowing
    /// and is not asked of the server.
    pub mine: bool,
    /// Why the last reading failed; the games shown are from the one before.
    pub problem: Option<Problem>,
    /// Numbers each question, so that the answer to an older one is dropped.
    asked: u64,
    refresh: Timer,
}

impl Default for GameList {
    fn default() -> Self {
        GameList {
            query: GameQuery::default(),
            family_name: String::new(),
            games: vec![],
            own: vec![],
            mine: false,
            problem: None,
            asked: 0,
            refresh: Timer::new(GAMES_EVERY, TimerMode::Repeating),
        }
    }
}

/// Lists the games that match `query` in place of the current ones, from now on.
pub fn find_games(net: &Net, list: &mut GameList, query: GameQuery, family_name: String) {
    list.query = query;
    list.family_name = family_name;
    ask_games(net, list);
}

fn ask_games(net: &Net, list: &mut GameList) {
    list.asked += 1;
    list.refresh.reset();
    net.send(Request::Games {
        query: list.query.clone(),
        asked: list.asked,
    });
}

/// Reads the list again every few seconds while it is on screen: connected, and no game open.
fn refresh_games(
    time: Res<Time>,
    net: Res<Net>,
    status: Res<ServerStatus>,
    watch: Res<WatchStatus>,
    mut list: ResMut<GameList>,
) {
    if watch.is_watching() || !matches!(status.connection, Connection::Ready(_)) {
        return;
    }
    let list = list.bypass_change_detection();
    if list.refresh.tick(time.delta()).just_finished() {
        ask_games(&net, list);
    }
}

/// The game being watched, if any, for screens to draw.
#[derive(Resource, Debug, Default)]
pub struct WatchStatus {
    /// Numbers each watch, so that replies to an earlier one are dropped.
    id: u64,
    pub target: Option<Target>,
    /// The game, once it has been opened.
    pub table: Option<Table>,
    /// Why it could not be opened, or was lost.
    pub problem: Option<Problem>,
    /// When a lost game will be opened again by itself.
    pub retry_in: Option<Timer>,
    /// This client's seat's impulse, while the game waits for it.
    pub turn: Option<Turn>,
    /// Giving up the game, for the seat this client plays.
    pub resign: Resign,
    /// Why the server turned down the last thing asked of the lobby.
    pub lobby_problem: Option<Problem>,
}

/// Where resigning stands. It takes two presses of the button, as it cannot be taken back.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Resign {
    #[default]
    No,
    /// Asked once: the panel asks whether the player is sure.
    Confirming,
    /// Sent and taken; the game's end is on its way.
    Sent,
    Failed(Problem),
}

impl WatchStatus {
    pub fn is_watching(&self) -> bool {
        self.target.is_some()
    }

    /// The game that is open or being opened, by its definition's id; none for a room whose game
    /// is not known yet.
    pub fn game(&self) -> Option<&str> {
        if let Some(table) = &self.table {
            return Some(&table.info.id);
        }
        match self.target.as_ref()? {
            Target::Bots { game_def_id }
            | Target::AgainstBots { game_def_id }
            | Target::Host { game_def_id } => Some(game_def_id),
            Target::Start(settings) => Some(&settings.game_def_id),
            Target::TestRoom(start) => Some(&start.game_def_id),
            Target::Join(_) | Target::Room(_) => None,
        }
    }

    /// The number of this watch: a reply for another is dropped.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Starts a watch of a room, as `watch` does, with no thread to tell.
    #[cfg(test)]
    pub fn start_for_test(&mut self) -> u64 {
        self.id += 1;
        self.target = Some(Target::Room("AB12CD".into()));
        self.id
    }

    /// Stops the watch started for a test.
    #[cfg(test)]
    pub fn stop_for_test(&mut self) {
        self.target = None;
    }

    /// The position to draw what lies on the table from: the game's, or, while this client
    /// builds a move of several selections, the server's preview of it after those made (a
    /// team picked, before the card that ends the impulse is chosen).
    pub fn shown(&self) -> Option<&api::Position> {
        let table = self.table.as_ref()?;
        Some(
            self.turn
                .as_ref()
                .and_then(Turn::preview)
                .unwrap_or(&table.state.state),
        )
    }
}

/// From now on a lost socket reopens this room, not another bot match. A test room has none.
fn now_in(watch: &mut WatchStatus, opened: &Opened) {
    if !matches!(watch.target, Some(Target::TestRoom(_))) {
        watch.target = Some(Target::Room(opened.room_code.clone()));
    }
}

/// Puts a game opened on the table.
pub fn open_table(watch: &mut WatchStatus, opened: Opened) {
    now_in(watch, &opened);
    watch.table = Some(Table::new(opened));
    watch.problem = None;
}

/// Starts watching, in place of whatever was watched before.
pub fn watch(net: &Net, status: &mut WatchStatus, target: Target) {
    status.id += 1;
    status.target = Some(target.clone());
    status.table = None;
    status.problem = None;
    status.retry_in = None;
    status.turn = None;
    status.resign = Resign::No;
    status.lobby_problem = None;
    net.send(Request::Watch {
        target,
        watch: status.id,
    });
}

pub fn stop_watching(net: &Net, status: &mut WatchStatus) {
    status.id += 1;
    status.target = None;
    status.table = None;
    status.problem = None;
    status.retry_in = None;
    status.turn = None;
    status.resign = Resign::No;
    status.lobby_problem = None;
    net.send(Request::StopWatching);
}

fn rewatch_later(time: Res<Time>, net: Res<Net>, mut status: ResMut<WatchStatus>) {
    let Some(timer) = status.bypass_change_detection().retry_in.as_mut() else {
        return;
    };
    if timer.tick(time.delta()).just_finished()
        && let Some(target) = status.target.clone()
    {
        // Keep the table showing while it opens again.
        status.id += 1;
        status.retry_in = None;
        status.problem = None;
        net.send(Request::Watch {
            target,
            watch: status.id,
        });
    }
}

/// Gives up the watched game, for the seat this client plays.
pub fn resign(net: &Net, status: &mut WatchStatus) {
    let Some(player_name) = status
        .table
        .as_ref()
        .filter(|t| !t.finished())
        .and_then(|t| t.yours())
        .map(|s| s.name.clone())
    else {
        return;
    };
    status.resign = Resign::Sent;
    net.send(Request::Resign {
        watch: status.id,
        player_name,
    });
}

/// Before the watched game starts, does `call` for the seat this client plays.
pub fn lobby(net: &Net, status: &mut WatchStatus, call: LobbyCall) {
    let Some(player_name) = status
        .table
        .as_ref()
        .filter(|t| t.state.status == "waiting")
        .and_then(|t| t.yours())
        .map(|s| s.name.clone())
    else {
        return;
    };
    status.lobby_problem = None;
    net.send(Request::Lobby {
        watch: status.id,
        player_name,
        call,
    });
}

/// Asks what the turn may select next, after the selections it has made.
pub fn ask(net: &Net, status: &WatchStatus) {
    if let Some(turn) = &status.turn {
        net.send(Request::Selections {
            watch: status.id,
            asked_at: turn.asked_at,
            made: turn.made_notations(),
            ply: turn.ply,
        });
    }
}

/// Asks again for a turn that was waiting when its game's connection was lost: the answer is
/// lost with it, or is for the watch before.
pub fn ask_reopened(net: &Net, status: &WatchStatus) {
    let waits = |t: &crate::play::Turn, table: &Table| {
        t.stage == crate::play::Stage::Asking && t.asked_at == table.state.move_seq
    };
    if let (Some(turn), Some(table)) = (&status.turn, &status.table)
        && waits(turn, table)
    {
        ask(net, status);
    }
}

/// Sends the turn's move, for the seat this client plays.
pub fn play(net: &Net, status: &WatchStatus, notation: String, ply: u64) {
    let (Some(turn), Some(table)) = (&status.turn, &status.table) else {
        return;
    };
    let Some(player_name) = table.yours().map(|s| s.name.clone()) else {
        return;
    };
    net.send(Request::Play {
        watch: status.id,
        asked_at: turn.asked_at,
        player_name,
        notation,
        ply,
    });
}

/// Connects again now, whatever the state.
/// Whether a setup file's sign-in code is used up by this answer: it signed the client in, or
/// the server turned it down (it works once, and for a day). An answer that never reached the
/// sign-in leaves it good.
fn setup_code_used(result: &Result<SignIn, Problem>) -> bool {
    matches!(result, Ok(_) | Err(Problem::Refused { .. }))
}

pub fn reconnect(net: &Net, status: &mut ServerStatus) {
    status.retry_in = None;
    if !matches!(status.connection, Connection::Ready(_)) {
        status.connection = Connection::Connecting;
    }
    net.send(Request::Connect);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::api::{Board, Game, GameInfo, GameSeat, Gesture, LegalSelection};
    use crate::play::{self, Stage};
    use bevy::ecs::system::RunSystemOnce;
    use std::sync::Arc;

    pub(crate) fn opened() -> Opened {
        Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: vec![],
                board: Board {
                    kind: "hex".into(),
                    positions: vec![],
                    boards: vec![],
                    regions: Default::default(),
                },
                actions: vec![],
                goals: vec![],
                pieces: vec![],
                counters: vec![],
                opening: None,
                reserves: Default::default(),
                cards: None,
                engine: String::new(),
                clients: Vec::new(),
                endings: Default::default(),
                start: None,
                preview: Default::default(),
                sample_view: None,
                display: None,
            },
            game: Game {
                game_def_id: "g".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: Some(1),
                reservations: vec![],
                seats: vec![
                    GameSeat {
                        seat: 1,
                        color: "red".into(),
                        name: "Ana".into(),
                        bot: String::new(),
                        yours: true,
                    },
                    GameSeat {
                        seat: 2,
                        color: "blue".into(),
                        name: "Bot".into(),
                        bot: "mcts".into(),
                        yours: false,
                    },
                ],
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(1),
                move_seq: 2,
                ..Default::default()
            },
            bots: vec![],
            factions: Default::default(),
        }
    }

    /// A table of four seats, the first this client's and the others bots', with moves played
    /// up to the `played`th selection.
    fn four_seats() -> Table {
        let mut o = opened();
        let seat = |seat: u32, bot: &str, yours: bool| GameSeat {
            seat,
            color: format!("c{seat}"),
            name: if yours {
                "Ana".into()
            } else {
                format!("Bot {seat}")
            },
            bot: bot.into(),
            yours,
        };
        o.info.seats = (1..=4)
            .map(|seat| crate::net::api::SeatDef {
                seat,
                color: format!("c{seat}"),
                label: format!("Seat {seat}"),
                colors: vec![],
            })
            .collect();
        o.game.seats = vec![
            seat(1, "", true),
            seat(2, "random", false),
            seat(3, "random", false),
            seat(4, "random", false),
        ];
        o.state.move_seq = 0;
        o.state.ply = 0;
        Table::new(o)
    }

    /// The `seq`th selection, by `seat`, the whole of impulse `seq`.
    fn played(seq: u64, seat: u32, made_for: bool) -> Box<Event> {
        Box::new(Event::Move {
            seq,
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(seat % 4 + 1),
                move_seq: seq,
                ply: seq,
                server_time: format!("2026-12-01T00:00:{seq:02}Z"),
                ..Default::default()
            },
            by: Some(seat),
            impulse: seq,
            made_for,
            played: Default::default(),
        })
    }

    /// A table of four seats with the moves listed as the server would: seat 2, Ana (1), seat 3,
    /// Ana's answer to a reaction, seat 4, and seat 2's pass. Her last full turn is the second,
    /// so three moves are marked.
    fn council_app() -> (App, Receiver<Request>, Sender<Reply>) {
        let (net, requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .init_resource::<Paced>()
            .init_resource::<again::AgainRun>()
            .init_resource::<LookBack>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(MovePace(Pace::Off))
            .add_systems(PreUpdate, poll_network)
            .add_systems(
                Update,
                (again::end_on_input, again::advance, ask_moves, past::keep).chain(),
            );
        let mut table = four_seats();
        table.state.move_seq = 6;
        table.state.ply = 6;
        table.state.state.cells.insert("live".into(), vec![]);
        app.insert_resource(WatchStatus {
            id: 3,
            table: Some(table),
            ..Default::default()
        });
        app.insert_resource(net);
        (app, requests, replies)
    }

    fn listed() -> Vec<crate::moves::MoveRecord> {
        let rec =
            |ply: u64, seat: u32, from: &str, to: &str, reaction: bool| crate::moves::MoveRecord {
                ply,
                seat: Some(seat),
                reaction,
                parts: vec![crate::moves::Part {
                    from: from.into(),
                    to: to.into(),
                    ..Default::default()
                }],
                ..Default::default()
            };
        vec![
            rec(1, 2, "b1", "b2", false),
            rec(2, 1, "a1", "a2", false),
            rec(3, 3, "c1", "c2", false),
            rec(4, 1, "a2", "a3", true),
            rec(5, 4, "d1", "d2", false),
            rec(6, 2, "", "", false),
        ]
    }

    fn table_of(app: &App) -> Table {
        app.world().resource::<WatchStatus>().table.clone().unwrap()
    }

    fn asked(requests: &Receiver<Request>) -> Vec<Request> {
        requests.try_iter().collect()
    }

    fn toggle(app: &mut App) {
        app.world_mut()
            .run_system_once(
                |net: Res<Net>,
                 mut watch: ResMut<WatchStatus>,
                 mut run: ResMut<again::AgainRun>| {
                    run.toggle(&net, &mut watch, None)
                },
            )
            .unwrap();
    }

    fn frame(ply: u64) -> GameState {
        GameState {
            status: "active".into(),
            move_seq: ply,
            ply,
            impulse_seat: Some(3),
            ..Default::default()
        }
    }

    /// The moves are asked for once, and what is read marks the moves since the player's own.
    #[test]
    fn a_table_of_four_reads_its_moves_once_and_marks_those_since_the_players_own() {
        let (mut app, requests, replies) = council_app();
        app.update();
        app.update();
        assert_eq!(asked(&requests), [Request::Moves { watch: 3 }], "once");
        // The list is a move longer than what is shown (one waits in the pace): it is cut.
        let mut list = listed();
        list.push(list[0].clone());
        replies
            .send(Reply::Moves {
                watch: 3,
                result: Ok(list),
            })
            .unwrap();
        app.update();
        let table = table_of(&app);
        assert_eq!(table.moves.as_ref().map(Vec::len), Some(6));
        let since = table.since();
        assert_eq!(since.from, 2);
        let seen: Vec<u32> = since.list.iter().map(|m| m.seat).collect();
        assert_eq!(seen, [3, 4, 2], "her answer is none of them");
        assert!(table.paints_last_move());
        // A failed read marks the last move, and is not asked again.
        let (mut app, requests, replies) = council_app();
        app.update();
        asked(&requests);
        replies
            .send(Reply::Moves {
                watch: 3,
                result: Err(Problem::Unreachable("down".into())),
            })
            .unwrap();
        app.update();
        app.update();
        assert!(asked(&requests).is_empty());
        assert!(table_of(&app).since().list.is_empty());
    }

    /// Show again: the position after her turn is read, then shown; a click ends it and the game
    /// is where it was; so does a move arriving live.
    #[test]
    fn show_again_shows_earlier_positions_and_a_click_or_a_live_move_ends_it() {
        let (mut app, requests, replies) = council_app();
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .set_moves(listed());
        let live = table_of(&app);
        toggle(&mut app);
        // The first position is the one after her turn (two moves).
        assert_eq!(
            asked(&requests),
            [Request::StateAt {
                watch: 3,
                run: 1,
                frame: 0,
                ply: 2
            }]
        );
        assert_eq!(
            table_of(&app).state,
            live.state,
            "nothing moves till it is read"
        );
        replies
            .send(Reply::StateAt {
                watch: 3,
                run: 1,
                frame: 0,
                result: Ok(Box::new(frame(2))),
            })
            .unwrap();
        app.update();
        let shown = table_of(&app);
        assert_eq!(shown.state.move_seq, 2, "the position after her turn");
        assert!(shown.last_marks().is_none(), "none of the moves since yet");
        assert!(!shown.to_play());
        assert!(
            matches!(
                asked(&requests)[..],
                [Request::StateAt {
                    frame: 1,
                    ply: 3,
                    ..
                }]
            ),
            "the next is read ahead"
        );
        // A click ends it, and the game stands where it stood.
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(table_of(&app), live);
        assert!(!app.world().resource::<again::AgainRun>().is_on());
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();

        // Again, and a live move arrives during it.
        toggle(&mut app);
        asked(&requests);
        replies
            .send(Reply::StateAt {
                watch: 3,
                run: 2,
                frame: 0,
                result: Ok(Box::new(frame(2))),
            })
            .unwrap();
        app.update();
        assert_eq!(table_of(&app).state.move_seq, 2);
        replies
            .send(Reply::Event {
                watch: 3,
                event: played(7, 3, false),
            })
            .unwrap();
        app.update();
        let after = table_of(&app);
        assert!(after.again.is_none());
        assert_eq!(after.state.move_seq, 7, "the game, with the move");
        assert!(!app.world().resource::<again::AgainRun>().is_on());
        // The new move joined the marks as the next number.
        assert_eq!(after.since().list.len(), 4);
    }

    /// A line of the chat changes nothing of the game (its panel is not drawn again), and goes
    /// only to the chat of its room; and a key typed in a field ends no run.
    #[test]
    fn a_chat_line_and_typing_leave_the_game_as_it_is() {
        #[derive(Resource, Default)]
        struct Changes(usize);
        let (mut app, _requests, replies) = council_app();
        app.init_resource::<Changes>()
            .init_resource::<crate::chat::GameChat>()
            .init_resource::<InputFocus>()
            .add_systems(
                Last,
                |watch: Res<WatchStatus>, mut changes: ResMut<Changes>| {
                    changes.0 += usize::from(watch.is_changed());
                },
            );
        app.update();
        let changes = app.world().resource::<Changes>().0;
        let line = Box::new(ChatLine {
            id: 1,
            ..Default::default()
        });
        for reply in [
            Reply::ChatLine {
                room: "AB12CD".into(),
                line: line.clone(),
            },
            Reply::Chat {
                room: "AB12CD".into(),
                result: Ok(vec![*line.clone()]),
            },
            Reply::Said {
                room: "AB12CD".into(),
                result: Ok(line),
            },
        ] {
            replies.send(reply).unwrap();
        }
        app.update();
        assert_eq!(app.world().resource::<Changes>().0, changes);
        assert!(
            !app.world()
                .resource::<crate::chat::GameChat>()
                .is_in("AB12CD"),
            "nowhere, the chat of that room not being open"
        );

        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .set_moves(listed());
        toggle(&mut app);
        assert!(app.world().resource::<again::AgainRun>().is_on());
        let field = app.world_mut().spawn_empty().id();
        app.insert_resource(InputFocus::from_entity(field));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyA);
        app.update();
        assert!(app.world().resource::<again::AgainRun>().is_on(), "typed");
    }

    fn back(app: &mut App, what: fn(&mut LookBack, &Net, &mut ResMut<WatchStatus>)) {
        app.world_mut()
            .run_system_once(
                move |net: Res<Net>, mut watch: ResMut<WatchStatus>, mut back: ResMut<LookBack>| {
                    what(&mut back, &net, &mut watch)
                },
            )
            .unwrap();
    }

    /// What was asked of the past: the number of each request, the move and the viewer.
    fn past(requests: &Receiver<Request>) -> Vec<(u64, u64, Option<String>)> {
        asked(requests)
            .into_iter()
            .filter_map(|r| match r {
                Request::Past {
                    asked, ply, viewer, ..
                } => Some((asked, ply, viewer)),
                _ => None,
            })
            .collect()
    }

    fn answer(app: &mut App, replies: &Sender<Reply>, asked: u64, ply: u64) {
        replies
            .send(Reply::Past {
                watch: 3,
                asked,
                result: Ok(Box::new(frame(ply))),
            })
            .unwrap();
        app.update();
    }

    /// Ana's table of four, at her turn, with a selection of her move made.
    fn looking_app() -> (App, Receiver<Request>, Sender<Reply>) {
        let (mut app, requests, replies) = council_app();
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            table.state.impulse_seat = Some(1);
            table.set_moves(listed());
            let mut turn = Turn::new(6);
            turn.stage = crate::play::Stage::Choosing;
            watch.turn = Some(turn);
        }
        app.add_systems(Update, play::start_turn);
        app.update();
        asked(&requests);
        (app, requests, replies)
    }

    /// A past position is shown while the game goes on under it, with nothing to play; the way
    /// back is to the position now.
    #[test]
    fn the_game_goes_on_while_a_player_looks_back() {
        let (mut app, requests, replies) = looking_app();
        back(&mut app, |b, net, watch| b.go(2, net, watch, (None, None)));
        app.update();
        let sent = asked(&requests);
        assert!(sent.contains(&Request::Told { watch: 3 }), "its story");
        assert!(sent.contains(&Request::Past {
            watch: 3,
            asked: 2,
            ply: 2,
            viewer: Some("Ana".into()),
        }));
        assert_eq!(table_of(&app).state.move_seq, 6, "until it is read");
        assert!(app.world().resource::<WatchStatus>().turn.is_none());
        answer(&mut app, &replies, 2, 2);
        assert_eq!(table_of(&app).looked_at(), Some(2));
        assert_eq!(table_of(&app).state.move_seq, 2);
        assert!(!table_of(&app).to_play());
        assert_eq!(
            table_of(&app).last_marks().map(|m| m.seat),
            table_of(&app).moves.as_ref().and_then(|l| l[1].seat),
            "the last move before the one looked at"
        );
        // A key and a click do nothing, as *Show again*'s would.
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(table_of(&app).looked_at(), Some(2));
        // A move arrives: the list has it, the table shows the old position, and the end and
        // the clock are the game's.
        replies
            .send(Reply::Event {
                watch: 3,
                event: played(7, 1, false),
            })
            .unwrap();
        app.update();
        let table = table_of(&app);
        assert_eq!(table.looked_at(), Some(2));
        assert_eq!(table.live().move_seq, 7);
        assert_eq!(table.moves.as_ref().map(Vec::len), Some(7));
        // A move missed is read again, under it as well.
        replies
            .send(Reply::Event {
                watch: 3,
                event: played(9, 3, false),
            })
            .unwrap();
        app.update();
        assert!(asked(&requests).contains(&Request::Reload { watch: 3 }));
        let mut now = frame(9);
        now.status = "finished".into();
        now.winner_seat = Some(3);
        replies
            .send(Reply::Reloaded {
                watch: 3,
                state: Box::new(now),
            })
            .unwrap();
        app.update();
        let table = table_of(&app);
        assert_eq!((table.looked_at(), table.state.move_seq), (Some(2), 2));
        assert!(table.finished() && table.state.winner_seat == Some(3));
        back(&mut app, |b, net, watch| b.now(net, watch));
        app.update();
        let table = table_of(&app);
        assert_eq!((table.looked_at(), table.state.move_seq), (None, 9));
        assert!(table.played.is_none(), "nothing plays its moment late");
        let w = app.world().resource::<WatchStatus>();
        assert!(w.turn.is_none(), "the move begun is of a game gone on");
    }

    #[test]
    fn the_move_being_built_comes_back_and_is_asked_about_again() {
        let (mut app, requests, replies) = looking_app();
        let mine = app.world().resource::<WatchStatus>().turn.clone();
        let there = |app: &mut App| {
            back(app, |b, net, watch| b.go(2, net, watch, (None, None)));
            app.update();
            let (n, ..) = past(&requests)[0];
            n
        };
        let n = there(&mut app);
        answer(&mut app, &replies, n, 2);
        back(&mut app, |b, net, watch| b.now(net, watch));
        app.update();
        assert_eq!(app.world().resource::<WatchStatus>().turn, mine);
        assert!(asked(&requests).is_empty());
        // Waiting for an answer as it was left: asked again. (The position is held by now.)
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .turn
            .as_mut()
            .unwrap()
            .stage = crate::play::Stage::Asking;
        back(&mut app, |b, net, watch| b.go(2, net, watch, (None, None)));
        app.update();
        assert_eq!(table_of(&app).looked_at(), Some(2));
        assert!(asked(&requests).is_empty(), "held, and told already");
        back(&mut app, |b, net, watch| b.now(net, watch));
        assert!(matches!(
            asked(&requests)[..],
            [Request::Selections { asked_at: 6, .. }]
        ));
        // While a move is being sent, the past waits.
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .turn
            .as_mut()
            .unwrap()
            .stage = crate::play::Stage::Sending;
        back(&mut app, |b, net, watch| b.go(2, net, watch, (None, None)));
        assert_eq!(app.world().resource::<LookBack>().target(), None);
    }

    #[test]
    fn stepping_on_reads_only_the_last_and_a_failure_leaves_what_is_shown() {
        let (mut app, requests, replies) = looking_app();
        for _ in 0..3 {
            back(&mut app, |b, net, watch| {
                b.step(-1, net, watch, (None, None))
            });
        }
        let (n, ply, _) = past(&requests)[0].clone();
        assert_eq!(ply, 5, "the first is on its way");
        assert!(past(&requests).is_empty(), "and no other meanwhile");
        answer(&mut app, &replies, n, 5);
        assert_eq!(table_of(&app).looked_at(), None, "it is not the target");
        let (n, ply, _) = past(&requests)[0].clone();
        assert_eq!(ply, 3);
        answer(&mut app, &replies, n, 3);
        assert_eq!(table_of(&app).looked_at(), Some(3));
        back(&mut app, |b, net, watch| {
            b.step(-1, net, watch, (None, None))
        });
        let (n, ..) = past(&requests)[0];
        replies
            .send(Reply::Past {
                watch: 3,
                asked: n,
                result: Err(Problem::Unreachable("down".into())),
            })
            .unwrap();
        app.update();
        let b = app.world().resource::<LookBack>();
        assert_eq!(b.target(), Some(3));
        assert!(b.problem.is_some());
        assert_eq!(table_of(&app).looked_at(), Some(3));
        // To the last move, and past it, is the game.
        back(&mut app, |b, net, watch| b.go(6, net, watch, (None, None)));
        assert_eq!(table_of(&app).looked_at(), None);
        back(&mut app, |b, net, watch| {
            b.step(1, net, watch, (None, None))
        });
        assert_eq!(app.world().resource::<LookBack>().target(), None);
    }

    /// Nothing of one seat's view is shown, or kept, once the seats held change.
    #[test]
    fn a_change_of_seat_forgets_what_the_other_saw() {
        let (mut app, requests, replies) = looking_app();
        back(&mut app, |b, net, watch| b.go(2, net, watch, (None, None)));
        let (n, ..) = past(&requests)[0];
        answer(&mut app, &replies, n, 2);
        back(&mut app, |b, net, watch| b.go(3, net, watch, (None, None)));
        let (late, ..) = past(&requests)[0];
        // Ana is at seat 3 now.
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let seats = &mut watch.table.as_mut().unwrap().game.seats;
            seats[0].yours = false;
            seats[2].yours = true;
            seats[2].name = "Bea".into();
        }
        app.update();
        assert_eq!(table_of(&app).looked_at(), None, "back at the game");
        // The answer for the seat held before is dropped, and nothing is held.
        answer(&mut app, &replies, late, 3);
        assert_eq!(table_of(&app).looked_at(), None);
        back(&mut app, |b, net, watch| b.go(2, net, watch, (None, None)));
        assert_eq!(past(&requests)[0].2.as_deref(), Some("Bea"), "read anew");
        answer(&mut app, &replies, late, 3);
        assert_eq!(table_of(&app).looked_at(), None, "still");
    }

    #[test]
    fn an_undo_returns_to_the_game_and_the_list_is_read_again() {
        let (mut app, requests, replies) = looking_app();
        back(&mut app, |b, net, watch| {
            b.show(net, watch, true);
            b.go(5, net, watch, (None, None));
        });
        let (n, ..) = past(&requests)[0];
        answer(&mut app, &replies, n, 5);
        asked(&requests);
        replies
            .send(Reply::Event {
                watch: 3,
                event: Box::new(Event::State {
                    reason: "undo".into(),
                    state: frame(5),
                    seats: vec![],
                    lobby: false,
                    host_seat: None,
                }),
            })
            .unwrap();
        app.update();
        let table = table_of(&app);
        assert_eq!((table.looked_at(), table.state.move_seq), (None, 5));
        assert_eq!(app.world().resource::<LookBack>().target(), None);
        assert_eq!(asked(&requests), [Request::Moves { watch: 3 }]);
        // And what was held of the moves taken back is gone.
        back(&mut app, |b, net, watch| b.go(4, net, watch, (None, None)));
        assert_eq!(past(&requests)[0].1, 4);
    }

    #[test]
    fn no_more_than_so_many_positions_are_held() {
        let mut kept = past::Kept::default();
        for ply in 0..past::KEPT as u64 + 3 {
            kept.put(ply, frame(ply));
            kept.put(ply, frame(ply));
        }
        assert!(kept.get(2).is_none() && kept.get(3).is_some());
        assert_eq!(kept.get(18).map(|s| s.move_seq), Some(18));
    }

    /// The button that started a run also ends it, and a position that cannot be read ends it.
    #[test]
    fn the_button_ends_what_it_started_and_a_failed_read_ends_the_run() {
        let (mut app, requests, replies) = council_app();
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .set_moves(listed());
        let live = table_of(&app);
        // A move being built (her turn is on): it waits, and is hers again.
        app.world_mut().resource_mut::<WatchStatus>().turn = Some(Turn::new(6));
        toggle(&mut app);
        assert!(
            app.world().resource::<WatchStatus>().turn.is_none(),
            "nothing is offered meanwhile"
        );
        toggle(&mut app);
        assert_eq!(
            app.world()
                .resource::<WatchStatus>()
                .turn
                .as_ref()
                .map(|t| t.asked_at),
            Some(6),
            "her pending move survives"
        );
        assert_eq!(table_of(&app), live, "the second press ends it");
        assert!(!app.world().resource::<again::AgainRun>().is_on());
        asked(&requests);
        toggle(&mut app);
        replies
            .send(Reply::StateAt {
                watch: 3,
                run: 2,
                frame: 0,
                result: Err(Problem::Unreachable("down".into())),
            })
            .unwrap();
        app.update();
        assert!(!app.world().resource::<again::AgainRun>().is_on());
        assert_eq!(table_of(&app), live);
    }

    /// A turn, and the one begun anew after it, knows which names are kinds of piece by the game's look.
    #[test]
    fn a_turn_knows_the_kinds_of_piece_its_games_look_has_models_for() {
        use crate::appearance::{Appearance, Appearances};

        let (mut app, _requests, _replies) = council_app();
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let table = watch.table.as_mut().unwrap();
        table.state.impulse_seat = Some(1);
        let look = format!(
            "games = [\"{}\"]\n[pieces.imp]\nmodel = \"models/chess/pawn.glb\"\n",
            table.info.id
        );
        let look = Appearance::parse(&look).unwrap();
        app.insert_resource(Appearances(vec![look]));
        app.add_systems(Update, play::start_turn);
        app.update();
        let turn = app.world().resource::<WatchStatus>().turn.clone().unwrap();
        for turn in [turn.afresh(), turn] {
            assert!(turn.kinds.draws("imp"));
            assert!(!turn.kinds.draws("forage"));
        }
    }

    /// Ana's table of four, at her turn, waiting for the server to say what she may select.
    fn waiting_app() -> (App, Receiver<Request>, Sender<Reply>) {
        let (mut app, requests, replies) = council_app();
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.target = Some(Target::Room("AB12CD".into()));
            let table = watch.table.as_mut().unwrap();
            table.state.impulse_seat = Some(1);
            table.set_moves(listed());
        }
        app.add_systems(Update, play::start_turn);
        app.update();
        assert_eq!(questions(&requests), 1);
        assert_eq!(stage(&app), Some(Stage::Asking));
        (app, requests, replies)
    }

    fn is_on(app: &App) -> bool {
        app.world().resource::<again::AgainRun>().is_on()
    }

    /// How often the server was asked what may be selected.
    fn questions(requests: &Receiver<Request>) -> usize {
        let asks = |r: &Request| matches!(r, Request::Selections { asked_at: 6, .. });
        asked(requests).iter().filter(|r| asks(r)).count()
    }

    fn say(app: &mut App, replies: &Sender<Reply>, reply: Reply) {
        replies.send(reply).unwrap();
        app.update();
    }

    fn may_select(watch: u64, result: Result<Selections, Problem>) -> Reply {
        Reply::Selections {
            watch,
            asked_at: 6,
            made: vec![],
            result: result.map(Box::new),
        }
    }

    fn down() -> Problem {
        Problem::Unreachable("down".into())
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum When {
        Before,
        During,
        After,
    }

    /// The answer to what may be selected reaches the turn whenever it comes, and is asked for
    /// once; so does one that could not be had.
    #[test]
    fn an_answer_reaches_the_turn_before_during_and_after_show_again() {
        for when in [When::Before, When::During, When::After] {
            for (result, then) in [
                (Ok(selections(&[], vec![place("a1")])), Stage::Choosing),
                (Err(down()), Stage::Failed),
                (
                    Err(Problem::Refused {
                        status: 403,
                        message: "no".into(),
                    }),
                    Stage::Failed,
                ),
            ] {
                let (mut app, requests, replies) = waiting_app();
                let answer = may_select(3, result);
                let mut answer = Some(answer);
                if when == When::Before {
                    say(&mut app, &replies, answer.take().unwrap());
                }
                toggle(&mut app);
                app.update();
                if when == When::During {
                    say(&mut app, &replies, answer.take().unwrap());
                    assert!(is_on(&app), "it goes on");
                    assert_eq!(stage(&app), None, "nothing is offered meanwhile");
                }
                toggle(&mut app);
                app.update();
                if when == When::After {
                    assert_eq!(stage(&app), Some(Stage::Asking));
                    say(&mut app, &replies, answer.take().unwrap());
                }
                assert_eq!(stage(&app), Some(then), "{when:?}");
                assert_eq!(questions(&requests), 0, "asked once, {when:?}");
            }
        }
    }

    /// A whole move that plays itself is sent when the answer comes, as without *Show again*.
    #[test]
    fn a_move_that_plays_itself_is_sent_during_show_again() {
        let (mut app, requests, replies) = waiting_app();
        let turn = |app: &mut App| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().clicks_only = true;
        };
        turn(&mut app);
        toggle(&mut app);
        app.update();
        let mut whole = selections(&[], vec![]);
        whole.complete = true;
        say(&mut app, &replies, may_select(3, Ok(whole)));
        let sent = asked(&requests);
        let plays = sent.iter().filter(|r| matches!(r, Request::Play { .. }));
        assert_eq!(plays.count(), 1);
        toggle(&mut app);
        assert_eq!(stage(&app), Some(Stage::Sending));
    }

    /// A move refused starts the turn again, whenever the refusal comes; the game moved on is
    /// read again.
    #[test]
    fn a_refused_move_starts_the_turn_again_before_during_and_after_show_again() {
        for when in [When::Before, When::During, When::After] {
            for status in [400, 409] {
                let (mut app, requests, replies) = waiting_app();
                app.world_mut()
                    .resource_mut::<WatchStatus>()
                    .turn
                    .as_mut()
                    .unwrap()
                    .stage = Stage::Sending;
                let refuse = |app: &mut App| {
                    let reply = Reply::Played {
                        watch: 3,
                        asked_at: 6,
                        result: Err(Problem::Refused {
                            status,
                            message: "no".into(),
                        }),
                    };
                    say(app, &replies, reply);
                };
                if when == When::Before {
                    refuse(&mut app);
                }
                toggle(&mut app);
                app.update();
                if when == When::During {
                    refuse(&mut app);
                }
                toggle(&mut app);
                app.update();
                if when == When::After {
                    refuse(&mut app);
                }
                assert_eq!(stage(&app), Some(Stage::Asking), "{when:?}");
                let w = app.world().resource::<WatchStatus>();
                assert!(w.turn.as_ref().unwrap().problem.is_some(), "it says why");
                let sent = asked(&requests);
                let read = sent.contains(&Request::Reload { watch: 3 });
                assert_eq!(read, status == 409);
                let asks = |r: &&Request| matches!(r, Request::Selections { asked_at: 6, .. });
                assert_eq!(sent.iter().filter(asks).count(), 1, "{when:?}");
                // The same question's answer.
                let answer = may_select(3, Ok(selections(&[], vec![place("a1")])));
                say(&mut app, &replies, answer);
                assert_eq!(stage(&app), Some(Stage::Choosing));
            }
        }
    }

    /// The connection is lost with the question, and the game opened again: the turn waiting
    /// asks again, whether *Show again* was on, over or never begun.
    #[test]
    fn a_turn_waiting_when_the_connection_was_lost_asks_again() {
        for (pressed, ended) in [(false, false), (true, false), (true, true)] {
            let (mut app, requests, replies) = waiting_app();
            if pressed {
                toggle(&mut app);
                app.update();
            }
            let lost = Reply::WatchFailed {
                watch: 3,
                problem: down(),
            };
            say(&mut app, &replies, lost);
            if ended {
                toggle(&mut app);
                app.update();
            }
            // As `rewatch_later` does, and the game opens before the next frame.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.id = 4;
            let mut again = opened();
            again.state = watch.table.as_ref().unwrap().live().clone();
            again.info = watch.table.as_ref().unwrap().info.clone();
            again.game = watch.table.as_ref().unwrap().game.clone();
            asked(&requests);
            let late = may_select(3, Ok(selections(&[], vec![place("a1")])));
            let reopened = Reply::Opened {
                watch: 4,
                opened: Box::new(again),
                laid: None,
            };
            say(&mut app, &replies, late);
            say(&mut app, &replies, reopened);
            assert!(!is_on(&app));
            assert_eq!(stage(&app), Some(Stage::Asking));
            assert_eq!(questions(&requests), 1, "{pressed} {ended}");
            let answer = may_select(4, Ok(selections(&[], vec![place("a1")])));
            say(&mut app, &replies, answer);
            assert_eq!(stage(&app), Some(Stage::Choosing));
        }
    }

    /// An event that ends the run and leaves the game where it is gives the turn back as it was:
    /// its answer in the same frame reaches it, and no second turn begins.
    #[test]
    fn a_seat_changed_during_show_again_leaves_the_turn_as_it_was() {
        let (mut app, requests, replies) = waiting_app();
        toggle(&mut app);
        app.update();
        let state = table_of(&app).live().clone();
        let event = Event::State {
            reason: "seats".into(),
            state,
            seats: vec![],
            lobby: false,
            host_seat: None,
        };
        replies
            .send(Reply::Event {
                watch: 3,
                event: Box::new(event),
            })
            .unwrap();
        let answer = may_select(3, Ok(selections(&[], vec![place("a1")])));
        say(&mut app, &replies, answer);
        assert!(!is_on(&app));
        assert_eq!(stage(&app), Some(Stage::Choosing));
        assert_eq!(questions(&requests), 0);
    }

    /// The game moved on during it: the turn set aside is gone, its answer is for nothing, and
    /// the game asks for its own.
    #[test]
    fn a_turn_the_game_left_behind_during_show_again_does_not_come_back() {
        let (mut app, requests, replies) = waiting_app();
        toggle(&mut app);
        app.update();
        asked(&requests);
        let event = played(7, 3, false);
        replies.send(Reply::Event { watch: 3, event }).unwrap();
        let answer = may_select(3, Ok(selections(&[], vec![place("a1")])));
        say(&mut app, &replies, answer);
        app.update();
        assert!(!is_on(&app));
        assert_ne!(stage(&app), Some(Stage::Choosing));
        assert_eq!(questions(&requests), 0);
    }

    /// The history does not begin while a move is being sent, *Show again* or not.
    #[test]
    fn a_move_being_sent_under_show_again_keeps_the_history_shut() {
        let (mut app, _requests, _replies) = waiting_app();
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .turn
            .as_mut()
            .unwrap()
            .stage = Stage::Sending;
        toggle(&mut app);
        app.world_mut()
            .run_system_once(
                |net: Res<Net>,
                 mut watch: ResMut<WatchStatus>,
                 mut run: ResMut<again::AgainRun>,
                 mut back: ResMut<LookBack>| {
                    back.go(2, &net, &mut watch, (Some(&mut *run), None))
                },
            )
            .unwrap();
        assert_eq!(app.world().resource::<LookBack>().target(), None);
        assert_eq!(stage(&app), Some(Stage::Sending));
    }

    /// The moves arrive together (Ana's and the three bots' replies, as the server sends them
    /// at once): Ana's is shown at once and the others wait, with the clock already the server's
    /// latest; a click shows them all; a reload shows what waits before it; a move the server
    /// made for Ana waits like any other; and at *At once* nothing waits.
    #[test]
    fn moves_that_arrive_together_wait_and_a_click_or_a_reload_shows_them() {
        let (net, _requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .init_resource::<Paced>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(MovePace(Pace::Normal))
            .add_systems(PreUpdate, poll_network)
            .add_systems(Update, (show_the_rest, release_moves).chain());
        app.insert_resource(WatchStatus {
            id: 3,
            table: Some(four_seats()),
            ..Default::default()
        });
        app.insert_resource(net);
        let send = |event| replies.send(Reply::Event { watch: 3, event }).unwrap();
        let shown = |app: &App| {
            app.world()
                .resource::<WatchStatus>()
                .table
                .as_ref()
                .unwrap()
                .state
                .move_seq
        };
        let waiting = |app: &App| app.world().resource::<Paced>().waiting();

        for (seq, seat) in [(1, 1), (2, 2), (3, 3), (4, 4)] {
            send(played(seq, seat, false));
        }
        app.update();
        assert_eq!(shown(&app), 1, "Ana's own move at once");
        assert_eq!(waiting(&app), 3, "the bots' replies wait");
        let table = app.world().resource::<WatchStatus>().table.clone().unwrap();
        assert_eq!(table.timed_seq, 4, "the clock is the server's latest");
        assert_eq!(table.running, Some(1), "and runs for Ana, whose turn it is");

        // Turning the camera to watch them does not hurry them.
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        assert_eq!(waiting(&app), 3);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        // A click shows them all.
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(shown(&app), 4);
        assert_eq!(waiting(&app), 0);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();

        // A move made for Ana (Auto-Play) is not her own doing, and waits behind the others.
        send(played(5, 1, false));
        send(played(6, 2, false));
        send(played(7, 3, false));
        send(played(8, 4, true));
        app.update();
        assert_eq!(shown(&app), 5);
        assert_eq!(waiting(&app), 3);
        // A reload shows what waits, then where the game stands.
        let state = GameState {
            status: "active".into(),
            impulse_seat: Some(1),
            move_seq: 8,
            ply: 8,
            ..Default::default()
        };
        replies
            .send(Reply::Reloaded {
                watch: 3,
                state: Box::new(state),
            })
            .unwrap();
        app.update();
        assert_eq!(shown(&app), 8);
        assert_eq!(waiting(&app), 0);

        // At once: each as it comes.
        app.insert_resource(MovePace(Pace::Off));
        send(played(9, 1, false));
        send(played(10, 2, false));
        app.update();
        assert_eq!(shown(&app), 10);
        assert_eq!(waiting(&app), 0);
    }

    /// A bot plays the selections of a move faster than the client reads its seat's view of
    /// each: one read once a later selection is in it is not the event's.
    #[test]
    fn a_view_read_a_selection_late_is_not_the_events() {
        let at = |move_seq, seat, ply: u64| {
            let mut state = GameState {
                move_seq,
                impulse_seat: Some(seat),
                ..Default::default()
            };
            state.state.ext = serde_json::json!({"log": [{"ply": ply}]});
            state
        };
        assert!(same_moment(&at(4, 2, 9), &at(4, 2, 9)));
        assert!(!same_moment(&at(4, 2, 10), &at(4, 2, 9)), "a selection on");
        assert!(!same_moment(&at(4, 3, 9), &at(4, 2, 9)));
        assert!(!same_moment(&at(5, 2, 9), &at(4, 2, 9)), "a move on");
        let unlogged = GameState::default();
        assert!(same_moment(&unlogged, &unlogged), "a game with no log");
    }

    /// A game held while the files of its look are read goes on from the count of selections its socket
    /// gave meanwhile: of two moves, one of two selections, so the next is the fourth, and it is told.
    #[test]
    fn the_first_move_after_a_game_was_held_is_told_like_any_other() {
        use crate::appearance::{Appearance, Appearances};
        let (mut app, requests, replies) = council_app();
        let look = "games = [\"held\"]\n\n[pieces.man]\nmodel = \"models/no-such-man.glb\"\n";
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .init_asset::<bevy::gltf::Gltf>()
            .init_asset::<bevy::audio::AudioSource>()
            .init_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
            .insert_resource(Appearances(vec![Appearance::parse(look).unwrap()]))
            .add_plugins(crate::stock::StockPlugin);
        let id = {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table = None;
            watch.start_for_test()
        };
        let mut game = opened();
        game.info.id = "held".into();
        let read = game.state.clone();
        let say = |event: Event| {
            let event = Box::new(event);
            replies.send(Reply::Event { watch: id, event }).unwrap();
        };
        replies
            .send(Reply::Opened {
                watch: id,
                opened: Box::new(game),
                laid: None,
            })
            .unwrap();
        say(Event::Joined { move_seq: 3 });
        app.update();
        let laid = |app: &App| app.world().resource::<WatchStatus>().table.is_some();
        assert!(!laid(&app), "its files are still read");
        for _ in 0..500 {
            app.update();
            if laid(&app) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(table_of(&app).counted(), 3);
        // A move may have been missed between the two: it was not.
        let reloads = || {
            let asked = requests.try_iter();
            asked
                .filter(|r| matches!(r, Request::Reload { .. }))
                .count()
        };
        assert_eq!(reloads(), 1);
        let state = Box::new(read);
        replies.send(Reply::Reloaded { watch: id, state }).unwrap();
        let Event::Move {
            state,
            by,
            impulse,
            made_for,
            played,
            ..
        } = *played(3, 2, false)
        else {
            unreachable!()
        };
        say(Event::Move {
            seq: 4,
            state,
            by,
            impulse,
            made_for,
            played,
        });
        app.update();
        let table = table_of(&app);
        assert_eq!(table.state.move_seq, 3);
        assert_eq!(table.tick().map(|t| t.seq), Some(4), "told, not read");
        assert_eq!(reloads(), 0);
    }

    /// Where the player confirms each turn, moves are shown one at a time, each once the banners
    /// have looked at the last, and none past a turn that waits: not at once, by a click, nor by
    /// an event that is no move.
    #[test]
    fn nothing_is_shown_past_a_turn_to_confirm() {
        let (net, _requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .init_resource::<Paced>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(MovePace(Pace::Off))
            .insert_resource(ConfirmTurns(true))
            .add_systems(PreUpdate, poll_network)
            .add_systems(Update, (show_the_rest, release_moves).chain());
        app.insert_resource(WatchStatus {
            id: 3,
            table: Some(four_seats()),
            ..Default::default()
        });
        app.insert_resource(net);
        let send = |event| replies.send(Reply::Event { watch: 3, event }).unwrap();
        let shown = |app: &App| {
            let watch = app.world().resource::<WatchStatus>();
            watch.table.as_ref().unwrap().state.move_seq
        };
        send(played(1, 1, false));
        send(played(2, 2, false));
        send(played(3, 3, false));
        send(Box::new(Event::Other("connection".into())));
        app.update();
        app.update();
        assert_eq!(shown(&app), 2, "one, until it is looked at");
        app.world_mut().resource_mut::<Paced>().looked(true);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.update();
        assert_eq!(shown(&app), 2, "to be confirmed");
        app.world_mut().resource_mut::<Paced>().go_on(0.0);
        app.update();
        assert_eq!(shown(&app), 3);
        // Turned off, what waits goes as ever.
        app.world_mut().resource_mut::<Paced>().looked(true);
        send(played(4, 4, false));
        app.update();
        assert_eq!(shown(&app), 3);
        app.insert_resource(ConfirmTurns(false));
        app.update();
        assert_eq!(shown(&app), 4);
    }

    /// A selection shown a stage at a time keeps the next back until all of it has been, at any
    /// pace; a click shows both.
    #[test]
    fn the_next_move_waits_for_every_stage_of_the_last() {
        for click in [false, true] {
            let (net, _requests, replies) = Net::for_test_with_replies();
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(ServerStatus {
                    server: "http://127.0.0.1:8080".into(),
                    connection: Connection::Connecting,
                    notices: vec![],
                    retry_in: None,
                })
                .init_resource::<GameList>()
                .init_resource::<NewGame>()
                .init_resource::<Signing>()
                .init_resource::<DirectCalling>()
                .init_resource::<VoiceChat>()
                .init_resource::<Friends>()
                .init_resource::<Paced>()
                .init_resource::<ButtonInput<MouseButton>>()
                .insert_resource(MovePace(Pace::Off))
                .add_systems(PreUpdate, poll_network)
                .add_systems(Update, (show_the_rest, release_moves).chain())
                .insert_resource(WatchStatus {
                    id: 3,
                    table: Some(four_seats()),
                    ..Default::default()
                })
                .insert_resource(net);
            let send = |event| replies.send(Reply::Event { watch: 3, event }).unwrap();
            let shown = |app: &App| {
                let watch = app.world().resource::<WatchStatus>();
                let table = watch.table.as_ref().unwrap();
                (table.state.move_seq, table.staged().is_some())
            };
            let mut staged = played(1, 1, false);
            let Event::Move { state, .. } = &mut *staged else {
                unreachable!()
            };
            state.state.ext = serde_json::json!({"view": {"stages": [{"lines": 0}]}});
            send(staged);
            send(played(2, 2, false));
            app.update();
            app.update();
            assert_eq!(shown(&app), (1, true));
            if click {
                app.world_mut()
                    .resource_mut::<ButtonInput<MouseButton>>()
                    .press(MouseButton::Left);
            } else {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                watch.table.as_mut().unwrap().next_stage();
            }
            app.update();
            assert_eq!(shown(&app), (2, false), "a click: {click}");
        }
    }

    fn place(cell: &str) -> LegalSelection {
        LegalSelection {
            notation: cell.into(),
            action: "place".into(),
            to: Some(cell.into()),
            from: None,
            piece: Some("stone".into()),
            aim: None,
            gestures: vec![
                Gesture {
                    kind: "piece".into(),
                    value: "stone".into(),
                },
                Gesture::pos(cell),
            ],
            captures: Vec::new(),
            converts_to: Default::default(),
            puts: None,
            path: Vec::new(),
        }
    }

    fn selections(made: &[&str], options: Vec<LegalSelection>) -> Selections {
        Selections {
            seat: 1,
            ply: 2,
            made: made.iter().map(|m| m.to_string()).collect(),
            complete: options.is_empty(),
            options,
            may_end: false,
            state: None,
        }
    }

    fn stage(app: &App) -> Option<Stage> {
        app.world()
            .resource::<WatchStatus>()
            .turn
            .as_ref()
            .map(|t| t.stage)
    }

    #[test]
    fn the_list_takes_the_answer_to_the_last_question_only() {
        let (net, requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .add_systems(PreUpdate, poll_network);
        let open = |code: &str| OpenGame {
            room_code: code.into(),
            game_def_id: "hex-7".into(),
            name: "Hex (7×7)".into(),
            status: "waiting".into(),
            seats: 2,
            open_seats: 1,
            players: vec![],
            impulse_seat: None,
            lobby: false,
            reserved_for_you: false,
        };
        {
            let mut list = app.world_mut().resource_mut::<GameList>();
            let query = GameQuery {
                family: None,
                open_seats: true,
            };
            find_games(&net, &mut list, query.clone(), String::new());
            find_games(&net, &mut list, query, String::new());
        }
        assert_eq!(requests.try_iter().count(), 2);
        for (asked, code) in [(2, "NEWER1"), (1, "OLDER1")] {
            replies
                .send(Reply::Games {
                    asked,
                    result: Ok(Listed {
                        games: vec![open(code)],
                        own: vec![],
                    }),
                })
                .unwrap();
        }
        // A new connection while the list is narrowed asks for the narrow list again, rather
        // than show every game.
        replies
            .send(Reply::Connected(Snapshot {
                server: "http://127.0.0.1:8080".into(),
                version: "1".into(),
                api_version: "1.17.0".into(),
                defs: vec![],
                games: vec![open("EVERY1")],
                own: vec![],
                account: None,
                session_ended: false,
            }))
            .unwrap();
        app.insert_resource(net);
        app.update();
        let list = app.world().resource::<GameList>();
        let codes: Vec<&str> = list.games.iter().map(|g| g.room_code.as_str()).collect();
        assert_eq!(codes, ["NEWER1"]);
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::Games { asked: 3, .. })
        ));
    }

    #[test]
    fn resigning_is_sent_for_this_clients_seat_and_a_refusal_is_shown() {
        let (net, requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .add_systems(PreUpdate, poll_network);
        let mut status = WatchStatus {
            id: 3,
            table: Some(Table::new(opened())),
            ..Default::default()
        };
        resign(&net, &mut status);
        assert_eq!(status.resign, Resign::Sent);
        assert_eq!(
            requests.try_recv(),
            Ok(Request::Resign {
                watch: 3,
                player_name: "Ana".into()
            })
        );

        let refused = Problem::Refused {
            status: 409,
            message: "the game is over".into(),
        };
        replies
            .send(Reply::Resigned {
                watch: 3,
                result: Err(refused.clone()),
            })
            .unwrap();
        app.insert_resource(net).insert_resource(status);
        app.update();
        let status = app.world().resource::<WatchStatus>();
        assert_eq!(status.resign, Resign::Failed(refused));

        // A finished game cannot be given up.
        let (net, requests) = Net::for_test();
        let mut over = WatchStatus {
            table: Some(Table::new(opened())),
            ..Default::default()
        };
        over.table.as_mut().unwrap().state.status = "finished".into();
        resign(&net, &mut over);
        assert_eq!(over.resign, Resign::No);
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn the_lobby_acts_for_this_clients_seat_shows_a_refusal_and_leaving_goes_back() {
        let (net, requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .add_systems(PreUpdate, poll_network);
        let mut waiting = Table::new(opened());
        waiting.state.status = "waiting".into();
        let mut status = WatchStatus {
            id: 4,
            target: Some(Target::Room("AB12CD".into())),
            table: Some(waiting),
            ..Default::default()
        };
        lobby(&net, &mut status, LobbyCall::Remove(2));
        assert_eq!(
            requests.try_recv(),
            Ok(Request::Lobby {
                watch: 4,
                player_name: "Ana".into(),
                call: LobbyCall::Remove(2),
            })
        );
        let refused = Problem::Refused {
            status: 403,
            message: "only the host".into(),
        };
        replies
            .send(Reply::Lobby {
                watch: 4,
                call: LobbyCall::Remove(2),
                result: Err(refused.clone()),
            })
            .unwrap();
        app.insert_resource(net).insert_resource(status);
        app.update();
        let status = app.world().resource::<WatchStatus>();
        assert_eq!(status.lobby_problem, Some(refused));
        assert!(status.is_watching());

        replies
            .send(Reply::Lobby {
                watch: 4,
                call: LobbyCall::Leave,
                result: Ok(()),
            })
            .unwrap();
        app.update();
        let status = app.world().resource::<WatchStatus>();
        assert!(!status.is_watching(), "having left, back to the list");
        assert_eq!(status.lobby_problem, None);
        let sent: Vec<Request> = requests.try_iter().collect();
        assert_eq!(sent, [Request::StopWatching, Request::Connect]);

        // Once the game has started there is no lobby to act on.
        let (net, requests) = Net::for_test();
        let mut playing = WatchStatus {
            table: Some(Table::new(opened())),
            ..Default::default()
        };
        lobby(&net, &mut playing, LobbyCall::Leave);
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn a_turn_asks_the_server_enters_a_move_and_sends_it_once_confirmed() {
        let (net, requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .add_systems(PreUpdate, poll_network)
            .add_systems(Update, play::start_turn);
        let id = {
            let mut w = app.world_mut().resource_mut::<WatchStatus>();
            w.id = 7;
            w.table = Some(Table::new(opened()));
            w.id
        };
        app.update();
        assert_eq!(stage(&app), Some(Stage::Asking), "our seat is on impulse");
        assert_eq!(
            requests.try_recv(),
            Ok(Request::Selections {
                watch: id,
                asked_at: 2,
                made: vec![],
                ply: None,
            })
        );

        // An answer for an earlier turn is dropped.
        let answer = |asked_at, made: &[&str], options| Reply::Selections {
            watch: id,
            asked_at,
            made: made.iter().map(|m| m.to_string()).collect(),
            result: Ok(Box::new(selections(made, options))),
        };
        replies.send(answer(1, &[], vec![place("a1")])).unwrap();
        app.update();
        assert_eq!(stage(&app), Some(Stage::Asking));

        replies
            .send(answer(2, &[], vec![place("a1"), place("b1")]))
            .unwrap();
        app.update();
        assert_eq!(stage(&app), Some(Stage::Choosing));

        // A click on a cell, as the board's observer makes it.
        app.world_mut()
            .run_system_once(|net: Res<Net>, mut watch: ResMut<WatchStatus>| {
                play::gesture(&net, &mut watch, &Gesture::pos("b1"));
            })
            .unwrap();
        assert_eq!(
            requests.try_recv(),
            Ok(Request::Selections {
                watch: id,
                asked_at: 2,
                made: vec!["b1".into()],
                ply: Some(2),
            })
        );
        replies.send(answer(2, &["b1"], vec![])).unwrap();
        app.update();
        assert_eq!(stage(&app), Some(Stage::Ready), "shown, not yet sent");
        assert!(requests.try_recv().is_err());

        app.world_mut()
            .run_system_once(|net: Res<Net>, mut watch: ResMut<WatchStatus>| {
                play::submit(&net, &mut watch);
            })
            .unwrap();
        assert_eq!(
            requests.try_recv(),
            Ok(Request::Play {
                watch: id,
                asked_at: 2,
                player_name: "Ana".into(),
                notation: "b1".into(),
                ply: 2,
            })
        );
        assert_eq!(stage(&app), Some(Stage::Sending));

        // Refused because the game moved on: the turn starts again, and the state is read.
        replies
            .send(Reply::Played {
                watch: id,
                asked_at: 2,
                result: Err(Problem::Refused {
                    status: 409,
                    message: "the game has moved on".into(),
                }),
            })
            .unwrap();
        app.update();
        assert_eq!(stage(&app), Some(Stage::Asking));
        let sent: Vec<Request> = requests.try_iter().collect();
        assert_eq!(
            sent,
            [
                Request::Selections {
                    watch: id,
                    asked_at: 2,
                    made: vec![],
                    ply: None,
                },
                Request::Reload { watch: id },
            ]
        );

        // The bot's impulse: no turn.
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .state
            .impulse_seat = Some(2);
        app.update();
        assert_eq!(stage(&app), None);
    }

    /// A setup file with a sign-in code, in a directory of its own.
    fn setup_file(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bingle-3d-test-setup-code-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(crate::setup::FILE_NAME);
        std::fs::write(&file, "format = 1\n").unwrap();
        file
    }

    #[test]
    fn a_setup_files_code_is_spent_and_the_file_goes_unless_the_server_was_not_reached() {
        use session::tests::{serve, session, takes_a_code_once};
        let (addr, _seen) = serve(takes_a_code_once());
        let try_code = |s: &mut Session, code: &str, file: &std::path::Path| {
            let request = Request::SetupSignIn {
                code: code.into(),
                file: file.to_path_buf(),
            };
            match handle(s, &mut None, request) {
                Some(Reply::SetupSignIn { result, notice }) => (result, notice),
                _ => panic!("no answer about the setup file's code"),
            }
        };

        // Signed in: the file is used up.
        let file = setup_file("good");
        let (result, notice) = try_code(&mut session(&addr), "bgc_good", &file);
        assert!(matches!(result, Ok(SignIn::Done(_))), "{result:?}");
        assert_eq!(notice, None);
        assert!(!file.exists());

        // Refused (spent by now): the file is worth nothing, and goes too.
        let file = setup_file("spent");
        let (result, notice) = try_code(&mut session(&addr), "bgc_good", &file);
        assert!(matches!(result, Err(Problem::Refused { status: 401, .. })));
        assert_eq!(notice, None);
        assert!(!file.exists());

        // Nothing answered: the code may still be good, so the file stays, and the player is told.
        let file = setup_file("unreached");
        let (result, notice) = try_code(&mut session("http://127.0.0.1:1"), "bgc_good", &file);
        assert!(matches!(result, Err(Problem::Unreachable(_))), "{result:?}");
        assert!(notice.is_some_and(|n| n.contains("is kept")));
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn the_login_screen_goes_in_when_a_setup_files_code_signs_in_and_says_why_when_it_does_not() {
        let (net, requests, replies) = Net::for_test_with_replies();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(Screen::Login)
            .insert_resource(LoginScreen::new("http://127.0.0.1:8080", true))
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<Signing>()
            .init_resource::<DirectCalling>()
            .init_resource::<VoiceChat>()
            .init_resource::<Friends>()
            .add_systems(PreUpdate, poll_network)
            .insert_resource(net);
        let account = session::Account {
            handle: "ana".into(),
            display_name: "Ana".into(),
            must_change_password: false,
        };

        // Refused: the login screen stops waiting and says what the server said.
        app.world_mut().resource_mut::<LoginScreen>().entering = true;
        replies
            .send(Reply::SetupSignIn {
                result: Err(Problem::Refused {
                    status: 401,
                    message: "that sign-in code does not work".into(),
                }),
                notice: Some("the file could not be deleted".into()),
            })
            .unwrap();
        app.update();
        let login = app.world().resource::<LoginScreen>();
        assert!(!login.entering);
        assert!(
            login
                .problem
                .as_ref()
                .is_some_and(|p| p.message().contains("sign-in code"))
        );
        assert_eq!(
            app.world().resource::<ServerStatus>().notices,
            ["the file could not be deleted"]
        );
        assert_eq!(requests.try_iter().count(), 0, "nothing more is asked");

        // Signed in: connect as that account, and go in once connected.
        replies
            .send(Reply::SetupSignIn {
                result: Ok(SignIn::Done(account)),
                notice: None,
            })
            .unwrap();
        app.update();
        assert!(app.world().resource::<LoginScreen>().entering);
        assert_eq!(requests.try_iter().collect::<Vec<_>>(), [Request::Connect]);
    }

    #[test]
    fn the_account_listens_before_it_says_it_is_here() {
        use session::tests::{Seen, accounts, serve, session};
        let inner = accounts(false, Arc::new(Mutex::new(false)));
        let (addr, seen) = serve(Box::new(move |req: &Seen| match req.path.as_str() {
            "/api/here" => (200, r#"{"people":[]}"#.into()),
            "/api/friends" => (
                200,
                r#"{"friends":[],"incoming":[],"outgoing":[],"invites":[]}"#.into(),
            ),
            _ => inner(req),
        }));
        let mut s = session(&addr);
        s.sign_in("ana", "pw").unwrap();
        AccountLink::default().tick(&mut s, Instant::now());
        let paths: Vec<String> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.path.clone())
            .filter(|p| p == "/ws-dm" || p == "/api/here")
            .collect();
        // A friend who sees the account here may ring it at once: the socket must be listening.
        assert_eq!(paths, ["/ws-dm", "/api/here"]);
    }

    /// A server on loopback for the global chat's link: its lines, over HTTP and (the socket)
    /// as pushed; each socket takes the messages it is given and is then closed by the server.
    fn chat_server(
        lines: &'static str,
        pushed: Vec<&'static str>,
    ) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let mut head = [0u8; 16];
                let n = stream.peek(&mut head).unwrap_or(0);
                if head[..n].starts_with(b"GET /ws-chat") {
                    log.lock().unwrap().push("socket".into());
                    let pushed = pushed.clone();
                    std::thread::spawn(move || {
                        let mut ws = tungstenite::accept(stream).unwrap();
                        for text in &pushed {
                            ws.send(tungstenite::Message::text(*text)).unwrap();
                        }
                        let _ = ws.close(None);
                        while ws.read().is_ok() {}
                    });
                    continue;
                }
                let mut stream = stream;
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let path = first
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_string();
                log.lock().unwrap().push(path.clone());
                let body = if path.starts_with("/api/chat") {
                    lines.to_string()
                } else {
                    r#"{"key":"bgg_new","link":""}"#.to_string()
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (addr, seen)
    }

    /// The network thread itself, not only the link: with nothing else to do it still looks after
    /// the chat's socket once asked for it (it once waited for the next request, for ever).
    #[test]
    fn the_network_thread_opens_the_global_chat_when_asked_with_nothing_else_going_on() {
        let (addr, _seen) = chat_server(
            r#"[{"id":1,"name":"bo","text":"before","at":""}]"#,
            vec![r#"{"type":"chat","data":{"id":2,"name":"bo","text":"now","at":""}}"#],
        );
        let (requests, inbox) = mpsc::channel();
        let (outbox, replies) = mpsc::channel();
        let session = session::tests::session(&addr);
        let thread = std::thread::spawn(move || run(session, inbox, outbox));
        requests.send(Request::GlobalChatSocket(true)).unwrap();
        let mut got = (false, false);
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until && got != (true, true) {
            match replies.recv_timeout(Duration::from_millis(200)) {
                Ok(Reply::GlobalChat { result: Ok(l), .. }) if l.len() == 1 => got.0 = true,
                Ok(Reply::GlobalLine(l)) if l.id == 2 => got.1 = true,
                _ => {}
            }
        }
        drop(requests);
        thread.join().unwrap();
        assert_eq!(got, (true, true), "read, then the pushed line");
    }

    #[test]
    fn the_global_chats_link_reads_then_listens_and_opens_again_after_a_loss() {
        let (addr, seen) = chat_server(
            r#"[{"id":1,"name":"bo","text":"before","at":""}]"#,
            vec![
                r#"{"type":"chat","data":{"id":2,"name":"@ana","text":"now","at":""}}"#,
                r#"{"type":"chat_translation","data":{"id":2,"lang":"fr","from":"en","text":"x"}}"#,
            ],
        );
        let mut session = session::tests::session(&addr);
        let mut link = GlobalLink::default();
        let t0 = Instant::now();
        // Not wanted: nothing opens.
        assert!(link.tick(&mut session, t0).is_empty());
        assert!(seen.lock().unwrap().is_empty());

        link.wanted = true;
        let mut replies = link.tick(&mut session, t0);
        assert!(
            matches!(&replies[0], Reply::GlobalChat { result: Ok(l), seen: None } if l[0].id == 1),
            "read as it opens: {:?}",
            match &replies[0] {
                Reply::GlobalChat { result: Err(p), .. } => p.message(),
                _ => "?".into(),
            }
        );
        let mut now = t0;
        // The pushed line comes, the translation is skipped, then the server closes it.
        for _ in 0..100 {
            now += Duration::from_millis(30);
            replies.extend(link.tick(&mut session, now));
            if link.socket.is_none() {
                break;
            }
        }
        let lines: Vec<u64> = replies
            .iter()
            .filter_map(|r| match r {
                Reply::GlobalLine(l) => Some(l.id),
                _ => None,
            })
            .collect();
        assert_eq!(lines, [2]);
        assert!(link.socket.is_none(), "closed by the server");
        // It waits before trying again, and then reads again: what was missed is there.
        assert!(
            link.tick(&mut session, now + Duration::from_secs(1))
                .is_empty()
        );
        let again = link.tick(&mut session, now + RETRY_AFTER + Duration::from_secs(1));
        assert!(matches!(&again[0], Reply::GlobalChat { result: Ok(_), .. }));
        let log = seen.lock().unwrap().clone();
        assert_eq!(log.iter().filter(|p| *p == "socket").count(), 2);
        assert_eq!(
            log.iter().filter(|p| p.starts_with("/api/chat")).count(),
            2,
            "one reading per opening"
        );

        // Not wanted any more (a game opens): it is closed.
        link.wanted = false;
        assert!(link.tick(&mut session, now).is_empty());
        assert!(link.socket.is_none());
    }
}
