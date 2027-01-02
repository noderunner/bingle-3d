//! Command-line options.

use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: bingle-3d [options]

Options:
  --server URL       the Bingle server for this run, in place of the configured one
                     (localhost:8080, https://games.example.com)
  --watch ROOM       watch the game in this room, once connected
  --watch-bots GAME  start a game with one of the server's bots in every seat and watch it
                     (GAME is a game definition's id, such as one the panel lists)
  --play-bot GAME    start a game against the server's bots and play the first seat
  --host GAME        start a game, play the first seat and wait for people to join it
  --join ROOM        take an open seat in the game in this room (or watch it, if it
                     has none)
  --test-room GAME   open the test room of GAME, or (a file) of a position saved from one:
                     put pieces anywhere, fight battles, play animations; needs a
                     server that lays positions (API 1.52)
  --new-game GAME    open the form that sets up a new game of GAME
  --sign-in          start on the login screen, even with auto-login on
  --menu PAGE        open the escape menu at PAGE once connected: menu, settings,
                     graphics, keys, controller, options, profile or friends
  --friends          open the menu at Profile, Friends (signed in)
  --talk HANDLE      open the conversation with this friend there (signed in)
  --chat             open the chat of the game watched or played
  --at-ply N         open the moves of the game watched or played, at the position after N of them
  --card SEAT[,PAGE] open this seat's card beside the status board of the game watched
                     or played, at PAGE: an entry of the game's book of reference, by
                     its id, or rulings
  --global-chat      open the main screen's Global Chat tab
  --call HANDLE      ring this friend once they can be rung, or answer them if they
                     are ringing (signed in)
  --voice            join the voice chat of the game you play, once seated
  --loading-screen   keep the loading screen over the game opened, for a picture of it
  --no-audio-devices open no microphone and no speaker in a call (for tests)
  --relay-only       connect calls only through the server's relay (TURN), as a
                     browser's iceTransportPolicy \"relay\": to try the relay, or to
                     keep your address from the others
  --voice-check      hear your microphone back through your speaker, over a voice
                     connection on this machine, for ten seconds (no window)
  --link URL         open the game a bingle-3d:// link names (a server's Join with
                     Bingle3D): the last option, the link the last argument. The
                     link is checked, and the server asked about before it is used;
                     a copy already running takes it, and this one quits
  --register-link    open bingle-3d:// links with this program, for this user only,
                     then quit (Settings' Open game links does the same)
  --unregister-link  open them with nothing, then quit
  --setup FILE       a server's setup file (its address, and who you are there):
                     taken in once and deleted; one named bingle-3d-setup.toml
                     beside the program is taken without being asked for
  --private-dir DIR  the private folder of games' looks this client may not ship
                     ($BINGLE3D_PRIVATE_DIR, config.toml's private_dir, or a
                     folder named private beside the program): a game the
                     server marks private is shown only when it has its look
  --environment NAME where the table stands, for this run: room (a plain table),
                     garden or sanctum, whatever a game's look suggests
  --view Y,P,R[,X,Z[,H]]
                     where the camera starts: degrees round the table (0 is your
                     side), degrees above it, metres from what it looks at; that is
                     the table's middle, or the place X metres to its right and Z
                     towards you, H over the table (for pictures)
  --center-on POSITION[,POSITION...]
                     on each board, look at these positions (e4, east-africa) or at
                     a piece standing at one (PIECE@POSITION: the first of that kind
                     there), from as far as frames them all; with --view, from its
                     angles, and its distance unless that is 0 (for pictures). F
                     centres on the position under the pointer at any time
  --no-panels        hide every panel, for a picture of the table alone
  --showcase         lay every piece's model, some cards and the dice on the table,
                     with nothing else: to look at an asset (with --view, --frames,
                     --screenshot); in front, a piece passes between two portals
                     (with --frames, from frame 60, the same frame on any machine)
  --models NAME[,NAME...]
                     show these models and nothing else, side by side, on black in
                     the plain table's light (or --environment's): to look at one
                     closely (with --frames, --screenshot, --no-dof). A NAME is a
                     piece's name in a look or a model's file (knight,
                     models/chess/knight.glb), NAME@SEAT that piece as a seat of
                     its look has it (knight@black). The camera frames them from
                     in front; --view turns it, R 0 for the distance that frames
                     them, X,Z,H measured from their middle
  --card-face FILE   in the showcase, a picture (JPEG or PNG, 5 to 7) for the cards'
                     faces
  --card-back FILE   and one for their backs, in place of the client's own
  --test-hand N      a made-up card game of three seats in place of a server's, you
                     holding N cards (for pictures of the hand; give it a --server
                     nobody listens on)
  --test-deal        with --test-hand, the game at its start instead: from frame 60,
                     the deck shuffled and N cards dealt to each seat (N up to 17)
  --vr               draw the table in a headset too, through OpenXR (only in a build
                     with the vr feature, which does so by itself when SteamVR is
                     already running). Home sits you at the table again
  --desktop          stay in the window, even with SteamVR running
  --hud              show the headset's HUD in the window too, carried with the
                     camera, to look at it (its grips are the headset's)
  --vr-ui            put what a headset has of the interface on the table in the window
                     too: the action buttons on the board's margin, for the mouse, to
                     look at them
  --table-size TIMES how large the table is in a headset, for this
                     run, against its own size (1 to 2.5; its corners there do the same);
                     in the window, with --vr-ui, to look at it
  --vr-slate         hold the slate a headset's left hand has, with the game's menu on
                     it, before the window's camera, for the mouse, to look at it
  --vr-hand          move figures with the hand a headset's controllers are then, in the
                     window: it is where the mouse points, and the left button is its grip
  --vr-pull          the same hand held before the window's camera, to have figures from
                     afar with: it points where the mouse does, the left button is its
                     grip, and the mouse drawn down fast yanks
  --fullscreen       cover the screen, for this run (the default, unless
                     config.toml's fullscreen says; a run limited by --frames or
                     --screenshot is in a window unless this says)
  --windowed         draw in a window, for this run
  --legal-moves      start with every position a click would be taken on lit (L)
  --no-bloom         draw without the camera's bloom, as a headset sees the table
  --no-dof           draw without depth of field, sharp at every distance, for this
                     run (for pictures taken close)
  --max-fps N        draw at most N frames a second, for this run (60 unless
                     config.toml's max_fps says; 0 is the monitor's pace)
  --vr-refresh HZ    in a headset, ask for this display rate (72, 90, 120...), where
                     its runtime lets an application choose (config.toml's
                     vr_refresh_rate keeps it)
  --vr-mirror        show in the window what the player in a headset sees, for others
                     to watch or to record: it does so anyway, unless config.toml's
                     vr_mirror = false or vr_window = true says otherwise
  --vr-window        draw the table in the window from the window's own camera instead
                     while it is in a headset: it takes from the headset's frames
                     (config.toml's vr_window keeps it)
  --vr-trade LIST    what the headset's picture gives up for speed, such as
                     figures=8000,cascades=2,lamps=4,shadowedge=hard,msaa=2,
                     lampshadows=off,shadows=1024,pipelined=on
                     (config.toml's vr_trade keeps it)
  --frame-times      log how long a frame takes, and each pass of its drawing on the
                     processor and on the graphics card, every second
  --telemetry FILE   write what every frame took, and each pass of its drawing, to this
                     file (JSON, an object a line), with a summary at its end: to
                     find which frames are slow and why. Nothing is sent anywhere, and
                     the file names no player, server or game
  --card-pictures DIR
                     draw the picture on the card of each game of the server's that has a
                     look into this folder, with a record of what each was drawn from, and
                     quit; a game the record there is right for is left out (for
                     assets-src/card_pictures.py, which makes the files the main screen shows)
  --frames N         quit after N frames (for scripts and CI)
  --screenshot PATH  save a PNG of the window at the last frame, then quit
                     (at frame 60 unless --frames says otherwise)
  --version          print the version and quit (after reading the other options)
  -h, --help         show this help";

/// The frame a screenshot is taken at when `--frames` does not say: late enough for the
/// first shadows and the window's first resize to have settled.
pub const DEFAULT_SCREENSHOT_FRAME: u32 = 60;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Options {
    /// Quit after this many frames.
    pub frames: Option<u32>,
    /// Save a screenshot here at the last frame, then quit.
    pub screenshot: Option<PathBuf>,
    /// A server for this run, in place of the configured one.
    pub server: Option<String>,
    /// What to watch once connected.
    pub watch: Option<Watch>,
    /// The game to set up a new game of, once connected.
    pub new_game: Option<String>,
    /// Start on the login screen, whatever the config says.
    pub sign_in: bool,
    /// Open the game's moves, and the position after this many, as the game opens.
    pub at_ply: Option<u64>,
    /// Open the game's chat as the game opens.
    pub chat: bool,
    /// Show the main screen's Global Chat tab.
    pub global_chat: bool,
    /// Open this seat's card beside the status board at start, and this page of it.
    pub card: Option<(u32, Option<String>)>,
    /// Open the escape menu at the friends' page at start.
    pub friends: bool,
    /// Open the escape menu at this page at start.
    pub menu: Option<crate::escape_menu::Page>,
    /// Open the conversation with this friend at start.
    pub talk: Option<String>,
    /// Ring this friend at start.
    pub call: Option<String>,
    /// Join the voice chat of the game played.
    pub voice: bool,
    /// Calls open no microphone and no speaker.
    pub no_audio_devices: bool,
    /// Calls connect only through the server's relay.
    pub relay_only: bool,
    /// Try the microphone and the speaker, then quit.
    pub voice_check: bool,
    /// Where the table stands, for this run: an environment's id.
    pub environment: Option<String>,
    /// A server's setup file to take in (`setup.rs`).
    pub setup: Option<PathBuf>,
    /// `--link`: the link the client was started from, read (`link.rs`), or why it was refused.
    pub link: Option<Result<crate::link::Link, crate::link::LinkError>>,
    /// The link's text, as it came, to hand to a copy already running (`link_channel.rs`).
    pub link_text: Option<crate::link_channel::Handed>,
    /// `--register-link` (true) or `--unregister-link` (false), then quit.
    pub register_link: Option<bool>,
    /// The private folder of games' looks, for this run (`assets::read_private`).
    pub private_dir: Option<PathBuf>,
    /// Where the camera starts, as `YAW,PITCH,RADIUS[,X,Z[,H]]`.
    pub view: Option<String>,
    /// Lay the piece models, cards and dice out on the table, to look at.
    pub showcase: bool,
    /// `--models`: show these models and nothing else (`model_view.rs`).
    pub models: Option<Vec<String>>,
    /// `--test-hand`: a made-up card game, the player holding this many cards.
    pub test_hand: Option<usize>,
    /// `--test-deal`: that game at its start, shuffled and dealt.
    pub test_deal: bool,
    /// Pictures for the showcase's cards, from files.
    pub card_face: Option<PathBuf>,
    pub card_back: Option<PathBuf>,
    /// Draw in a headset too.
    pub vr: bool,
    /// Stay in the window, even with a headset waiting.
    pub desktop: bool,
    /// `--hud`: the headset's HUD shown in the window too.
    pub hud: bool,
    /// Put what a headset has of the interface on the table in the window too, to look at it.
    pub vr_ui: bool,
    /// `--table-size`: how large the table is made in a headset.
    pub table_size: Option<f32>,
    pub vr_slate: bool,
    /// `--vr-window`: the window draws the table too while it is in a headset.
    pub vr_window: bool,
    /// `--vr-mirror`: the window shows what the player in a headset sees, whatever is kept.
    pub vr_mirror: bool,
    /// What the headset's picture gives up for speed (`vr_trades.rs`).
    pub vr_trade: Option<crate::vr_trades::Trades>,
    /// `--vr-hand`, `--vr-pull`: a headset's hand in the window (`grasp.rs`).
    pub vr_hand: bool,
    pub vr_pull: bool,
    /// `--fullscreen` (true) or `--windowed` (false), in place of the config's.
    pub fullscreen: Option<bool>,
    /// `--legal-moves`: the positions a click would be taken on start lit.
    pub legal_moves: bool,
    /// `--no-bloom`: the camera starts without bloom.
    pub no_bloom: bool,
    /// `--no-dof`: the camera starts without depth of field.
    pub no_dof: bool,
    /// `--center-on`: what the camera looks at on each new board (`aim.rs`).
    pub center_on: Option<Vec<crate::aim::Target>>,
    /// `--no-panels`: every panel hidden.
    pub no_panels: bool,
    /// Keep the loading screen up (`loading.rs`).
    pub loading_screen: bool,
    /// `--max-fps`: the most frames a second, in place of the config's.
    pub max_fps: Option<u32>,
    /// `--vr-refresh`: the headset's display rate to ask for, in place of the config's.
    pub vr_refresh_rate: Option<u32>,
    /// `--frame-times`: log the frame's time and each drawing pass's.
    pub frame_times: bool,
    /// `--telemetry`: the file every frame is written down in (`telemetry.rs`).
    pub telemetry: Option<PathBuf>,
    /// `--card-pictures`: the folder every game's picture is drawn into (`card_pictures.rs`).
    pub card_pictures: Option<PathBuf>,
    pub help: bool,
    /// `--version`: print `bingle-3d <version>` and quit.
    pub version: bool,
    /// `--updated-from VERSION`: started by the version named, which has just put this one in
    /// its place (`update::install::restart`). Not in the usage: only the update gives it, and
    /// every later version must go on reading it.
    pub updated_from: Option<String>,
}

impl Options {
    /// Where the run starts: an option that does something on the server goes straight in,
    /// with what is kept; `--sign-in` shows the login screen, and `--models` stays on it
    /// (hidden: it needs no server); else as the config says.
    pub fn start(&self) -> crate::net::Start {
        if self.sign_in || self.link.is_some() || self.models.is_some() {
            crate::net::Start::Login
        } else if self.watch.is_some()
            || self.updated_from.is_some()
            || self.new_game.is_some()
            || self.friends
            || self.talk.is_some()
            || self.call.is_some()
        {
            crate::net::Start::StraightIn
        } else {
            crate::net::Start::AsConfigured
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watch {
    Room(String),
    Bots(String),
    /// Play against the server's bots.
    PlayBots(String),
    /// Start a game for people to join.
    Host(String),
    /// Take a seat in a game, or watch it.
    Join(String),
    /// The test room of a game, or of a position kept in a file (`test_room.rs`).
    TestRoom(String),
}

impl Options {
    /// Parses the arguments after the program name. Both `--frames 10` and `--frames=10` work.
    pub fn parse<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut opts = Options::default();
        let mut args = args.into_iter().map(Into::into);
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
                _ => (arg.clone(), None),
            };
            let mut value = |what: &str| {
                inline
                    .clone()
                    .or_else(|| args.next())
                    .ok_or_else(|| format!("{name} needs {what}"))
            };
            match name.as_str() {
                "-h" | "--help" => opts.help = true,
                "--version" => opts.version = true,
                "--updated-from" => opts.updated_from = Some(value("a version")?),
                "--sign-in" => opts.sign_in = true,
                "--friends" => opts.friends = true,
                "--menu" => {
                    let name = value("a page of the menu")?;
                    opts.menu = Some(crate::escape_menu::Page::named(&name).ok_or_else(|| {
                        let names: Vec<&str> = crate::escape_menu::Page::NAMED
                            .iter()
                            .map(|(n, _)| *n)
                            .collect();
                        format!(
                            "--menu: no page {name:?}; the pages are {}",
                            names.join(", ")
                        )
                    })?);
                }
                "--card" => {
                    let v = value("a seat")?;
                    let (seat, page) = match v.split_once(',') {
                        Some((seat, page)) => (seat, Some(page.trim().to_string())),
                        None => (v.as_str(), None),
                    };
                    let seat = seat
                        .trim()
                        .parse()
                        .map_err(|_| format!("--card: {seat:?} is no seat (SEAT or SEAT,PAGE)"))?;
                    opts.card = Some((seat, page.filter(|p| !p.is_empty())));
                }
                "--chat" => opts.chat = true,
                "--at-ply" => {
                    let v = value("a number of moves")?;
                    opts.at_ply = Some(
                        v.parse()
                            .map_err(|_| format!("--at-ply: {v:?} is not a number of moves"))?,
                    );
                }
                "--global-chat" => opts.global_chat = true,
                "--voice-check" => opts.voice_check = true,
                "--call" => opts.call = Some(value("a friend's handle")?),
                "--no-audio-devices" => opts.no_audio_devices = true,
                "--relay-only" => opts.relay_only = true,
                "--voice" => opts.voice = true,
                "--vr" => opts.vr = true,
                "--desktop" => opts.desktop = true,
                "--hud" => opts.hud = true,
                "--vr-ui" => opts.vr_ui = true,
                "--table-size" => {
                    let v = value("how many times its own size")?;
                    let size = v.parse().ok();
                    let most = crate::environment::MOST_SIZE;
                    let size = size.filter(|size: &f32| (1.0..=most).contains(size));
                    opts.table_size = Some(
                        size.ok_or_else(|| format!("--table-size: {v:?} is not 1 to {most}"))?,
                    );
                }
                "--vr-slate" => opts.vr_slate = true,
                "--vr-window" => opts.vr_window = true,
                "--vr-mirror" => opts.vr_mirror = true,
                "--vr-trade" => {
                    let list = value("a list")?;
                    opts.vr_trade = Some(crate::vr_trades::parse(&list)?);
                }
                "--vr-hand" => opts.vr_hand = true,
                "--vr-pull" => opts.vr_pull = true,
                "--fullscreen" | "--windowed" if opts.fullscreen.is_some() => {
                    return Err("only one of --fullscreen and --windowed, once".into());
                }
                "--fullscreen" => opts.fullscreen = Some(true),
                "--windowed" => opts.fullscreen = Some(false),
                "--no-bloom" => opts.no_bloom = true,
                "--no-dof" => opts.no_dof = true,
                "--no-panels" => opts.no_panels = true,
                "--loading-screen" => opts.loading_screen = true,
                "--center-on" => {
                    let v = value("POSITION[,POSITION...]")?;
                    let targets = crate::aim::StartAim::targets(&v)
                        .map_err(|e| format!("--center-on: {e}"))?;
                    opts.center_on = Some(targets);
                }
                "--legal-moves" => opts.legal_moves = true,
                "--frame-times" => opts.frame_times = true,
                "--telemetry" => opts.telemetry = Some(PathBuf::from(value("a file path")?)),
                "--card-pictures" => {
                    opts.card_pictures = Some(PathBuf::from(value("a folder")?));
                }
                "--showcase" => opts.showcase = true,
                "--models" => {
                    let v = value("the models to show")?;
                    let names: Vec<String> = v.split(',').map(|n| n.trim().to_string()).collect();
                    if names.iter().any(|n| n.is_empty() || n.starts_with('@')) {
                        return Err(format!("--models: {v:?} is not NAME[,NAME...]"));
                    }
                    opts.models.get_or_insert_default().extend(names);
                }
                "--test-hand" => {
                    let v = value("a number of cards")?;
                    let n: usize = v
                        .parse()
                        .map_err(|_| format!("--test-hand: {v:?} is not a number of cards"))?;
                    if n == 0 || n > 26 {
                        return Err("--test-hand holds 1 to 26 cards".into());
                    }
                    opts.test_hand = Some(n);
                }
                "--test-deal" => opts.test_deal = true,
                "--card-face" => opts.card_face = Some(PathBuf::from(value("a picture's file")?)),
                "--card-back" => opts.card_back = Some(PathBuf::from(value("a picture's file")?)),
                "--talk" => opts.talk = Some(value("a friend's handle")?),
                "--environment" => opts.environment = Some(value("an environment's name")?),
                "--private-dir" => opts.private_dir = Some(PathBuf::from(value("a folder")?)),
                "--setup" => opts.setup = Some(PathBuf::from(value("a setup file")?)),
                // The link is the last argument, so a link that splits on its way here (a
                // quote in it, on Windows) cannot add an option: what follows refuses the run.
                // The link itself is never repeated in a message.
                "--link" => {
                    let link = value("a link")?;
                    if args.next().is_some() {
                        return Err(
                            "--link is the last option, and its link the last argument".into()
                        );
                    }
                    opts.link = Some(crate::link::Link::parse(&link));
                    opts.link_text = Some(crate::link_channel::Handed(link));
                }
                "--register-link" | "--unregister-link" if opts.register_link.is_some() => {
                    return Err("only one of --register-link and --unregister-link".into());
                }
                "--register-link" => opts.register_link = Some(true),
                "--unregister-link" => opts.register_link = Some(false),
                "--view" => {
                    let v = value("YAW,PITCH,RADIUS[,X,Z[,H]]")?;
                    crate::camera::StartView::parse(&v).map_err(|e| format!("--view: {e}"))?;
                    opts.view = Some(v);
                }
                "--frames" => {
                    let v = value("a number of frames")?;
                    let n: u32 = v
                        .parse()
                        .map_err(|_| format!("--frames: {v:?} is not a number of frames"))?;
                    if n == 0 {
                        return Err("--frames must be at least 1".into());
                    }
                    opts.frames = Some(n);
                }
                "--max-fps" => {
                    let v = value("a number of frames a second")?;
                    opts.max_fps = Some(v.parse().map_err(|_| {
                        format!("--max-fps: {v:?} is not a number of frames a second")
                    })?);
                }
                "--vr-refresh" => {
                    let v = value("a rate in Hz")?;
                    opts.vr_refresh_rate = Some(
                        v.parse()
                            .map_err(|_| format!("--vr-refresh: {v:?} is not a rate in Hz"))?,
                    );
                }
                "--screenshot" => opts.screenshot = Some(PathBuf::from(value("a file path")?)),
                "--server" => opts.server = Some(value("an address")?),
                "--watch" | "--watch-bots" | "--play-bot" | "--host" | "--join" | "--test-room"
                    if opts.watch.is_some() =>
                {
                    return Err(
                        "only one of --watch, --watch-bots, --play-bot, --host, --join and --test-room, \
                         once"
                            .into(),
                    );
                }
                "--watch" => opts.watch = Some(Watch::Room(value("a room code")?)),
                "--watch-bots" => opts.watch = Some(Watch::Bots(value("a game's id")?)),
                "--play-bot" => opts.watch = Some(Watch::PlayBots(value("a game's id")?)),
                "--host" => opts.watch = Some(Watch::Host(value("a game's id")?)),
                "--new-game" => opts.new_game = Some(value("a game's id")?),
                "--join" => opts.watch = Some(Watch::Join(value("a room code")?)),
                "--test-room" => {
                    opts.watch = Some(Watch::TestRoom(value("a game's id or a position's file")?));
                }
                _ => return Err(format!("unknown option {arg:?}")),
            }
        }
        if opts.link.is_some()
            && (opts.watch.is_some()
                || opts.server.is_some()
                || opts.setup.is_some()
                || opts.new_game.is_some()
                || opts.register_link.is_some())
        {
            return Err(
                "a link says which server and game: not with --server, --setup, --watch, \
                 --join, --new-game or --register-link"
                    .into(),
            );
        }
        if opts.vr && opts.desktop {
            return Err("only one of --vr and --desktop".into());
        }
        match (opts.test_deal, opts.test_hand) {
            (true, None) => return Err("--test-deal is for --test-hand".into()),
            (true, Some(n)) if 3 * n > 52 => {
                return Err("--test-deal deals 1 to 17 cards to each of three seats".into());
            }
            _ => {}
        }
        if (opts.card_face.is_some() || opts.card_back.is_some()) && !opts.showcase {
            return Err("--card-face and --card-back are for --showcase".into());
        }
        if opts.models.is_some() && (opts.showcase || opts.test_hand.is_some()) {
            return Err("--models shows nothing else: not with --showcase or --test-hand".into());
        }
        if opts.models.is_some() && opts.vr {
            return Err("--models is for the window: not with --vr".into());
        }
        if opts.center_on.is_some()
            && opts
                .view
                .as_deref()
                .is_some_and(|v| v.split(',').count() > 3)
        {
            return Err("--center-on says where to look: --view gives it Y,P,R only".into());
        }
        Ok(opts)
    }

    /// Whether to look for a headset waiting, and start in it if there is one: not when told
    /// where to start, nor in a run that a script limits (`--frames`, `--screenshot`), which
    /// should do the same whatever else runs on the machine, nor to look at models (`--models`).
    #[cfg_attr(not(feature = "vr"), allow(dead_code))]
    pub fn looks_for_headset(&self) -> bool {
        !self.vr && !self.desktop && self.last_frame().is_none() && self.models.is_none()
    }

    /// The frame to stop at, if the run is limited: `--frames`, or the default screenshot frame. A run that
    /// draws the cards' pictures (`--card-pictures`) is a script's too, and ends by itself once they are.
    pub fn last_frame(&self) -> Option<u32> {
        match (self.frames, &self.screenshot) {
            (Some(n), _) => Some(n),
            (None, Some(_)) => Some(DEFAULT_SCREENSHOT_FRAME),
            (None, None) if self.card_pictures.is_some() => Some(u32::MAX),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().copied())
    }

    #[test]
    fn fullscreen_or_windowed_once() {
        assert_eq!(parse(&[]).unwrap().fullscreen, None);
        assert_eq!(parse(&["--fullscreen"]).unwrap().fullscreen, Some(true));
        assert_eq!(parse(&["--windowed"]).unwrap().fullscreen, Some(false));
        assert!(parse(&["--windowed", "--fullscreen"]).is_err());
    }

    #[test]
    fn a_setup_file_is_a_path() {
        assert_eq!(parse(&[]).unwrap().setup, None);
        assert_eq!(
            parse(&["--setup", "bingle-3d-setup.toml"]).unwrap().setup,
            Some(PathBuf::from("bingle-3d-setup.toml"))
        );
        assert_eq!(
            parse(&[r"--setup=C:\Users\ana\Downloads\bingle-3d-setup.toml"])
                .unwrap()
                .setup,
            Some(PathBuf::from(
                r"C:\Users\ana\Downloads\bingle-3d-setup.toml"
            ))
        );
        assert!(parse(&["--setup"]).is_err());
    }

    #[test]
    fn a_private_folder_is_a_path() {
        assert_eq!(parse(&[]).unwrap().private_dir, None);
        assert_eq!(
            parse(&["--private-dir", "looks"]).unwrap().private_dir,
            Some(PathBuf::from("looks"))
        );
        assert!(parse(&["--private-dir"]).is_err());
    }

    #[test]
    fn frame_times_are_asked_for() {
        assert!(!parse(&[]).unwrap().frame_times);
        assert!(parse(&["--frame-times"]).unwrap().frame_times);
    }

    #[test]
    fn telemetry_names_its_file() {
        assert_eq!(parse(&[]).unwrap().telemetry, None);
        assert_eq!(
            parse(&["--telemetry", "t.jsonl"]).unwrap().telemetry,
            Some(PathBuf::from("t.jsonl"))
        );
        assert!(parse(&["--telemetry"]).is_err());
    }

    #[test]
    fn the_cards_pictures_are_a_scripts_to_draw() {
        let opts = parse(&["--card-pictures", "out"]).unwrap();
        assert_eq!(opts.card_pictures, Some(PathBuf::from("out")));
        assert!(opts.last_frame().is_some() && !opts.looks_for_headset());
        assert!(parse(&["--card-pictures"]).is_err());
    }

    #[test]
    fn max_fps_is_a_number() {
        assert_eq!(parse(&["--max-fps", "30"]).unwrap().max_fps, Some(30));
        assert_eq!(parse(&["--max-fps=0"]).unwrap().max_fps, Some(0));
        assert!(
            parse(&["--max-fps", "fast"])
                .unwrap_err()
                .contains("not a number")
        );
    }

    #[test]
    fn no_arguments_runs_until_closed() {
        let opts = parse(&[]).unwrap();
        assert_eq!(opts, Options::default());
        assert_eq!(opts.last_frame(), None);
    }

    #[test]
    fn frames_in_both_spellings() {
        assert_eq!(parse(&["--frames", "120"]).unwrap().frames, Some(120));
        assert_eq!(parse(&["--frames=7"]).unwrap().frames, Some(7));
    }

    #[test]
    fn screenshot_alone_stops_at_the_default_frame() {
        let opts = parse(&["--screenshot", "out.png"]).unwrap();
        assert_eq!(opts.screenshot, Some(PathBuf::from("out.png")));
        assert_eq!(opts.last_frame(), Some(DEFAULT_SCREENSHOT_FRAME));
    }

    #[test]
    fn frames_decide_when_the_screenshot_is_taken() {
        let opts = parse(&["--screenshot=a.png", "--frames", "5"]).unwrap();
        assert_eq!(opts.last_frame(), Some(5));
    }

    #[test]
    fn bad_input_is_an_error() {
        assert!(parse(&["--frames"]).unwrap_err().contains("needs"));
        assert!(
            parse(&["--frames", "lots"])
                .unwrap_err()
                .contains("not a number")
        );
        assert!(
            parse(&["--frames", "0"])
                .unwrap_err()
                .contains("at least 1")
        );
        assert!(parse(&["--screenshot"]).unwrap_err().contains("needs"));
        assert!(
            parse(&["--teleport"])
                .unwrap_err()
                .contains("unknown option")
        );
    }

    #[test]
    fn a_server_for_this_run() {
        assert_eq!(
            parse(&["--server", "localhost:9000"])
                .unwrap()
                .server
                .as_deref(),
            Some("localhost:9000")
        );
        assert!(parse(&["--server"]).unwrap_err().contains("needs"));
    }

    #[test]
    fn one_thing_to_watch() {
        assert_eq!(
            parse(&["--watch", "AB12CD"]).unwrap().watch,
            Some(Watch::Room("AB12CD".into()))
        );
        assert_eq!(
            parse(&["--watch-bots=hex-7"]).unwrap().watch,
            Some(Watch::Bots("hex-7".into()))
        );
        assert!(
            parse(&["--watch", "A", "--watch-bots", "b"])
                .unwrap_err()
                .contains("only one")
        );
        assert_eq!(
            parse(&["--play-bot", "hex-7"]).unwrap().watch,
            Some(Watch::PlayBots("hex-7".into()))
        );
        assert!(
            parse(&["--play-bot", "a", "--watch", "B"])
                .unwrap_err()
                .contains("only one")
        );
        assert_eq!(
            parse(&["--host", "hex-7"]).unwrap().watch,
            Some(Watch::Host("hex-7".into()))
        );
        assert_eq!(
            parse(&["--join=AB12CD"]).unwrap().watch,
            Some(Watch::Join("AB12CD".into()))
        );
        assert!(
            parse(&["--join", "AB12CD", "--host", "hex-7"])
                .unwrap_err()
                .contains("only one")
        );
        assert_eq!(
            parse(&["--test-room", "ford.json"]).unwrap().watch,
            Some(Watch::TestRoom("ford.json".into()))
        );
        assert!(parse(&["--test-room", "a", "--join", "B"]).is_err());
        assert_eq!(
            parse(&["--new-game", "hex-7"]).unwrap().new_game,
            Some("hex-7".into())
        );
        assert!(parse(&["--watch"]).unwrap_err().contains("needs"));
        assert!(parse(&["--sign-in"]).unwrap().sign_in);
        assert!(!parse(&[]).unwrap().sign_in);
        assert!(parse(&["--friends"]).unwrap().friends);
        assert_eq!(
            parse(&["--menu", "keys"]).unwrap().menu,
            Some(crate::escape_menu::Page::KeyBindings)
        );
        assert!(parse(&["--menu", "nowhere"]).is_err());
        assert!(parse(&["--chat"]).unwrap().chat);
        assert_eq!(parse(&["--card", "2"]).unwrap().card, Some((2, None)));
        assert_eq!(
            parse(&["--card", "2,knight"]).unwrap().card,
            Some((2, Some("knight".into())))
        );
        assert!(parse(&["--card", "north"]).is_err());
        assert_eq!(parse(&["--at-ply", "12"]).unwrap().at_ply, Some(12));
        assert!(parse(&["--at-ply", "x"]).is_err());
        assert!(parse(&["--global-chat"]).unwrap().global_chat);
        assert_eq!(parse(&["--talk", "bob"]).unwrap().talk, Some("bob".into()));
        assert!(parse(&["--voice-check"]).unwrap().voice_check);
        assert!(!parse(&[]).unwrap().voice_check);
        assert_eq!(parse(&["--call=bob"]).unwrap().call, Some("bob".into()));
        assert!(parse(&["--no-audio-devices"]).unwrap().no_audio_devices);
        assert!(parse(&["--relay-only"]).unwrap().relay_only);
        assert!(parse(&["--voice"]).unwrap().voice);
    }

    #[test]
    fn where_the_table_stands_and_where_the_camera_starts() {
        let opts = parse(&["--environment", "garden", "--view=30,20,1.5"]).unwrap();
        assert_eq!(opts.environment.as_deref(), Some("garden"));
        assert_eq!(opts.view.as_deref(), Some("30,20,1.5"));
        assert!(parse(&["--view", "sideways"]).is_err());
        assert!(parse(&["--environment"]).is_err());
        assert!(parse(&["--vr"]).unwrap().vr);
        assert!(!parse(&[]).unwrap().vr);
        assert!(parse(&["--desktop"]).unwrap().desktop);
        assert!(parse(&["--hud"]).unwrap().hud && !parse(&[]).unwrap().hud);
        assert!(parse(&["--vr-ui"]).unwrap().vr_ui && !parse(&[]).unwrap().vr_ui);
        assert!(parse(&["--vr-slate"]).unwrap().vr_slate && !parse(&[]).unwrap().vr_slate);
        let large = parse(&["--table-size", "1.5"]).unwrap();
        assert_eq!(large.table_size, Some(1.5));
        for no in ["0.5", "9", "NaN", "large"] {
            assert!(parse(&["--table-size", no]).is_err(), "{no}");
        }
        assert!(parse(&["--vr-window"]).unwrap().vr_window && !parse(&[]).unwrap().vr_window);
        assert!(parse(&["--vr-mirror"]).unwrap().vr_mirror && !parse(&[]).unwrap().vr_mirror);
        assert!(parse(&["--vr-hand"]).unwrap().vr_hand && !parse(&[]).unwrap().vr_hand);
        assert!(parse(&["--vr-pull"]).unwrap().vr_pull && !parse(&[]).unwrap().vr_pull);
        assert!(parse(&["--no-bloom"]).unwrap().no_bloom);
        assert!(!parse(&[]).unwrap().no_bloom);
        assert!(parse(&["--no-dof"]).unwrap().no_dof);
        assert!(!parse(&[]).unwrap().no_dof && !parse(&["--no-bloom"]).unwrap().no_dof);
        assert!(parse(&["--view", "30,20,1.5,0,0,0.1"]).is_ok());
        let aimed = parse(&[
            "--center-on",
            "e4,pawn@d5",
            "--view",
            "30,20,0",
            "--no-panels",
        ])
        .unwrap();
        assert_eq!(aimed.center_on.map(|t| t.len()), Some(2));
        assert!(aimed.no_panels && !parse(&[]).unwrap().no_panels);
        assert!(parse(&["--center-on", "pawn@"]).is_err());
        assert!(parse(&["--center-on", "e4", "--view", "30,20,0,0.1,0"]).is_err());
        assert!(parse(&["--legal-moves"]).unwrap().legal_moves);
        assert!(parse(&["--vr", "--desktop"]).is_err());
        // A headset is looked for unless told, or in a script's run.
        assert!(parse(&[]).unwrap().looks_for_headset());
        assert!(!parse(&["--vr"]).unwrap().looks_for_headset());
        assert!(!parse(&["--desktop"]).unwrap().looks_for_headset());
        assert!(!parse(&["--frames", "10"]).unwrap().looks_for_headset());
        assert!(
            !parse(&["--screenshot", "a.png"])
                .unwrap()
                .looks_for_headset()
        );
    }

    #[test]
    fn the_models_to_show_alone() {
        let models = |args: &[&str]| Options::parse(args.iter().copied()).map(|o| o.models);
        assert_eq!(models(&[]), Ok(None));
        assert_eq!(
            models(&["--models", "knight"]),
            Ok(Some(vec!["knight".into()]))
        );
        // A list, a seat's, a file; and given again, more of them.
        assert_eq!(
            models(&[
                "--models=knight@black, models/chess/pawn.glb",
                "--models",
                "king"
            ]),
            Ok(Some(vec![
                "knight@black".into(),
                "models/chess/pawn.glb".into(),
                "king".into()
            ]))
        );
        for wrong in [
            &["--models"][..],
            &["--models", ""],
            &["--models", "knight,,king"],
            &["--models", "@black"],
            &["--models", "knight", "--showcase"],
            &["--models", "knight", "--test-hand", "5"],
            &["--models", "knight", "--vr"],
        ] {
            assert!(models(wrong).is_err(), "{wrong:?}");
        }
        // It looks for no headset, and is no player's run.
        let opts = Options::parse(["--models", "knight"]).unwrap();
        assert!(!opts.looks_for_headset());
        assert_eq!(opts.start(), crate::net::Start::Login);
    }

    #[test]
    fn the_showcase_and_pictures_for_its_cards() {
        let opts = Options::parse(["--showcase", "--card-face", "seven.png"]).unwrap();
        assert!(opts.showcase);
        assert_eq!(opts.card_face, Some(PathBuf::from("seven.png")));
        assert_eq!(opts.card_back, None);
        assert!(!Options::parse(["--frames", "3"]).unwrap().showcase);
        assert_eq!(
            Options::parse(["--test-hand", "13"]).unwrap().test_hand,
            Some(13)
        );
        assert!(Options::parse(["--test-hand", "0"]).is_err());
        assert!(Options::parse(["--test-hand", "many"]).is_err());
        assert!(
            Options::parse(["--test-hand", "13", "--test-deal"])
                .unwrap()
                .test_deal
        );
        assert!(Options::parse(["--test-deal"]).is_err(), "nothing to deal");
        assert!(Options::parse(["--test-hand", "18", "--test-deal"]).is_err());
        assert!(
            Options::parse(["--card-back=b.jpg"]).is_err(),
            "a picture with nothing to put it on"
        );
        assert!(Options::parse(["--showcase", "--card-face"]).is_err());
    }

    const LINK: &str = "bingle-3d://join?server=https%3A%2F%2Fgames.example.com&room=K7MQ2X";

    #[test]
    fn a_link_is_the_last_argument_and_only_that() {
        let opts = parse(&["--frames", "5", "--link", LINK]).unwrap();
        let link = opts.link.unwrap().unwrap();
        assert_eq!(link.room, "K7MQ2X");
        assert_eq!(opts.frames, Some(5));
        assert!(
            parse(&[&format!("--link={LINK}")])
                .unwrap()
                .link
                .unwrap()
                .is_ok()
        );
        // Whatever follows it refuses the run: a link that split cannot add an option.
        for after in ["--setup", "x", "--frames", ""] {
            let err = parse(&["--link", LINK, after]).unwrap_err();
            assert!(err.contains("last argument"), "{err}");
        }
        let split = parse(&["--link", "bingle-3d://join?server=x\"", "--setup", "C:\\x"]);
        assert!(split.is_err());
        // A link that does not parse is kept as refused, to say so, and its text is not.
        let refused = parse(&["--link", "--private-dir"]).unwrap().link.unwrap();
        assert_eq!(refused, Err(crate::link::LinkError::Scheme));
        assert!(parse(&["--link"]).unwrap_err().contains("needs"));
        // It says where to go; nothing else may.
        for other in [["--server", "x"], ["--join", "ABCD"], ["--setup", "f"]] {
            assert!(parse(&[other[0], other[1], "--link", LINK]).is_err());
        }
        assert!(parse(&["--sign-in", "--link", LINK]).is_ok());
        assert_eq!(
            parse(&["--link", LINK]).unwrap().start(),
            crate::net::Start::Login,
            "through the login screen's check"
        );
    }

    #[test]
    fn a_link_error_never_repeats_the_link() {
        let code = "bgc_AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
        let err = parse(&["--link", &format!("{LINK}&code={code}"), "--x"]).unwrap_err();
        assert!(
            !err.contains(code) && !err.contains("games.example.com"),
            "{err}"
        );
    }

    #[test]
    fn registering_the_link_from_a_script() {
        assert_eq!(
            parse(&["--register-link"]).unwrap().register_link,
            Some(true)
        );
        assert_eq!(
            parse(&["--unregister-link"]).unwrap().register_link,
            Some(false)
        );
        assert!(parse(&["--register-link", "--unregister-link"]).is_err());
        assert_eq!(parse(&[]).unwrap().register_link, None);
    }

    #[test]
    fn help() {
        assert!(parse(&["-h"]).unwrap().help);
        assert!(parse(&["--help"]).unwrap().help);
        assert!(parse(&["--version"]).unwrap().version);
        assert!(
            parse(&["--version", "--server", "localhost:8080"])
                .unwrap()
                .version
        );
        assert!(parse(&["--version", "--no-such-option"]).is_err());
    }

    /// What an update starts its new program with: every later version must read it.
    #[test]
    fn updated_from() {
        let opts = parse(&["--server", "localhost:8080", "--updated-from", "0.0.19"]).unwrap();
        assert_eq!(opts.updated_from.as_deref(), Some("0.0.19"));
        assert_eq!(
            opts.start(),
            crate::net::Start::StraightIn,
            "signed in as before"
        );
        assert_eq!(
            parse(&["--updated-from=0.0.19"])
                .unwrap()
                .updated_from
                .as_deref(),
            Some("0.0.19")
        );
        assert!(parse(&["--updated-from"]).is_err());
    }
}
