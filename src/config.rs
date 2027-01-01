//! What the client remembers between runs, in the platform's config directory: `config.toml`
//! (which server, and the certificates the player has trusted), and `keys.toml` beside it (the
//! guest key each server gave this client, and the session of the account signed in there).
//! A server's setup file fills both in at start (`setup.rs`).
//!
//! The keys are kept apart so that `config.toml` can be read, edited and shared without giving a
//! guest or an account away. On Linux the keys file is readable by its owner only.
//!
//! A file that cannot be read is never overwritten: the client says so and runs on defaults, so a
//! typo in a hand-edited config does not lose it.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::graphics::{Graphics, HeldOff};

/// Where the client looks first, which is what `cargo run` on Bingle's defaults needs.
pub const DEFAULT_SERVER: &str = "http://127.0.0.1:8080";

/// The name the player is shown by at a table, unless `config.toml` gives one.
pub const DEFAULT_NAME: &str = "Player";

/// Overrides the directory, for tests and for keeping a development setup apart.
pub const DIR_VAR: &str = "BINGLE3D_CONFIG_DIR";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The server to connect to, such as `https://games.example.com` or `localhost:8080`.
    pub server: Option<String>,
    /// The name the player is shown by at a table.
    pub name: Option<String>,
    /// Skip the login screen at start: connect to `server` with the session or guest key kept
    /// in `keys.toml`. Never a password: none is kept.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_login: bool,
    /// Where the table stands: an environment's id (`assets/environments/`). The plain table
    /// when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// The most frames a second the window draws, 0 for the monitor's pace
    /// (`frame_pace::DEFAULT_MAX_FPS` when there is none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fps: Option<u32>,
    /// Whether the window covers its monitor (`display.rs`); true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
    /// The resolution, as `1920x1080`: in fullscreen the monitor's mode, in a window its size;
    /// the desktop's (in a window, the player's sizing) when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
    /// How much ambient occlusion darkens the creases: `off`, `low` or `high` (`graphics.rs`);
    /// `high` when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambient_occlusion: Option<String>,
    /// How edges are smoothed: `off`, `fxaa`, `smaa`, `taa` or `msaa`; `taa` when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anti_aliasing: Option<String>,
    /// Whether the far side of the table is softened; true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth_of_field: Option<bool>,
    /// Whether the highlights glow; true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bloom: Option<bool>,
    /// How sharp the sun's shadows are: `off`, `low`, `medium` or `high`; `medium` when there
    /// is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadows: Option<String>,
    /// Whether the shadows under a stone and in a cut line are drawn; true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_shadows: Option<bool>,
    /// Whether pieces with a skeleton hold still (`rig.rs`); false when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_pieces: Option<bool>,
    /// Whether a timed game of two seats has a chess clock beside the board (`chess_clock.rs`);
    /// true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chess_clock: Option<bool>,
    /// Whether a banner fades in over the table as the turn passes to another seat, or the
    /// round's phase changes (`banners.rs`); true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banners: Option<bool>,
    /// Whether the camera follows what the other seats play (`follow.rs`); true when there is
    /// none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera_follows: Option<bool>,
    /// Whether the column on the right is put away to the window's edge
    /// (`status_board/collapse.rs`); false when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_collapsed: Option<bool>,
    /// Whether a stage is set for a piece that awakens (`awakening.rs`): the lights, the camera and the
    /// map; true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atmospheric_awakening: Option<bool>,
    /// The other layouts of a board's areas the player has asked for, by the names their looks give
    /// them (`other_layout.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_layouts: Vec<String>,
    /// Whether each turn of another seat waits to be confirmed on its banner before the next is
    /// shown (`banners.rs`); false when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm_turns: Option<bool>,
    /// How fast moves that arrive together are shown: `off`, `fast`, `normal` or `slow`
    /// (`pace.rs`); `normal` when there is none.
    pub move_pace: Option<String>,
    /// How loud the place's ambience is: `off`, `quiet` or `on` (`ambience.rs`); `quiet` when
    /// there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambience: Option<String>,
    /// Whether the place's music is played (`music.rs`); true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music: Option<bool>,
    /// How loud the place's music is, 0 to 100 (`music.rs`); 50 when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music_volume: Option<u32>,
    /// The display rate to ask a headset for, in Hz (72, 90, 120…), where its runtime lets the
    /// client choose; the runtime's own when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_refresh_rate: Option<u32>,
    /// Whether the window goes on drawing the table while it is in a headset (`window_rests.rs`);
    /// false when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_window: Option<bool>,
    /// Whether the window shows what the player in a headset sees (`eye_mirror.rs`); true when there is
    /// none, unless `vr_window` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_mirror: Option<bool>,
    /// What the headset's picture gives up for speed (`vr_trades.rs`), as `--vr-trade` has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_trade: Option<String>,
    /// Whether a headset's HUD is shown (`vr_hud.rs`); true when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hud: Option<bool>,
    /// How far from the middle of a headset's view each of the HUD's gadgets stands, in
    /// degrees (`vr_hud.rs`, *Adjust HUD*); its defaults when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hud_reach: Option<crate::vr_hud::HudReach>,
    /// How large the slate in a headset player's left hand is, against its own size
    /// (`hand_slate/size.rs`); 1 when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_slate_size: Option<f32>,
    /// How large a headset player has made the table of a board on a pedestal, against its own size
    /// (`table_size.rs`); 1 when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_table_size: Option<f32>,
    /// Where a headset player has put a globe that hangs over the board, and how large (`globe/in_hand.rs`): from the
    /// middle of the board's top (to the right, up, towards the player's side, in metres), and against its own size;
    /// where the game's look has it when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_globe: Option<[f32; 4]>,
    /// Where a headset tells what an action button does: `near` (over the buttons), `across` (the board) or `off`
    /// (`slab_tooltip.rs`); `near` when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vr_action_tips: Option<String>,
    /// The private folder of games' looks this client may not ship (`assets::read_private`):
    /// a game the server marks private is shown only when the folder has its look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_dir: Option<PathBuf>,
    /// Whether `bingle-3d://` links open this program (`link_handler.rs`): asked once, and
    /// changed in *Settings*. While it is on, a copy started elsewhere takes the links over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_links: Option<bool>,
    /// What a controller's buttons do and how its sticks feel, where the player changed them
    /// (`gamepad.rs`, *Controller*).
    #[serde(skip_serializing_if = "crate::gamepad::Kept::is_usual")]
    pub controller: crate::gamepad::Kept,
    /// The newest line of the global chat shown, per server origin: what is newer counts as
    /// unread at the next start. Not a secret, so here and not in `keys.toml`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub chat_seen: BTreeMap<String, u64>,
    /// Certificates the player has said are their server's, by fingerprint.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trusted: Vec<TrustedCertificate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrustedCertificate {
    /// The server's origin, `https://host:port`.
    pub server: String,
    /// The certificate's SHA-256, as `AB:CD:…`.
    pub sha256: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    /// A guest key per server origin.
    pub guest: BTreeMap<String, String>,
    /// The session token (`bgs_…`) of the account signed in, per server origin.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub session: BTreeMap<String, String>,
    /// Guest keys a link's code took the place of, per server origin, the newest first: kept
    /// so a guest is never lost to a click, never sent anywhere, and taken back from the login
    /// screen (`Store::restore_guest_key`). None is ever dropped.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub set_aside: BTreeMap<String, Vec<String>>,
}

/// The two files, read at start-up and written when something worth remembering changes.
#[derive(Debug)]
pub struct Store {
    dir: Option<PathBuf>,
    pub config: Config,
    pub keys: Keys,
    /// Files that could not be read, and are therefore left alone.
    problems: Vec<String>,
    config_writable: bool,
    keys_writable: bool,
}

impl Store {
    /// The platform's directory: `$XDG_CONFIG_HOME/bingle-3d` (or `~/.config/bingle-3d`) on Linux,
    /// `%APPDATA%\bingle-3d` on Windows, or the one `BINGLE3D_CONFIG_DIR` names.
    pub fn default_dir() -> Option<PathBuf> {
        let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        if let Some(dir) = env(DIR_VAR) {
            return Some(PathBuf::from(dir));
        }
        let base = if cfg!(windows) {
            env("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            env("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
        } else {
            env("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".config")))
        };
        base.map(|b| b.join("bingle-3d"))
    }

    /// Reads what is there. A missing file is the same as an empty one.
    pub fn load(dir: Option<PathBuf>) -> Self {
        let mut store = Store {
            dir,
            config: Config::default(),
            keys: Keys::default(),
            problems: Vec::new(),
            config_writable: true,
            keys_writable: true,
        };
        let Some(dir) = store.dir.clone() else {
            store
                .problems
                .push("no config directory was found, so nothing will be remembered".into());
            store.config_writable = false;
            store.keys_writable = false;
            return store;
        };
        match read_toml(&dir.join("config.toml")) {
            Ok(c) => store.config = c.unwrap_or_default(),
            Err(e) => {
                store.problems.push(e);
                store.config_writable = false;
            }
        }
        match read_toml(&dir.join("keys.toml")) {
            Ok(k) => store.keys = k.unwrap_or_default(),
            Err(e) => {
                store.problems.push(e);
                store.keys_writable = false;
            }
        }
        store
    }

    /// Files that could not be read, in words for the player.
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    pub fn server(&self) -> &str {
        self.config.server.as_deref().unwrap_or(DEFAULT_SERVER)
    }

    /// Remembers the server to connect to, and whether to skip the login screen next time.
    /// `server` `None` leaves the one remembered.
    pub fn remember(&mut self, server: Option<&str>, auto_login: bool) -> io::Result<()> {
        let server = server
            .map(str::to_string)
            .or_else(|| self.config.server.clone());
        if self.config.server == server && self.config.auto_login == auto_login {
            return Ok(());
        }
        self.config.server = server;
        self.config.auto_login = auto_login;
        self.save_config()
    }

    /// Remembers where the table stands, or that it follows the game's look (`None`).
    pub fn remember_environment(&mut self, id: Option<&str>) -> io::Result<()> {
        if self.config.environment.as_deref() == id {
            return Ok(());
        }
        self.config.environment = id.map(str::to_string);
        self.save_config()
    }

    /// Remembers how the window stands: fullscreen or not, and at which resolution.
    pub fn remember_display(
        &mut self,
        fullscreen: bool,
        resolution: Option<String>,
    ) -> io::Result<()> {
        if self.config.fullscreen == Some(fullscreen) && self.config.resolution == resolution {
            return Ok(());
        }
        self.config.fullscreen = Some(fullscreen);
        self.config.resolution = resolution;
        self.save_config()
    }

    /// Remembers which effects are on (`graphics.rs`). What `keep` names (bloom, depth of field)
    /// is left as it was kept: a run started with `--no-bloom` or `--no-dof` has it off for the
    /// run only.
    pub fn remember_graphics(&mut self, graphics: &Graphics, keep: HeldOff) -> io::Result<()> {
        let bloom = if keep.bloom {
            self.config.bloom
        } else {
            Some(graphics.bloom)
        };
        let depth_of_field = if keep.depth_of_field {
            self.config.depth_of_field
        } else {
            Some(graphics.depth_of_field)
        };
        let [ambient_occlusion, anti_aliasing, shadows] = graphics.names().map(|n| Some(n.into()));
        let kept = (
            &ambient_occlusion,
            &anti_aliasing,
            &depth_of_field,
            &bloom,
            &shadows,
            &Some(graphics.contact_shadows),
            &Some(graphics.still_pieces),
        );
        let now = (
            &self.config.ambient_occlusion,
            &self.config.anti_aliasing,
            &self.config.depth_of_field,
            &self.config.bloom,
            &self.config.shadows,
            &self.config.contact_shadows,
            &self.config.still_pieces,
        );
        if kept == now {
            return Ok(());
        }
        self.config.ambient_occlusion = ambient_occlusion;
        self.config.anti_aliasing = anti_aliasing;
        self.config.depth_of_field = depth_of_field;
        self.config.bloom = bloom;
        self.config.shadows = shadows;
        self.config.contact_shadows = Some(graphics.contact_shadows);
        self.config.still_pieces = Some(graphics.still_pieces);
        self.save_config()
    }

    /// Remembers whether a timed game of two seats has a chess clock on the table.
    pub fn remember_chess_clock(&mut self, on: bool) -> io::Result<()> {
        if self.config.chess_clock == Some(on) {
            return Ok(());
        }
        self.config.chess_clock = Some(on);
        self.save_config()
    }

    /// Remembers whether banners fade in over the table as the turn and the phase change.
    pub fn remember_banners(&mut self, on: bool) -> io::Result<()> {
        if self.config.banners == Some(on) {
            return Ok(());
        }
        self.config.banners = Some(on);
        self.save_config()
    }

    /// Remembers whether the camera follows what the other seats play.
    pub fn remember_camera_follows(&mut self, on: bool) -> io::Result<()> {
        if self.config.camera_follows == Some(on) {
            return Ok(());
        }
        self.config.camera_follows = Some(on);
        self.save_config()
    }

    /// Remembers whether the column on the right is put away.
    pub fn remember_panel_collapsed(&mut self, on: bool) -> io::Result<()> {
        if self.config.panel_collapsed == Some(on) {
            return Ok(());
        }
        self.config.panel_collapsed = Some(on);
        self.save_config()
    }

    /// Remembers whether a stage is set for a piece that awakens.
    pub fn remember_atmospheric_awakening(&mut self, on: bool) -> io::Result<()> {
        if self.config.atmospheric_awakening == Some(on) {
            return Ok(());
        }
        self.config.atmospheric_awakening = Some(on);
        self.save_config()
    }

    /// Remembers which other layouts of a board's areas the player has asked for.
    pub fn remember_other_layouts(&mut self, on: Vec<String>) -> io::Result<()> {
        if self.config.other_layouts == on {
            return Ok(());
        }
        self.config.other_layouts = on;
        self.save_config()
    }

    /// Remembers whether each turn of another seat waits to be confirmed.
    pub fn remember_confirm_turns(&mut self, on: bool) -> io::Result<()> {
        if self.config.confirm_turns == Some(on) {
            return Ok(());
        }
        self.config.confirm_turns = Some(on);
        self.save_config()
    }

    /// Remembers whether a headset's HUD is shown, and where its gadgets stand.
    pub fn remember_hud(&mut self, shown: bool, reach: crate::vr_hud::HudReach) -> io::Result<()> {
        if self.config.hud == Some(shown) && self.config.hud_reach == Some(reach) {
            return Ok(());
        }
        self.config.hud = Some(shown);
        self.config.hud_reach = Some(reach);
        self.save_config()
    }

    /// Remembers how large the slate in a headset player's left hand is.
    pub fn remember_slate_size(&mut self, size: f32) -> io::Result<()> {
        if self.config.vr_slate_size == Some(size) {
            return Ok(());
        }
        self.config.vr_slate_size = Some(size);
        self.save_config()
    }

    /// Remembers how large a headset player has made the table.
    pub fn remember_table_size(&mut self, size: f32) -> io::Result<()> {
        if self.config.vr_table_size == Some(size) {
            return Ok(());
        }
        self.config.vr_table_size = Some(size);
        self.save_config()
    }

    /// Remembers where a headset player has put a globe over the board, and how large; none where the look has it.
    pub fn remember_globe(&mut self, place: Option<[f32; 4]>) -> io::Result<()> {
        if self.config.vr_globe == place {
            return Ok(());
        }
        self.config.vr_globe = place;
        self.save_config()
    }

    /// Remembers where a headset tells what an action button does.
    pub fn remember_action_tips(&mut self, tips: &str) -> io::Result<()> {
        if self.config.vr_action_tips.as_deref() == Some(tips) {
            return Ok(());
        }
        self.config.vr_action_tips = Some(tips.to_string());
        self.save_config()
    }

    /// Remembers how fast moves that arrive together are shown (`pace.rs`).
    pub fn remember_move_pace(&mut self, pace: &str) -> io::Result<()> {
        if self.config.move_pace.as_deref() == Some(pace) {
            return Ok(());
        }
        self.config.move_pace = Some(pace.to_string());
        self.save_config()
    }

    /// Remembers how loud the place's ambience is (`ambience.rs`).
    pub fn remember_ambience(&mut self, level: &str) -> io::Result<()> {
        if self.config.ambience.as_deref() == Some(level) {
            return Ok(());
        }
        self.config.ambience = Some(level.to_string());
        self.save_config()
    }

    /// Remembers whether the place's music is played (`music.rs`).
    pub fn remember_music(&mut self, on: bool) -> io::Result<()> {
        if self.config.music == Some(on) {
            return Ok(());
        }
        self.config.music = Some(on);
        self.save_config()
    }

    /// Remembers how loud the place's music is, 0 to 100 (`music.rs`).
    pub fn remember_music_volume(&mut self, volume: u8) -> io::Result<()> {
        let volume = Some(u32::from(volume));
        if self.config.music_volume == volume {
            return Ok(());
        }
        self.config.music_volume = volume;
        self.save_config()
    }

    /// Remembers what a controller's buttons do and how its sticks feel (`gamepad.rs`).
    pub fn remember_controller(&mut self, kept: crate::gamepad::Kept) -> io::Result<()> {
        if self.config.controller == kept {
            return Ok(());
        }
        self.config.controller = kept;
        self.save_config()
    }

    /// Remembers the most frames a second to draw, 0 for the monitor's pace.
    pub fn remember_max_fps(&mut self, fps: u32) -> io::Result<()> {
        if self.config.max_fps == Some(fps) {
            return Ok(());
        }
        self.config.max_fps = Some(fps);
        self.save_config()
    }

    /// Remembers whether links open this program.
    pub fn remember_open_links(&mut self, on: bool) -> io::Result<()> {
        if self.config.open_links == Some(on) {
            return Ok(());
        }
        self.config.open_links = Some(on);
        self.save_config()
    }

    /// Remembers the newest line of the global chat shown at `origin`.
    pub fn remember_chat_seen(&mut self, origin: &str, id: u64) -> io::Result<()> {
        if self.config.chat_seen.get(origin) == Some(&id) {
            return Ok(());
        }
        self.config.chat_seen.insert(origin.to_string(), id);
        self.save_config()
    }

    /// Whether this client has used the server at `origin` before: it keeps a guest key, a
    /// session or a trusted certificate for it, or it is the server configured. A link to any
    /// other is asked about before anything is sent there (`link.rs`).
    pub fn has_used(&self, origin: &str) -> bool {
        let configured = self
            .config
            .server
            .as_deref()
            .and_then(|s| crate::net::server_url::ServerUrl::parse(s).ok())
            .is_some_and(|url| url.origin() == origin);
        configured
            || self.guest_key(origin).is_some()
            || self.session_token(origin).is_some()
            || self.trusted(origin).next().is_some()
    }

    /// Whether what is remembered can be written down: there is a config directory, and both
    /// files in it could be read (one that could not is never overwritten). A setup file is
    /// taken only then (`setup.rs`), or it would be used up and nothing kept of it.
    pub fn can_keep(&self) -> bool {
        self.dir.is_some() && self.config_writable && self.keys_writable
    }

    /// Remembers the name to sit down under.
    pub fn set_name(&mut self, name: &str) -> io::Result<()> {
        if self.config.name.as_deref() == Some(name) {
            return Ok(());
        }
        self.config.name = Some(name.to_string());
        self.save_config()
    }

    /// The name to sit down under: the configured one, if it has anything but spaces in it.
    pub fn player_name(&self) -> &str {
        self.config
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .unwrap_or(DEFAULT_NAME)
    }

    pub fn trusted(&self, origin: &str) -> impl Iterator<Item = &str> {
        self.config
            .trusted
            .iter()
            .filter(move |t| t.server == origin)
            .map(|t| t.sha256.as_str())
    }

    pub fn trust(&mut self, origin: &str, sha256: &str) -> io::Result<()> {
        if self.trusted(origin).any(|t| t == sha256) {
            return Ok(());
        }
        self.config.trusted.push(TrustedCertificate {
            server: origin.to_string(),
            sha256: sha256.to_string(),
        });
        self.save_config()
    }

    pub fn guest_key(&self, origin: &str) -> Option<&str> {
        self.keys.guest.get(origin).map(String::as_str)
    }

    pub fn set_guest_key(&mut self, origin: &str, key: Option<String>) -> io::Result<()> {
        match key {
            Some(k) => self.keys.guest.insert(origin.to_string(), k),
            None => self.keys.guest.remove(origin),
        };
        self.save_keys()
    }

    /// Puts `key` in the guest key's place for `origin`, setting the one held aside rather than
    /// dropping it (a link's guest, `Session::trade_link_code`).
    pub fn replace_guest_key(&mut self, origin: &str, key: String) -> io::Result<()> {
        if let Some(old) = self.keys.guest.insert(origin.to_string(), key.clone())
            && old != key
        {
            let aside = self.keys.set_aside.entry(origin.to_string()).or_default();
            aside.retain(|k| *k != old);
            aside.insert(0, old);
        }
        self.save_keys()
    }

    /// The guest key set aside last for `origin`, if any.
    pub fn set_aside_guest_key(&self, origin: &str) -> Option<&str> {
        self.keys
            .set_aside
            .get(origin)
            .and_then(|a| a.first())
            .map(String::as_str)
    }

    /// Takes back the guest key set aside last for `origin`, setting the one held aside in its
    /// turn, last, so nothing is lost either way and taking back again goes on to the older
    /// ones. False when none is set aside.
    pub fn restore_guest_key(&mut self, origin: &str) -> io::Result<bool> {
        let Some(aside) = self.keys.set_aside.get_mut(origin) else {
            return Ok(false);
        };
        if aside.is_empty() {
            return Ok(false);
        }
        let back = aside.remove(0);
        if let Some(now) = self.keys.guest.insert(origin.to_string(), back.clone())
            && now != back
        {
            aside.retain(|k| *k != now);
            aside.push(now);
        }
        if aside.is_empty() {
            self.keys.set_aside.remove(origin);
        }
        self.save_keys()?;
        Ok(true)
    }

    /// The token of the account signed in to this server, if one is.
    pub fn session_token(&self, origin: &str) -> Option<&str> {
        self.keys.session.get(origin).map(String::as_str)
    }

    pub fn set_session_token(&mut self, origin: &str, token: Option<String>) -> io::Result<()> {
        match token {
            Some(t) => self.keys.session.insert(origin.to_string(), t),
            None => self.keys.session.remove(origin),
        };
        self.save_keys()
    }

    fn save_config(&self) -> io::Result<()> {
        if !self.config_writable {
            return Ok(());
        }
        let Some(dir) = &self.dir else { return Ok(()) };
        let text = toml::to_string(&self.config).map_err(io::Error::other)?;
        write_atomically(&dir.join("config.toml"), &text, false)
    }

    fn save_keys(&self) -> io::Result<()> {
        if !self.keys_writable {
            return Ok(());
        }
        let Some(dir) = &self.dir else { return Ok(()) };
        let text = format!(
            "# Guest keys and sign-ins this client was given, one per server. Keep this file to \
             yourself.\n{}",
            toml::to_string(&self.keys).map_err(io::Error::other)?
        );
        write_atomically(&dir.join("keys.toml"), &text, true)
    }
}

fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{} could not be read: {e}", path.display())),
    };
    toml::from_str(&text).map(Some).map_err(|e| {
        format!(
            "{} could not be read, and is left as it is: {}",
            path.display(),
            e.message()
        )
    })
}

/// Writes a sibling file and renames it over the old one, so a crash never leaves half a file.
fn write_atomically(path: &Path, text: &str, private: bool) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    {
        use std::io::Write;
        let mut file = options.open(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system's temporary one, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            // Only digits and dashes: Windows refuses some characters in names (`:`, `{`).
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let dir = std::env::temp_dir().join(format!(
                "bingle-3d-test-{name}-{}-{nanos}",
                std::process::id(),
            ));
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn how_far_the_global_chat_was_read_is_kept_in_the_config_and_not_in_the_keys() {
        let tmp = TempDir::new("chat-seen");
        let mut store = Store::load(Some(tmp.0.clone()));
        store.remember_chat_seen("http://a:1", 12).unwrap();
        store.remember_chat_seen("http://b:2", 5).unwrap();
        store.remember_chat_seen("http://a:1", 20).unwrap();
        let again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.config.chat_seen["http://a:1"], 20);
        assert_eq!(again.config.chat_seen["http://b:2"], 5);
        let keys = fs::read_to_string(tmp.0.join("keys.toml")).unwrap_or_default();
        assert!(!keys.contains("chat"), "{keys}");
    }

    #[test]
    fn a_guest_replaced_by_a_link_is_set_aside_and_taken_back() {
        let mut store = Store::load(None);
        let o = "http://127.0.0.1:8080";
        store.set_guest_key(o, Some("bgg_mine".into())).unwrap();
        store.replace_guest_key(o, "bgg_link".into()).unwrap();
        assert_eq!(store.guest_key(o), Some("bgg_link"));
        assert_eq!(store.set_aside_guest_key(o), Some("bgg_mine"));
        store.replace_guest_key(o, "bgg_link2".into()).unwrap();
        assert_eq!(
            store.keys.set_aside[o],
            ["bgg_link", "bgg_mine"],
            "an older one is kept too"
        );
        assert!(store.restore_guest_key(o).unwrap());
        assert_eq!(store.guest_key(o), Some("bgg_link"));
        assert_eq!(store.keys.set_aside[o], ["bgg_mine", "bgg_link2"]);
        assert!(store.restore_guest_key(o).unwrap());
        assert_eq!(store.guest_key(o), Some("bgg_mine"));
        assert_eq!(store.keys.set_aside[o], ["bgg_link2", "bgg_link"]);
        assert!(
            !store
                .restore_guest_key("https://other.example:443")
                .unwrap()
        );
    }

    #[test]
    fn the_environment_is_remembered() {
        let tmp = TempDir::new("environment");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.environment, None);
        store.remember_environment(Some("garden")).unwrap();
        let again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.config.environment.as_deref(), Some("garden"));
        // Left to the game's look again: nothing kept.
        store.remember_environment(None).unwrap();
        let again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.config.environment, None);
    }

    #[test]
    fn the_display_is_remembered() {
        let tmp = TempDir::new("display");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.fullscreen, None);
        store
            .remember_display(false, Some("1920x1080".into()))
            .unwrap();
        let mut again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.config.fullscreen, Some(false));
        assert_eq!(again.config.resolution.as_deref(), Some("1920x1080"));
        again.remember_display(true, None).unwrap();
        let again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.config.fullscreen, Some(true));
        assert_eq!(again.config.resolution, None);
    }

    #[test]
    fn the_graphics_and_the_frame_limit_are_remembered() {
        use crate::graphics::{AmbientOcclusion, AntiAliasing, Shadows};
        let tmp = TempDir::new("graphics");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.anti_aliasing, None);
        let graphics = Graphics {
            ambient_occlusion: AmbientOcclusion::Low,
            anti_aliasing: AntiAliasing::Smaa,
            depth_of_field: false,
            bloom: false,
            shadows: Shadows::High,
            contact_shadows: false,
            still_pieces: true,
        };
        store
            .remember_graphics(&graphics, HeldOff::default())
            .unwrap();
        store.remember_max_fps(0).unwrap();
        let again = Store::load(Some(tmp.0.clone()));
        let c = &again.config;
        let (read, problems) = Graphics::read(
            c.ambient_occlusion.as_deref(),
            c.anti_aliasing.as_deref(),
            c.depth_of_field,
            c.bloom,
            c.shadows.as_deref(),
            c.contact_shadows,
            c.still_pieces,
        );
        assert!(problems.is_empty());
        assert_eq!(read, graphics);
        assert_eq!(c.max_fps, Some(0));
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("anti_aliasing = \"smaa\""), "{text}");
        assert!(text.contains("bloom = false"), "{text}");
    }

    #[test]
    fn whether_the_chess_clock_stands_is_kept() {
        let tmp = TempDir::new("chess-clock");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.chess_clock, None, "on, when nothing is kept");
        store.remember_chess_clock(false).unwrap();
        let text = std::fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("chess_clock = false"), "{text}");
        assert_eq!(
            Store::load(Some(tmp.0.clone())).config.chess_clock,
            Some(false)
        );
    }

    #[test]
    fn whether_there_is_music_and_how_loud_is_kept() {
        let tmp = TempDir::new("music");
        let mut store = Store::load(Some(tmp.0.clone()));
        let c = &store.config;
        assert_eq!((c.music, c.music_volume), (None, None));
        store.remember_music(false).unwrap();
        store.remember_music_volume(35).unwrap();
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(
            text.contains("music = false") && text.contains("music_volume = 35"),
            "{text}"
        );
        let again = Store::load(Some(tmp.0.clone())).config;
        assert_eq!((again.music, again.music_volume), (Some(false), Some(35)));
    }

    #[test]
    fn whether_the_panel_is_put_away_is_kept() {
        let tmp = TempDir::new("panel-collapsed");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.panel_collapsed, None);
        store.remember_panel_collapsed(true).unwrap();
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("panel_collapsed = true"), "{text}");
        assert_eq!(
            Store::load(Some(tmp.0.clone())).config.panel_collapsed,
            Some(true)
        );
    }

    #[test]
    fn whether_the_camera_follows_is_kept() {
        let tmp = TempDir::new("camera-follows");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(
            store.config.camera_follows, None,
            "on, when nothing is kept"
        );
        store.remember_camera_follows(false).unwrap();
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("camera_follows = false"), "{text}");
        assert_eq!(
            Store::load(Some(tmp.0.clone())).config.camera_follows,
            Some(false)
        );
    }

    #[test]
    fn whether_a_stage_is_set_for_what_awakens_is_kept() {
        let tmp = TempDir::new("atmospheric-awakening");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(
            store.config.atmospheric_awakening, None,
            "on, when nothing is kept"
        );
        store.remember_atmospheric_awakening(false).unwrap();
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("atmospheric_awakening = false"), "{text}");
        assert_eq!(
            (Store::load(Some(tmp.0.clone())).config).atmospheric_awakening,
            Some(false)
        );
    }

    #[test]
    fn the_other_layouts_asked_for_are_kept_by_their_names() {
        let tmp = TempDir::new("other-layouts");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert!(store.config.other_layouts.is_empty());
        store
            .remember_other_layouts(vec!["Hook First".into()])
            .unwrap();
        let again = |tmp: &TempDir| Store::load(Some(tmp.0.clone())).config.other_layouts;
        assert_eq!(again(&tmp), ["Hook First"]);
        store.remember_other_layouts(Vec::new()).unwrap();
        assert!(again(&tmp).is_empty());
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(!text.contains("other_layouts"), "{text}");
    }

    #[test]
    fn whether_turns_are_confirmed_is_kept() {
        let tmp = TempDir::new("confirm-turns");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(
            store.config.confirm_turns, None,
            "off, when nothing is kept"
        );
        store.remember_confirm_turns(true).unwrap();
        let text = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("confirm_turns = true"), "{text}");
        assert_eq!(
            Store::load(Some(tmp.0.clone())).config.confirm_turns,
            Some(true)
        );
    }

    #[test]
    fn whether_banners_are_shown_is_kept() {
        let tmp = TempDir::new("banners");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.banners, None, "on, when nothing is kept");
        store.remember_banners(false).unwrap();
        let text = std::fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("banners = false"), "{text}");
        assert_eq!(Store::load(Some(tmp.0.clone())).config.banners, Some(false));
    }

    #[test]
    fn whether_the_hud_is_shown_and_where_its_gadgets_stand_are_kept() {
        let tmp = TempDir::new("hud");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!((store.config.hud, store.config.hud_reach), (None, None));
        let reach = crate::vr_hud::HudReach {
            top: 12.0,
            bottom: 25.5,
            left: 33.0,
            right: 28.0,
        };
        store.remember_hud(false, reach).unwrap();
        let text = std::fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("hud = false"), "{text}");
        assert!(
            text.contains("[hud_reach]") && text.contains("bottom = 25.5"),
            "{text}"
        );
        let again = Store::load(Some(tmp.0.clone())).config;
        assert_eq!((again.hud, again.hud_reach), (Some(false), Some(reach)));
        // A reach written by hand with a slot left out keeps that slot's default.
        std::fs::write(tmp.0.join("config.toml"), "[hud_reach]\ntop = 10.0\n").unwrap();
        let partial = Store::load(Some(tmp.0.clone())).config.hud_reach.unwrap();
        assert_eq!(partial.top, 10.0);
        assert_eq!(partial.left, crate::vr_hud::HudReach::default().left);
    }

    #[test]
    fn how_large_the_slate_in_the_hand_is_is_kept() {
        let tmp = TempDir::new("slate");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.vr_slate_size, None);
        store.remember_slate_size(1.25).unwrap();
        let text = std::fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("vr_slate_size = 1.25"), "{text}");
        let again = Store::load(Some(tmp.0.clone())).config;
        assert_eq!(again.vr_slate_size, Some(1.25));
    }

    #[test]
    fn how_large_the_table_is_made_is_kept() {
        let tmp = TempDir::new("table");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.vr_table_size, None);
        store.remember_table_size(1.5).unwrap();
        let text = std::fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("vr_table_size = 1.5"), "{text}");
        let again = Store::load(Some(tmp.0.clone())).config;
        assert_eq!(again.vr_table_size, Some(1.5));
    }

    #[test]
    fn where_a_globe_is_put_is_kept_until_it_is_sent_back() {
        let tmp = TempDir::new("globe");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.vr_globe, None);
        let place = [-0.25, 0.3, 0.1, 1.5];
        store.remember_globe(Some(place)).unwrap();
        let again = |tmp: &TempDir| Store::load(Some(tmp.0.clone())).config;
        assert_eq!(again(&tmp).vr_globe, Some(place));
        store.remember_globe(None).unwrap();
        assert_eq!(again(&tmp).vr_globe, None);
    }

    #[test]
    fn where_the_action_buttons_are_told_of_is_kept() {
        let tmp = TempDir::new("action-tips");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.config.vr_action_tips, None);
        store.remember_action_tips("across").unwrap();
        let text = std::fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(text.contains("vr_action_tips = \"across\""), "{text}");
        let again = Store::load(Some(tmp.0.clone())).config;
        assert_eq!(again.vr_action_tips.as_deref(), Some("across"));
    }

    #[test]
    fn a_bloom_held_back_is_left_as_it_was_kept() {
        let tmp = TempDir::new("bloom");
        let mut store = Store::load(Some(tmp.0.clone()));
        let off = Graphics {
            bloom: false,
            ..Graphics::default()
        };
        let (all, bloom) = (
            HeldOff::default(),
            HeldOff {
                bloom: true,
                ..HeldOff::default()
            },
        );
        // Nothing kept: another row's change leaves bloom unwritten.
        store.remember_graphics(&off, bloom).unwrap();
        assert_eq!(Store::load(Some(tmp.0.clone())).config.bloom, None);
        assert_eq!(
            Store::load(Some(tmp.0.clone()))
                .config
                .anti_aliasing
                .as_deref(),
            Some("taa"),
            "the rest is kept"
        );
        // Kept on: stays on.
        store.remember_graphics(&Graphics::default(), all).unwrap();
        store.remember_graphics(&off, bloom).unwrap();
        assert_eq!(Store::load(Some(tmp.0.clone())).config.bloom, Some(true));
        store.remember_graphics(&off, all).unwrap();
        assert_eq!(Store::load(Some(tmp.0.clone())).config.bloom, Some(false));
    }

    #[test]
    fn a_depth_of_field_held_back_is_left_as_it_was_kept() {
        let tmp = TempDir::new("dof");
        let mut store = Store::load(Some(tmp.0.clone()));
        let sharp = Graphics {
            depth_of_field: false,
            ..Graphics::default()
        };
        let (all, held) = (
            HeldOff::default(),
            HeldOff {
                depth_of_field: true,
                ..HeldOff::default()
            },
        );
        let kept = |tmp: &TempDir| Store::load(Some(tmp.0.clone())).config.depth_of_field;
        // Nothing kept: another row's change leaves it unwritten, and bloom is written.
        store.remember_graphics(&sharp, held).unwrap();
        assert_eq!(kept(&tmp), None);
        assert_eq!(Store::load(Some(tmp.0.clone())).config.bloom, Some(true));
        // Kept on: stays on, until its own row is clicked.
        store.remember_graphics(&Graphics::default(), all).unwrap();
        store.remember_graphics(&sharp, held).unwrap();
        assert_eq!(kept(&tmp), Some(true));
        store.remember_graphics(&sharp, all).unwrap();
        assert_eq!(kept(&tmp), Some(false));
    }

    #[test]
    fn nothing_there_means_defaults() {
        let tmp = TempDir::new("empty");
        let store = Store::load(Some(tmp.0.join("missing")));
        assert_eq!(store.server(), DEFAULT_SERVER);
        assert!(store.problems().is_empty());
    }

    #[test]
    fn keys_and_trust_are_remembered_in_their_own_files() {
        let tmp = TempDir::new("roundtrip");
        let dir = tmp.0.join("bingle-3d");
        let mut store = Store::load(Some(dir.clone()));
        store
            .set_guest_key("http://127.0.0.1:8080", Some("bgg_abc".into()))
            .unwrap();
        store.trust("https://box:8443", "AB:CD").unwrap();
        store.trust("https://box:8443", "AB:CD").unwrap();
        store
            .set_session_token("https://box:8443", Some("bgs_xyz".into()))
            .unwrap();

        let again = Store::load(Some(dir.clone()));
        assert_eq!(again.guest_key("http://127.0.0.1:8080"), Some("bgg_abc"));
        assert_eq!(again.session_token("https://box:8443"), Some("bgs_xyz"));
        assert_eq!(again.session_token("http://127.0.0.1:8080"), None);
        assert_eq!(
            again.trusted("https://box:8443").collect::<Vec<_>>(),
            ["AB:CD"]
        );
        assert_eq!(again.trusted("https://other:8443").count(), 0);

        let config = fs::read_to_string(dir.join("config.toml")).unwrap();
        assert!(
            !config.contains("bgg_") && !config.contains("bgs_"),
            "no key in config.toml: {config}"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("keys.toml"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "keys.toml is private");
        }

        let mut again = again;
        again.set_guest_key("http://127.0.0.1:8080", None).unwrap();
        assert_eq!(
            Store::load(Some(dir)).guest_key("http://127.0.0.1:8080"),
            None
        );
    }

    #[test]
    fn the_server_and_auto_login_are_remembered_and_no_password() {
        let tmp = TempDir::new("remember");
        let mut store = Store::load(Some(tmp.0.clone()));
        assert!(
            !store.config.auto_login,
            "off unless the player turns it on"
        );
        store
            .remember(Some("https://games.example.com"), true)
            .unwrap();
        let mut again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.server(), "https://games.example.com");
        assert!(again.config.auto_login);
        // Logging out turns it off and keeps the server.
        again.remember(None, false).unwrap();
        let again = Store::load(Some(tmp.0.clone()));
        assert_eq!(again.server(), "https://games.example.com");
        assert!(!again.config.auto_login);
        let config = fs::read_to_string(tmp.0.join("config.toml")).unwrap();
        assert!(
            !config.contains("auto_login"),
            "off is the default: {config}"
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_reported_and_left_alone() {
        let tmp = TempDir::new("broken");
        let broken = "server = \"https://games.example.com\n";
        fs::write(tmp.0.join("config.toml"), broken).unwrap();
        let mut store = Store::load(Some(tmp.0.clone()));
        assert_eq!(store.problems().len(), 1, "{:?}", store.problems());
        assert!(store.problems()[0].contains("config.toml"));
        assert_eq!(store.server(), DEFAULT_SERVER);

        store.trust("https://box:8443", "AB:CD").unwrap();
        assert_eq!(
            fs::read_to_string(tmp.0.join("config.toml")).unwrap(),
            broken
        );
    }

    #[test]
    fn a_hand_written_config_reads() {
        let tmp = TempDir::new("hand");
        fs::write(
            tmp.0.join("config.toml"),
            "server = \"https://games.example.com\"\nname = \" Ana \"\n\n[[trusted]]\nserver = \"https://box:8443\"\nsha256 = \"AB:CD\"\n",
        )
        .unwrap();
        let store = Store::load(Some(tmp.0.clone()));
        assert!(store.problems().is_empty(), "{:?}", store.problems());
        assert_eq!(store.server(), "https://games.example.com");
        assert_eq!(store.trusted("https://box:8443").count(), 1);
        assert_eq!(store.player_name(), "Ana");
        assert_eq!(Store::load(None).player_name(), DEFAULT_NAME);
    }
}
