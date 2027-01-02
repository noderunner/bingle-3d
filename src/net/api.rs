//! The parts of Bingle's API this client reads, as `serde` types, and the check that a server
//! speaks the API version the client was built for.
//!
//! The types are written by hand and hold only the fields the client uses; unknown fields are
//! ignored, which is what lets the server add fields in a minor version (Bingle's ADR 0134). A
//! test checks them against the JSON Schema Bingle publishes for [`API_VERSION`], kept in
//! `schema/`.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

/// The version of Bingle's API this client is written against: 1.1 added `POST /api/bot-matches`,
/// 1.2 the regions each seat must connect (`goals`), 1.4 the lobby's calls (`start`, `seat`,
/// `leave`, `remove`, `bots`) to the schema, 1.5 the sign-in that answers with a session
/// token, for a client that is not a browser, 1.6 voice chat's calls and events, 1.8 the
/// games built from the server's private overlay marked `private`, 1.10 the positions a
/// legal selection takes pieces from (`captures`), 1.14 the boards of a game played on
/// several side by side (`Board::boards`: Alice chess), 1.17 the files a game offers each
/// client (`clients`, [`ClientIndex`]: a look this client fetches, `downloads`), 1.18 the
/// sign-in code of a server's setup file ([`CodeLoginRequest`], `setup.rs`), and 1.20 the pieces
/// a legal selection turns over and the color each becomes (`converts_to`), 1.26 the games
/// the viewer has a seat in (`GET /api/me/games`, [`OwnGames`]), 1.30 the code of a link
/// that opens the client at a game, traded for who to be ([`ClientSignIn`], `link.rs`), and
/// 1.31 a sample position for every game that starts empty (`GameInfo::preview`, Bingle's ADR
/// 0164), which the pictures on the games' cards are drawn from (`card_pictures.rs`), and 1.36
/// the signature of each build of this client the server offers (`ClientBuild::signature`),
/// which the client's own update checks (`update::offer`), and 1.38 the details a view gives of
/// a seat, each by its kind (`Position::view_details`, Bingle's ADR 0172), and 1.42 the games no
/// longer offered for a new game (`GameDef::withdrawn`, Bingle's ADR 0177), and 1.45 where a
/// finished trick was played and who took it (`Position::finished_tricks`, ADR 0182), and 1.46
/// that a move says it answered a reaction of its seat (`reaction`, [`Played::reaction`]). 1.47
/// added the bot reports and 1.48 single-elimination tournaments, which this client does not
/// read, and 1.49 a seat's details of kinds `pieces` and `rows` ([`SeatDetail::Pieces`],
/// [`SeatDetail::Rows`]: a seat's card, `game_panel.rs`).
pub const API_VERSION: Version = Version {
    major: 1,
    minor: 49,
    patch: 0,
};

/// `GET /api`.
#[derive(Debug, Clone, Deserialize)]
pub struct Index {
    /// The server's own version, which moves with every change to it.
    pub version: String,
    /// Absent on a server from before the API had a version of its own.
    #[serde(default)]
    pub api_version: Option<String>,
}

/// `POST /auth/login`'s body. With `token`, the session comes back as a token in the answer
/// rather than as a browser's cookie.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoginRequest {
    pub handle: String,
    pub password: String,
    pub token: bool,
}

/// `POST /auth/login`'s body from a server's setup file (`setup.rs`): its sign-in code in place
/// of the handle and the password. The answer is a [`SessionTokenResponse`], with no second
/// factor asked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CodeLoginRequest {
    pub code: String,
}

/// `POST /auth/client`'s answer, for a link's code (Bingle's ADR 0163): an account's session as
/// `POST /auth/login` answers one (`token`, `me`), or a new key of a guest (`guest_key`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ClientSignIn {
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub me: Option<Me>,
    #[serde(default)]
    pub guest_key: String,
}

/// `POST /auth/second`'s body: the second step of a sign-in, with a code from the account's
/// authenticator app or one of its recovery codes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SecondRequest {
    /// What `POST /auth/login` answered.
    pub pending: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub recovery_code: String,
}

/// What `POST /auth/login` and `POST /auth/second` answer with `token`: the session's token, or
/// that a code comes next.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SessionTokenResponse {
    /// `bgs_…`; empty when a code comes next.
    #[serde(default)]
    pub token: String,
    /// Who is signed in.
    #[serde(default)]
    pub me: Option<Me>,
    /// The password was right, and a code comes next, sent with `pending`.
    #[serde(default)]
    pub second_factor: bool,
    #[serde(default)]
    pub pending: String,
}

/// `GET /auth/me`: who is asking.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Me {
    /// "account", "guest" or "anonymous".
    pub kind: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub display_name: String,
    /// The account may do nothing but change its password until it does.
    #[serde(default)]
    pub must_change_password: bool,
    /// What the asker may do here (`chat_global`, …); absent when nothing.
    #[serde(default, deserialize_with = "null_as_default")]
    pub caps: Vec<String>,
}

/// `POST /auth/logout`'s answer: what the request is now.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LogoutResponse {
    pub kind: String,
}

/// `GET /api/friends`: an account's friends, requests and game invitations.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FriendsList {
    #[serde(default, deserialize_with = "null_as_default")]
    pub friends: Vec<Friend>,
    /// Asked by them, to be answered.
    #[serde(default, deserialize_with = "null_as_default")]
    pub incoming: Vec<Friend>,
    /// Asked by this account, not answered yet.
    #[serde(default, deserialize_with = "null_as_default")]
    pub outgoing: Vec<Friend>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub invites: Vec<FriendInvite>,
}

/// A friend, or somebody a request is between.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Friend {
    pub handle: String,
    /// What the list calls them ("@ana").
    pub name: String,
    /// Where messages to them go.
    #[serde(default)]
    pub address: String,
    /// They can be seen to be here (only ever true for a friend).
    #[serde(default)]
    pub online: bool,
    /// They can be rung: they are here, or hidden but have written or rung lately.
    #[serde(default)]
    pub can_call: bool,
}

/// One direct message, pushed as a `dm` event, answered by `POST /api/dm`, and listed by
/// `POST /api/dm/history`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DirectMessage {
    pub id: u64,
    /// The sender's address, and `to` the receiver's.
    pub from: String,
    pub to: String,
    /// What the sender went by.
    #[serde(default)]
    pub name: String,
    pub text: String,
    /// When it was sent (RFC 3339).
    #[serde(default)]
    pub at: String,
}

/// `POST /api/dm`'s body.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DirectMessageRequest {
    pub to: String,
    pub text: String,
}

/// `POST /api/dm/history`'s body: what was said with an address.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DirectHistoryRequest {
    pub with: String,
    /// How many of the latest to give.
    pub limit: u32,
}

/// `POST /api/dm/history`'s answer, oldest first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DirectHistory {
    #[serde(default, deserialize_with = "null_as_default")]
    pub messages: Vec<DirectMessage>,
}

/// `POST /api/dm/threads`' answer: the account's conversations.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DirectThreads {
    #[serde(default, deserialize_with = "null_as_default")]
    pub threads: Vec<DirectThread>,
}

/// One conversation, and how much of it is unread on every device.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DirectThread {
    /// The other's address.
    pub with: String,
    pub last_id: u64,
    /// The other's messages after the last this account read, up to `last_id`.
    pub unread: usize,
}

/// `POST /api/dm/read`'s body: the conversation is read up to the message `id`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DirectReadRequest {
    pub with: String,
    pub id: u64,
}

/// A `dm-read` event: a device of this account read a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DirectRead {
    pub with: String,
    /// The other's messages not read, up to the message `last_id`.
    pub unread: usize,
    pub last_id: u64,
}

/// An invitation to a game, from a friend.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FriendInvite {
    pub room: String,
    /// The game's name.
    pub game: String,
    /// Who invited ("@ana").
    pub from: String,
    /// "pending", "accepted" or "declined".
    pub status: String,
    /// News of the game, shown until dismissed.
    #[serde(default)]
    pub notice: String,
}

impl FriendInvite {
    pub fn pending(&self) -> bool {
        self.status == "pending"
    }
}

/// The body of the friends calls: who (`request`, `answer`, `remove`, `invite`), which game
/// (`invite`, `invite-answer`, `dismiss`), and the answer (`answer`, `invite-answer`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FriendBody {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub handle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub room: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept: Option<bool>,
}

/// `GET` and `PUT /api/friends/settings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendSettings {
    /// Friend requests are mailed too.
    pub mail_requests: bool,
    /// Friends see when the account is here (Bingle's ADR 0106).
    pub show_presence: bool,
    /// Friends may invite the account to games.
    pub accept_invites: bool,
    /// A mail says when a friend writes while the account has no page open (Bingle's ADR 0169).
    pub mail_messages: bool,
}

/// `POST /api/here`'s body: here, or (`false`) gone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HereRequest {
    pub here: bool,
}

/// `POST /api/here`'s answer: who else is here. The client reads only that it was taken.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HereResponse {}

/// `POST /api/dm/call`'s body: ring (or answer) `to`, or, with `join` false, hang up.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DirectCallRequest {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    pub join: bool,
}

/// `POST /api/dm/signal`'s body: one WebRTC message for the person called, `data` in the form a
/// browser's `RTCPeerConnection` uses (`voice::Signal`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DirectSignalRequest {
    pub to: String,
    pub kind: String,
    pub data: serde_json::Value,
}

/// `GET /api/rtc/config`: the ICE servers for a call. TURN credentials expire, so it is read
/// again for each call.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RtcConfig {
    #[serde(default, deserialize_with = "null_as_default")]
    pub ice_servers: Vec<IceServer>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct IceServer {
    #[serde(default, deserialize_with = "null_as_default")]
    pub urls: Vec<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub credential: Option<String>,
}

/// A `dm-call` event: somebody rings (or has answered), or a call has ended.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DirectCall {
    /// "ring" or "end".
    pub kind: String,
    /// Their address.
    pub from: String,
    #[serde(default)]
    pub name: String,
    /// It ended because they joined another call.
    #[serde(default)]
    pub dropped: bool,
}

/// A `dm-rtc` event: one WebRTC message from the person called.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DirectSignal {
    pub from: String,
    pub kind: String,
    pub data: serde_json::Value,
}

/// `POST /api/games/{code}/voice`'s body: the seat of `player_name` joins the game's voice chat,
/// or says it is still there (every 15 s; a place lapses after 45), or (`active` false) leaves.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceRequest {
    pub player_name: String,
    pub active: bool,
}

/// `GET` and `POST /api/games/{code}/voice`'s answer: the seats in the call.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VoicePeers {
    #[serde(default, deserialize_with = "null_as_default")]
    pub peers: Vec<VoicePeer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VoicePeer {
    pub seat: u32,
    pub name: String,
}

/// `POST /api/games/{code}/voice/signal`'s body: one WebRTC message for the seat `to`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceSignalRequest {
    pub player_name: String,
    pub to: u32,
    pub kind: String,
    pub data: serde_json::Value,
}

/// A message on a game's voice socket (`/ws/{code}?only=voice`), of the kinds a call acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum VoiceEvent {
    /// The socket listens for the seat: the call may be joined.
    Joined,
    /// A seat joined the call (`join`) or left it.
    Voice { join: bool, seat: u32, name: String },
    /// A WebRTC message from the seat `from`, for this one.
    Signal {
        from: u32,
        kind: String,
        data: serde_json::Value,
    },
    /// Anything else.
    Other(String),
}

impl VoiceEvent {
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Envelope {
            #[serde(rename = "type")]
            kind: String,
            #[serde(default)]
            data: serde_json::Value,
        }
        #[derive(Deserialize)]
        struct VoiceData {
            kind: String,
            seat: u32,
            #[serde(default)]
            name: String,
        }
        #[derive(Deserialize)]
        struct RtcData {
            from: u32,
            kind: String,
            data: serde_json::Value,
        }
        let env: Envelope = serde_json::from_str(text)?;
        Ok(match env.kind.as_str() {
            "joined" => VoiceEvent::Joined,
            "voice" => {
                let d: VoiceData = serde_json::from_value(env.data)?;
                VoiceEvent::Voice {
                    join: d.kind == "join",
                    seat: d.seat,
                    name: d.name,
                }
            }
            "rtc" => {
                let d: RtcData = serde_json::from_value(env.data)?;
                VoiceEvent::Signal {
                    from: d.from,
                    kind: d.kind,
                    data: d.data,
                }
            }
            other => VoiceEvent::Other(other.to_string()),
        })
    }
}

/// The answer of the calls that only say they were done.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OkResponse {
    pub ok: bool,
}

/// A message on `GET /ws-dm`, the account's own socket, of the kinds the client acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum AccountEvent {
    /// The first message: the account's own address, the one others write to.
    Ready { address: String },
    /// The friends list changed: read it again.
    Friends,
    /// A direct message, from a friend or sent by this account (from here or elsewhere).
    Message(DirectMessage),
    /// A device of this account read a conversation.
    Read(DirectRead),
    /// A call rings, or ends.
    Call(DirectCall),
    /// A WebRTC message of a call.
    Signal(DirectSignal),
    /// A kind this client skips (badges, and any added later).
    Other(String),
}

impl AccountEvent {
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Envelope {
            #[serde(rename = "type")]
            kind: String,
            #[serde(default)]
            data: serde_json::Value,
        }
        #[derive(Deserialize)]
        struct ReadyData {
            #[serde(default)]
            address: String,
        }
        let env: Envelope = serde_json::from_str(text)?;
        Ok(match env.kind.as_str() {
            "ready" => AccountEvent::Ready {
                address: serde_json::from_value::<ReadyData>(env.data)?.address,
            },
            "friends" => AccountEvent::Friends,
            "dm" => AccountEvent::Message(serde_json::from_value(env.data)?),
            "dm-read" => AccountEvent::Read(serde_json::from_value(env.data)?),
            "dm-call" => AccountEvent::Call(serde_json::from_value(env.data)?),
            "dm-rtc" => AccountEvent::Signal(serde_json::from_value(env.data)?),
            other => AccountEvent::Other(other.to_string()),
        })
    }
}

/// `POST /api/guest`.
#[derive(Debug, Clone, Deserialize)]
pub struct GuestKey {
    pub key: String,
}

/// One entry of `GET /api/game-defs`: a game, or a layout or variant of one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GameDef {
    pub id: String,
    /// The name from the catalogue, such as "Hex (11×11)".
    pub name: String,
    pub seats_required: u32,
    /// The id of the game this is a layout or variant of.
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub description: String,
    /// Still being designed.
    #[serde(default)]
    pub prototype: bool,
    /// The game's own semantic version: below 1.0.0 it is a beta.
    #[serde(default)]
    pub version: String,
    /// How many tutorials the game has.
    #[serde(default)]
    pub tutorials: u32,
    /// Built from the server's private overlay (a commercial game): this build does not show it,
    /// unless it has a look for it, its own or one the server offers.
    #[serde(default)]
    pub private: bool,
    /// The clients other than the web page that the server has files for, for this game
    /// (API 1.17): [`CLIENT`] among them means it offers a look to fetch.
    #[serde(default, deserialize_with = "null_as_default")]
    pub clients: Vec<String>,
    /// No longer offered for a new game (API 1.42, Bingle's ADR 0177): the games already made of it
    /// play on, so it is listed to name them, and left out of the games to start.
    #[serde(default)]
    pub withdrawn: bool,
    /// A digest of the game's definition as the server gives it (`GET /api/game-defs/{id}`; API
    /// 1.51): while it is the same, so is everything read from there. Empty from an older one.
    #[serde(default)]
    pub digest: String,
    /// A position of it may be laid by hand (`POST …/arrange`, [`ArrangeRequest`]; API 1.52, Bingle's
    /// ADR 0187): it has a test room (`test_room.rs`).
    #[serde(default)]
    pub arranges: bool,
}

impl GameDef {
    /// Whether the server offers this client a look for the game.
    pub fn offers_look(&self) -> bool {
        self.clients.iter().any(|c| c == CLIENT)
    }
}

/// This client's name among a game's `clients`: the folder of a pack that holds its files.
pub const CLIENT: &str = "bingle-3d";

/// `GET /api/game-defs/{id}/clients/{client}`: the files a client draws a game with (API 1.17).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ClientIndex {
    #[serde(default, deserialize_with = "null_as_default")]
    pub files: Vec<ClientFile>,
}

/// One file of a [`ClientIndex`], fetched from `.../clients/{client}/files/{path}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ClientFile {
    /// Its path in the client's folder, `/` between the folders.
    pub path: String,
    pub size: u64,
    /// The SHA-256 of its bytes, in lower-case hex: the name it is kept by.
    pub sha256: String,
}

/// `GET /api/client`: the builds of this client the server offers, for each platform the newest
/// it has that can use its API (API 1.18). The client's own update reads it (`update::offer`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ClientBuilds {
    #[serde(default, deserialize_with = "null_as_default")]
    pub builds: Vec<ClientBuild>,
}

/// One archive of a [`ClientBuilds`], fetched from `/api/client/files/{file}`. Nothing in it is
/// the server's word: what counts is the signature, checked against the project's keys.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ClientBuild {
    /// What it runs on, as its archive is named: `linux-x86_64`, `windows-x86_64`, `steam-frame`.
    pub platform: String,
    pub version: String,
    /// The archive's name, and the last part of its address.
    pub file: String,
    pub size: u64,
    /// The SHA-256 of the archive, in lower-case hex, and its ETag.
    pub sha256: String,
    /// The archive's `.sig` file without its LF, when the server's folder has one.
    #[serde(default)]
    pub signature: Option<String>,
}

/// `GET /api/games`.
#[derive(Debug, Clone, Deserialize)]
pub struct OpenGames {
    #[serde(default, deserialize_with = "null_as_default")]
    pub games: Vec<OpenGame>,
}

/// An unfinished game this viewer may find.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OpenGame {
    pub room_code: String,
    pub game_def_id: String,
    pub name: String,
    /// "waiting" (for players, or for the host to start it) or "active".
    pub status: String,
    pub seats: u32,
    pub open_seats: u32,
    /// The seats that are taken, by people and bots.
    #[serde(default, deserialize_with = "null_as_default")]
    pub players: Vec<Player>,
    /// Whose impulse the game is waiting for, once it has started.
    #[serde(default)]
    pub impulse_seat: Option<u32>,
    /// It waits for its host to start it, even with every seat filled.
    #[serde(default)]
    pub lobby: bool,
    /// A seat is kept for this viewer, a friend of the game's creator.
    #[serde(default)]
    pub reserved_for_you: bool,
}

/// `GET /api/me/games` (API 1.26): the games this viewer, a guest or an account, has a seat in.
#[derive(Debug, Clone, Deserialize)]
pub struct OwnGames {
    #[serde(default, deserialize_with = "null_as_default")]
    pub games: Vec<OwnGame>,
}

/// A game this viewer has a seat in. It is the viewer's for being listed: it carries no seat
/// index, and nothing of whose turn it is.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OwnGame {
    pub room_code: String,
    pub game_def_id: String,
    pub name: String,
    /// "waiting", "active" or "finished".
    pub status: String,
    /// The names this viewer plays under, one for each seat held.
    #[serde(default, deserialize_with = "null_as_default")]
    pub seats: Vec<String>,
}

/// A taken seat, as `GET /api/games` lists it (these field names are capitalised on the wire).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Player {
    #[serde(rename = "Seat")]
    pub seat: u32,
    /// The seat's color word: an identifier, not a color to draw (Bingle's ADR 0124).
    #[serde(rename = "Color")]
    pub color: String,
    #[serde(rename = "Name")]
    pub name: String,
    /// The bot's id when a built-in bot plays the seat, empty otherwise.
    #[serde(rename = "Bot", default)]
    pub bot: String,
}

/// `GET /api/game-defs/{id}`: a game as the rules see it. Only what the client draws from.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct GameInfo {
    pub id: String,
    pub name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub seats: Vec<SeatDef>,
    pub board: Board,
    /// The game's actions, for what a button that plays one says.
    #[serde(default, deserialize_with = "null_as_default")]
    pub actions: Vec<ActionDef>,
    /// The regions of the board each seat must connect, as data (API 1.2).
    #[serde(default, deserialize_with = "null_as_default")]
    pub goals: Vec<Goal>,
    /// The kinds of piece, and the color word of each that has one.
    #[serde(default, deserialize_with = "null_as_default")]
    pub pieces: Vec<PieceDef>,
    /// Numbers each seat keeps that hold no pieces (Blooms' captured stones), and the count a win
    /// rule wants of each.
    #[serde(default, deserialize_with = "null_as_default")]
    pub counters: Vec<Counter>,
    /// The opening, when the game has one.
    #[serde(default)]
    pub opening: Option<Opening>,
    /// What each seat starts with off the board, by pool: pieces (Tak's stones and capstones)
    /// or a counter's number.
    #[serde(default, deserialize_with = "null_as_default")]
    pub reserves: BTreeMap<String, u32>,
    /// The suits and the kinds of card of a card game, and the zones its cards lie in (the
    /// position names its cards by id only). None for a game with no cards.
    #[serde(default)]
    pub cards: Option<Cards>,
    /// How its rules are kept: `ruleset` for rules written in Go, which may keep secrets from a
    /// seat (a hand of cards): the server then shows everybody a public view of the position,
    /// and a seat's own to whoever holds it (`Session::state`).
    #[serde(default)]
    pub engine: String,
    /// The clients the server has files for, for this game (API 1.17), as [`GameDef::clients`].
    #[serde(default, deserialize_with = "null_as_default")]
    pub clients: Vec<String>,
    /// The game's own words for how it ended (Bingle ADR 0150), by reason or `reason:detail`; they
    /// follow "won" or "a draw". Read through [`crate::table::ending_words`].
    #[serde(default, deserialize_with = "null_as_default")]
    pub endings: BTreeMap<String, String>,
    /// What a new game looks like: the pieces on the board, and each color's reserve.
    #[serde(default)]
    pub start: Option<Start>,
    /// A sample game in play, for a game that starts with an empty board (API 1.31): the
    /// squares as in `start`'s.
    #[serde(default, deserialize_with = "null_as_default")]
    pub preview: BTreeMap<String, Vec<PieceOnBoard>>,
    /// A game in progress in the shape of a position's `ext.view`, for a game whose table is
    /// not a board (a card game). Kept as it came.
    #[serde(default)]
    pub sample_view: Option<serde_json::Value>,
    /// What the keys of the view's overlays mean.
    #[serde(default)]
    pub display: Option<Legend>,
}

/// `GameInfo::display`: the words of each tint's key. How one is drawn is the client's.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Legend {
    #[serde(default, deserialize_with = "null_as_default")]
    pub tints: BTreeMap<String, Tint>,
}

/// What a tint is called, and what it does.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Tint {
    pub label: String,
    #[serde(default)]
    pub text: String,
}

/// `GameInfo::start`: the pieces on each position, the bottom one first, and what each color
/// holds off the board, by pool.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Start {
    #[serde(default, deserialize_with = "null_as_default")]
    pub cells: BTreeMap<String, Vec<PieceOnBoard>>,
    #[serde(default)]
    pub reserves: serde_json::Value,
}

impl GameInfo {
    /// Whether a position may hold what only one seat sees, so that a client playing a seat
    /// reads it as that seat.
    pub fn may_keep_secrets(&self) -> bool {
        self.engine == "ruleset"
    }
}

/// What a card game's cards are (`GameInfo.cards`). Only what the client draws from: not the
/// colors of the web page's own drawing (Bingle's ADR 0124).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Cards {
    /// Each suit by its id.
    #[serde(default, deserialize_with = "null_as_default")]
    pub suits: BTreeMap<String, Suit>,
    /// Every kind of card the game has.
    #[serde(default, deserialize_with = "null_as_default")]
    pub types: Vec<CardType>,
    /// The places cards can be.
    #[serde(default, deserialize_with = "null_as_default")]
    pub zones: Vec<ZoneDef>,
}

impl Cards {
    /// The kind of a card on the table, by its id: a kind's id, with `#` and which of its
    /// copies it is when the game has several (two decks).
    pub fn type_of(&self, card: &str) -> Option<&CardType> {
        let kind = card.split('#').next().unwrap_or(card);
        self.types.iter().find(|t| t.id == kind)
    }
}

/// A suit: how it is named and its pip, as text.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Suit {
    #[serde(default)]
    pub label: String,
    /// The text drawn as its pip (♠, or a short word).
    #[serde(default)]
    pub symbol: String,
}

/// A kind of card: its suit's id and its rank, when it has them.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct CardType {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub suit: String,
    #[serde(default)]
    pub rank: String,
}

/// A place cards can be.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct ZoneDef {
    pub id: String,
    #[serde(default)]
    pub label: String,
}

/// A number each seat keeps in a reserve pool of that `id`, holding no pieces.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Counter {
    pub id: String,
    #[serde(default)]
    pub label: String,
    /// The count a win rule wants (Blooms' captures), 0 for none.
    #[serde(default)]
    pub max: u32,
}

/// A kind of piece of a game definition.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct PieceDef {
    /// Its id, as a selection's `piece` names it.
    #[serde(rename = "type")]
    pub id: String,
    /// What players call it ("Ember"), and how it plays, in words, when the game says.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub rules: String,
    /// The color word it is played in, when it has one (Blooms' stones each have their own).
    #[serde(default)]
    pub color: String,
    /// The reserve pool it is taken from (Tak's flat and standing stones share one).
    #[serde(default)]
    pub pool: String,
    /// Whether another piece may go on it (a standing stone and a capstone may not).
    #[serde(default = "yes")]
    pub coverable: bool,
}

fn yes() -> bool {
    true
}

/// The opening, when the game has one: its first `plies`, and whose pieces are placed in it
/// (`opponent`: each seat places a piece of another's, as Tak's first stones are).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Opening {
    pub plies: u64,
    #[serde(default)]
    pub owner: String,
}

/// A goal of the game: for `connect`, a group of the seat's pieces that joins regions of the
/// board. A client skips a type it does not know.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Goal {
    #[serde(rename = "type")]
    pub kind: String,
    /// The seat whose goal it is; every seat's when absent.
    #[serde(default)]
    pub seat: Option<u32>,
    /// Pairs of regions to connect, any one pair winning.
    #[serde(default, deserialize_with = "null_as_default")]
    pub regions: Vec<Vec<String>>,
    /// Regions of which a group must touch `touch`, instead of pairs.
    #[serde(default, deserialize_with = "null_as_default")]
    pub of: Vec<String>,
}

impl Goal {
    /// Every region the goal names.
    pub fn named_regions(&self) -> impl Iterator<Item = &str> {
        self.regions
            .iter()
            .flatten()
            .chain(&self.of)
            .map(String::as_str)
    }
}

/// One of a game's actions (placing, stepping, swapping sides), as the rules name it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ActionDef {
    pub id: String,
    /// In words, such as "Swap sides".
    pub label: String,
    /// The kind of action it is: what the rules do with it ("patience", a move of cards
    /// between piles).
    #[serde(rename = "type", default)]
    pub kind: String,
    /// What it does, in a few sentences, for a card shown while it is pointed at.
    #[serde(default)]
    pub hint: String,
    /// What the player is asked next once they have chosen it ("Choose an area to battle in."),
    /// where the game says.
    #[serde(default)]
    pub impulse: String,
}

/// A seat of a game definition.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SeatDef {
    pub seat: u32,
    /// An identifier, not a color to draw (Bingle's ADR 0124).
    pub color: String,
    /// What the seat is called, in words ("Red (top – bottom)").
    pub label: String,
    /// Every color word the seat plays, when it plays several (Bingle's ADR 0117).
    #[serde(default, deserialize_with = "null_as_default")]
    pub colors: Vec<String>,
}

impl SeatDef {
    /// Every color the seat plays, its `color` first: `colors` where the server lists several,
    /// else its one `color`.
    pub fn played(&self) -> impl Iterator<Item = &str> {
        let one = self.colors.is_empty().then_some(self.color.as_str());
        self.colors.iter().map(String::as_str).chain(one)
    }
}

/// The board as the rules see it.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Board {
    /// "grid", "hex" or "explicit".
    pub kind: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub positions: Vec<BoardPosition>,
    /// Named sets of positions, such as a board's edges.
    #[serde(default, deserialize_with = "null_as_default")]
    pub regions: BTreeMap<String, Vec<String>>,
    /// For a game played on several boards side by side (Alice chess), each board's positions,
    /// left to right; empty for one board. The rules see one board, and the positions keep their
    /// coordinates (board B's columns run on from board A's); each is drawn as a board of its own.
    #[serde(default, deserialize_with = "null_as_default")]
    pub boards: Vec<BoardPart>,
}

/// One of the boards a game is played on.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct BoardPart {
    #[serde(default, deserialize_with = "null_as_default")]
    pub positions: Vec<String>,
}

/// One position, at its layout coordinates: one unit between neighbours, y growing downwards.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BoardPosition {
    pub id: String,
    pub x: f32,
    pub y: f32,
    /// What players call it ("North Atlantic"), where the game names it: else its id.
    #[serde(default)]
    pub name: String,
}

/// One entry of `GET /api/bots`: a built-in bot.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BotInfo {
    pub id: String,
    pub label: String,
}

/// `POST /api/bot-matches`' body. A game of two seats names its bots in `bot_a` and `bot_b`,
/// which every server reads; a larger one names one for each seat in `bots` (API 1.50).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BotMatchRequest {
    pub game_def_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_a: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_b: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bots: Vec<String>,
    /// The game's setup choices, as [`CreateGameRequest::options`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Value>,
    /// The pause between moves (the server's default, when left out).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_ms: Option<u32>,
}

impl BotMatchRequest {
    /// A match of `bots`, one for each seat in order.
    pub fn new(game_def_id: &str, bots: Vec<String>) -> Self {
        let mut request = BotMatchRequest {
            game_def_id: game_def_id.to_string(),
            bot_a: None,
            bot_b: None,
            bots,
            options: None,
            delay_ms: None,
        };
        if let [a, b] = request.bots.as_slice() {
            (request.bot_a, request.bot_b) = (Some(a.clone()), Some(b.clone()));
            request.bots.clear();
        }
        request
    }
}

/// What `GET /api/game-defs/{id}` says of setting the game up, beside [`GameInfo`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupDef {
    /// The game this is a layout of: what saved setups are kept under.
    #[serde(default)]
    pub family: String,
    /// The game has a catalogue of what a table can be set up with ([`SetupCatalog`]).
    #[serde(default)]
    pub setup_catalog: bool,
    /// The minutes the game suggests for a clock.
    #[serde(default)]
    pub default_clock_minutes: u64,
    #[serde(default)]
    pub params: SetupParams,
}

/// Of a game's parameters, those its lobby goes by.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupParams {
    /// More factions than the table has seats: its players choose among them.
    #[serde(default, deserialize_with = "null_as_default")]
    pub faction_pool: Vec<String>,
}

/// `GET /api/game-defs/{id}/setup-catalog`: what a table of the game can be set up with.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupCatalog {
    #[serde(default, deserialize_with = "null_as_default")]
    pub tabs: Vec<SetupTab>,
    /// Ready-made tables.
    #[serde(default, deserialize_with = "null_as_default")]
    pub presets: Vec<SetupPreset>,
    /// The option that puts one thing in another's place.
    #[serde(default)]
    pub swaps: Option<SetupSwaps>,
    /// More items, each with `slots`: what lies on the board where the player says.
    #[serde(default, deserialize_with = "null_as_default")]
    pub tokens: Vec<SetupItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupTab {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: Vec<SetupItem>,
}

/// One thing a table can have. It is chosen by its `option`: a list that holds `value`, or
/// true where it has none; or, of one with `slots` (an option of the kind `area-choice`), the
/// position each lies on, by the slot's id.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupItem {
    pub id: String,
    /// `faction` for what sits in a seat.
    #[serde(default)]
    pub kind: String,
    pub name: String,
    pub option: String,
    #[serde(default)]
    pub value: String,
    /// The heading it stands under.
    #[serde(default)]
    pub group: String,
    /// It counts toward the number recommended, and a shuffle may deal it.
    #[serde(default)]
    pub budget: bool,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub ability: String,
    /// What it takes to have it, in words.
    #[serde(default)]
    pub how: String,
    /// The factions it cannot be had beside, by id.
    #[serde(default, deserialize_with = "null_as_default")]
    pub without: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub slots: Vec<AreaSlot>,
    /// The positions of this layout that its slots may lie on, and those of them that they may not
    /// beside a faction, by its id.
    #[serde(default, deserialize_with = "null_as_default")]
    pub areas: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub barred: BTreeMap<String, Vec<String>>,
}

/// What of an item lies on a position, or on up to `max` different ones.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AreaSlot {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub max: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupPreset {
    pub id: String,
    pub name: String,
    pub game_def_id: String,
    #[serde(default)]
    pub options: serde_json::Value,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupSwaps {
    /// The option's name.
    pub id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub slots: Vec<SwapSlot>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub choices: Vec<SwapChoice>,
}

/// What can be replaced: `id` is the faction it belongs to.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SwapSlot {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub recommended: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SwapChoice {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub text: String,
}

/// `GET /api/setup-profiles`: the setups saved for a family of games, the caller's first.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupProfiles {
    #[serde(default, deserialize_with = "null_as_default")]
    pub profiles: Vec<SetupProfile>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SetupProfile {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub mine: bool,
    #[serde(default)]
    pub shared: bool,
    pub game_def_id: String,
    #[serde(default)]
    pub options: serde_json::Value,
}

/// `POST /api/setup-profiles`' body: an account saves a setup, in place of its own of the name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SaveSetupRequest {
    pub name: String,
    pub game_def_id: String,
    pub options: serde_json::Value,
    pub shared: bool,
}

/// How long nothing may happen in a game played in real time before its player is warned, and
/// before the others may give the seat to a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RealTime {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_warning_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_warning_seconds: Option<u64>,
}

/// A game set up for later: at a time, or at whichever of several suits those invited. The
/// times are a clock's on a wall in `zone` (Bingle's ADR 0171).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Schedule {
    pub zone: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_at: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub local_slots: Vec<String>,
    pub invite: Vec<String>,
}

/// `POST /api/bot-matches`' answer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BotMatchResponse {
    pub room_code: String,
}

/// `GET /api/games/{code}`: who sits where.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Game {
    pub game_def_id: String,
    /// "waiting" until every seat is filled, then "active", then "finished".
    pub status: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub seats: Vec<GameSeat>,
    /// A link to the game's page, to send to somebody who should join it.
    #[serde(default)]
    pub invite_url: String,
    /// Each seat's time, in a game played with a clock.
    #[serde(default)]
    pub clock: Option<Clock>,
    /// When the seat on impulse runs out of time (RFC 3339), in a timed game, and the server's
    /// time when it said so.
    #[serde(default)]
    pub impulse_deadline: String,
    #[serde(default)]
    pub server_time: String,
    /// The time each move may take, in a game timed by the move.
    #[serde(default)]
    pub move_time_seconds: Option<u64>,
    /// It waits for its host's start, even with every seat taken.
    #[serde(default)]
    pub lobby: bool,
    /// The host's seat: the person who may start the game and clear other seats before it
    /// starts. Absent when no person sits.
    #[serde(default)]
    pub host_seat: Option<u32>,
    /// The seats kept for friends of the creator (Bingle's ADR 0107).
    #[serde(default, deserialize_with = "null_as_default")]
    pub reservations: Vec<Reservation>,
}

/// A seat kept for a friend.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Reservation {
    pub seat: u32,
    pub handle: String,
    /// It is kept for this viewer.
    #[serde(default)]
    pub yours: bool,
}

/// A game clock: what each seat has left, and whose time is running.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Clock {
    #[serde(default, deserialize_with = "null_as_default")]
    pub seats: Vec<SeatClock>,
    #[serde(default)]
    pub running: Option<u32>,
    #[serde(default)]
    pub increment_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SeatClock {
    pub seat: u32,
    pub initial_seconds: u64,
    pub seconds_left: f64,
}

impl Game {
    /// The friend `seat` is kept for, if it is kept for somebody.
    pub fn kept_for(&self, seat: u32) -> Option<&Reservation> {
        self.reservations.iter().find(|r| r.seat == seat)
    }

    /// A seat this viewer may take: open, and not kept for somebody else.
    pub fn has_seat_for_me(&self) -> bool {
        self.seats.iter().any(|s| {
            s.name.is_empty() && s.bot.is_empty() && self.kept_for(s.seat).is_none_or(|r| r.yours)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GameSeat {
    pub seat: u32,
    pub color: String,
    /// Empty while the seat is free.
    #[serde(default)]
    pub name: String,
    /// The bot's id when a built-in bot plays the seat.
    #[serde(default)]
    pub bot: String,
    /// The seat is this client's guest's own.
    #[serde(default)]
    pub yours: bool,
}

/// `POST /api/games`' body. With `opponent`, that bot fills every seat but the creator's and the
/// game starts at once; without it, the game waits for people to join.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CreateGameRequest {
    pub game_def_id: String,
    pub player_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opponent: Option<String>,
    /// The creator's seat (the first, when left out).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<u32>,
    /// A built-in bot in each of these seats, by seat number; the others stay open.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub seat_bots: BTreeMap<String, String>,
    /// A game clock: each seat's time, and what a seat gains each time it hands the turn on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock_increment_seconds: Option<u64>,
    /// The time each move may take.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub move_time_seconds: Option<u64>,
    /// Wait for the creator's start, even with every seat taken.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lobby: bool,
    /// Seats kept for friends of the creator, by seat number: their handles. The server then
    /// keeps the game waiting for its creator's start, and invites them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub reserved_seats: BTreeMap<String, String>,
    /// More seats the creator plays.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also_seats: Vec<u32>,
    /// Left out of every list of games.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invite_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub real_time: Option<RealTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schedule: Option<Schedule>,
    /// The game's own setup choices, by option.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Value>,
    /// The position it starts from, where not the game's own start, and the seat to play there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_state: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_seat: Option<u32>,
}

impl CreateGameRequest {
    /// The creator in the first seat, the others open or filled by `opponent`, and no clock.
    pub fn new(game_def_id: &str, player_name: &str, opponent: Option<String>) -> Self {
        CreateGameRequest {
            game_def_id: game_def_id.to_string(),
            player_name: player_name.to_string(),
            opponent,
            seat: None,
            seat_bots: BTreeMap::new(),
            clock_seconds: None,
            clock_increment_seconds: None,
            move_time_seconds: None,
            lobby: false,
            reserved_seats: BTreeMap::new(),
            also_seats: Vec::new(),
            invite_only: false,
            real_time: None,
            schedule: None,
            options: None,
            start_state: None,
            start_seat: None,
        }
    }
}

/// `POST /api/game-defs/{id}/arrange`'s body (API 1.52, Bingle's ADR 0187): a position, and what to
/// change of it. The server keeps none of it: each answer has the whole position, to send with the next.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ArrangeRequest {
    /// A new game's setup choices, with the game's own id; the answer names the game they make.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Value>,
    /// The position, as an answer had it; the game's own start without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ArrangeChange>,
    /// The fight the last change begins is played out, each choice in it made at random.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub play: bool,
}

/// One change of a position laid by hand: `do` is what is done, and what else it says goes with that.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ArrangeChange {
    #[serde(rename = "do")]
    pub what: ArrangeWhat,
    /// The thing put, taken or moved, and whose ([`ArrangeThing`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub thing: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// Where: from there, for one moved, `to` another.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    /// The setting set, and what to ([`ArrangeSetting`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub setting: String,
    pub value: i64,
    /// The seat whose turn it is to be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<u32>,
    /// The fight to begin ([`ArrangeFight`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fight: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrangeWhat {
    /// Whatever is under way is over with, and nothing is asked.
    #[default]
    Rest,
    /// Everything is taken off the board.
    Clear,
    Put,
    Take,
    Move,
    Set,
    Turn,
    Fight,
}

/// What `arrange` answers: a position laid by hand.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Arranged {
    /// The game it is of, its setup in its id.
    pub game_def_id: String,
    /// The whole position, to keep, to send back and to start a game from: nothing here reads it.
    pub position: serde_json::Value,
    /// The same as a table shows it.
    #[serde(default, deserialize_with = "null_as_default")]
    pub state: Position,
    pub seat: u32,
    pub kit: ArrangeKit,
    /// The selections of a fight played out, as a game's socket tells of them (`move` events' `data`).
    #[serde(default, deserialize_with = "null_as_default")]
    pub moves: Vec<serde_json::Value>,
}

/// What may be changed of a position, as the game says.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ArrangeKit {
    #[serde(default, deserialize_with = "null_as_default")]
    pub things: Vec<ArrangeThing>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub settings: Vec<ArrangeSetting>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub fights: Vec<ArrangeFight>,
}

/// Something that may be put at a position: a piece, or a mark that is none (its `badge`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ArrangeThing {
    pub id: String,
    pub label: String,
    /// Whose it is; nobody's where it is empty.
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub piece: String,
    #[serde(default)]
    pub badge: String,
    /// The heading it is listed under.
    #[serde(default)]
    pub group: String,
    /// How many more may be put; none where there is no end of them.
    #[serde(default)]
    pub left: Option<u32>,
}

/// A number that goes with the position and is not on the board, a seat's or (seat 0) the game's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ArrangeSetting {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub seat: u32,
    pub value: i64,
    pub most: i64,
}

/// A fight that may begin where the pieces stand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ArrangeFight {
    pub id: String,
    pub label: String,
    pub at: String,
    pub seat: u32,
}

/// `POST /api/games/{code}/join`'s body: take an open seat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JoinRequest {
    pub player_name: String,
    pub role: String,
}

/// `POST /api/games/{code}/join`'s answer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct JoinResponse {
    pub role: String,
    #[serde(default)]
    pub seat: Option<u32>,
}

/// The body of the calls a seated player makes about the game as a whole (`resign`, and in a
/// game not yet started `start` and `leave`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerRequest {
    pub player_name: String,
}

/// The body of the lobby's calls on one seat: move to it (`seat`), or clear it (`remove`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SeatRequest {
    pub player_name: String,
    pub seat: u32,
}

/// `POST /api/games/{code}/bots`' body: a built-in bot in an open seat of a game not yet started.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AddBotRequest {
    pub player_name: String,
    pub bot: String,
    /// The open seat it takes (the lowest, when left out).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<u32>,
}

/// `POST /api/games/{code}/seat-faction`'s body: who a seat of a game not yet started is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SeatFactionRequest {
    pub player_name: String,
    pub seat: u32,
    pub faction: String,
}

/// `POST /api/games/{code}/bots`' answer. Who sits where arrives on the socket.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AddBotResult {
    pub seat: u32,
    pub status: String,
}

/// The answer of the lobby's other calls: where the game stands after one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GameStatus {
    pub status: String,
    pub lobby: bool,
}

/// `POST /api/games`' answer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CreateGameResponse {
    pub room_code: String,
    pub seat: u32,
}

/// `GET /api/games/{code}/selections`: what the seat on impulse may select next, after the
/// selections `made` (Bingle's ADR 0114).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Selections {
    pub seat: u32,
    /// The impulses played so far; a move sent with it is refused if the game has moved on.
    pub ply: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub made: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub options: Vec<LegalSelection>,
    /// The selections made are a whole move, to send as one.
    pub complete: bool,
    /// The selections made may be sent as they are, though more may follow (Blooms' second
    /// stone).
    #[serde(default)]
    pub may_end: bool,
    /// The position after the selections made, as this seat sees it: what the view then asks
    /// (a line to remove, after the move that made it). Not when nothing is made.
    #[serde(default)]
    pub state: Option<Position>,
}

/// One selection the seat may make, and the gestures that enter it.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct LegalSelection {
    pub notation: String,
    pub action: String,
    /// The position it places on or moves to, when it has one.
    #[serde(default)]
    pub to: Option<String>,
    /// The position it moves from, and the kind of piece it places, when it says.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub piece: Option<String>,
    /// Where what follows the move goes, in a move of two parts (an arrow shot from where a
    /// piece landed).
    #[serde(default)]
    pub aim: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub gestures: Vec<Gesture>,
    /// The positions whose pieces it takes off the board (API 1.10): absent for none, and in a
    /// game with secrets or for a selection that rolls or draws.
    #[serde(default, deserialize_with = "null_as_default")]
    pub captures: Vec<String>,
    /// The positions whose pieces it turns over where they stand, and the color word each
    /// turns to (API 1.20): absent as `captures` are.
    #[serde(default, deserialize_with = "null_as_default")]
    pub converts_to: BTreeMap<String, String>,
    /// The pieces that stand on a position after it and did not before (API 1.56, Bingle's ADR 0189),
    /// from the bottom of a stack up: empty when nothing arrives. `None` where the server does not
    /// say, as an older one: what it puts down is then to be had from `piece` (`kinds.rs`).
    #[serde(default)]
    pub puts: Option<Vec<Arrival>>,
    /// The positions a piece it moves lands on, in order, where it lands on more than one
    /// (a chain of jumps; a stack's drops): absent otherwise.
    #[serde(default, deserialize_with = "null_as_default")]
    pub path: Vec<String>,
}

impl LegalSelection {
    /// Whether it is done with a piece where it stands (it goes onto a post there, or steps off
    /// it): a click on where it is, the piece, and the same place again.
    pub fn stays(&self) -> bool {
        matches!(&self.gestures[..], [.., at, piece, to]
            if at.is_pos() && piece.kind == "piece" && to == at)
    }
}

/// A piece that a selection brings to a position.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Arrival {
    pub at: String,
    /// Its kind, or a badge of the game's legend.
    pub piece: String,
    /// Its color word, empty for what is nobody's.
    #[serde(default)]
    pub color: String,
}

/// One thing a player does to enter a selection: a click on a position (`pos`), a choice of
/// piece (`piece`), of a count (`count`) or of an action (`action`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
pub struct Gesture {
    pub kind: String,
    pub value: String,
}

impl Gesture {
    pub fn pos(id: &str) -> Self {
        Gesture {
            kind: "pos".into(),
            value: id.into(),
        }
    }

    /// A choice of the kind of piece `id`.
    pub fn piece(id: &str) -> Self {
        Gesture {
            kind: "piece".into(),
            value: id.into(),
        }
    }

    /// A click on the board, rather than a choice from a list.
    pub fn is_pos(&self) -> bool {
        self.kind == "pos"
    }
}

/// `POST /api/games/{code}/moves`' body: the whole move, its selections' notations joined by
/// `; `, made against `ply`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MoveRequest {
    pub player_name: String,
    pub notation: String,
    pub ply: u64,
}

/// `POST /api/games/{code}/moves`' answer. The moves themselves come on the game's socket.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MoveResponse {
    pub state: GameState,
}

/// Where a game stands: the position and whose impulse it is, or how it ended. Read from
/// `GET /api/games/{code}/state`, and the same fields come with every `move` and `state` event.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GameState {
    /// The position. Each game has its own document; the client reads only its cells.
    #[serde(default, deserialize_with = "null_as_default")]
    pub state: Position,
    pub status: String,
    #[serde(default)]
    pub impulse_seat: Option<u32>,
    /// Moves played so far, a move being one impulse, as `ply` is. (A `move` event's `seq`
    /// counts selections instead, of which a move may be several: `Event::Move`.)
    #[serde(default)]
    pub move_seq: u64,
    /// Impulses played so far.
    #[serde(default)]
    pub ply: u64,
    #[serde(default)]
    pub winner_seat: Option<u32>,
    /// Seats that share a draw.
    #[serde(default, deserialize_with = "null_as_default")]
    pub drawn_seats: Vec<u32>,
    /// Every seat lost.
    #[serde(default)]
    pub all_lost: bool,
    /// Why it ended, as a word ("connection", "resign").
    #[serde(default)]
    pub end_reason: String,
    /// The detail of the reason, when the game gives one.
    #[serde(default)]
    pub end_detail: String,
    /// The clock after the change, in a game played with one (events carry it; the state
    /// endpoint does not).
    #[serde(default)]
    pub clock: Option<Clock>,
    /// As in [`Game`]: when the seat on impulse runs out of time, and the server's time then.
    #[serde(default)]
    pub impulse_deadline: String,
    #[serde(default)]
    pub server_time: String,
}

/// The full position document's cells: each position's stack, bottom first.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Position {
    #[serde(default, deserialize_with = "null_as_default")]
    pub cells: BTreeMap<String, Vec<PieceOnBoard>>,
    /// What each seat holds off the board, by the seat's color word: a number for each pool.
    /// Kept as it came, since each game has its own; read with [`Position::count`].
    #[serde(default)]
    pub reserves: serde_json::Value,
    /// A game whose rules are written in Go keeps more here, with a view of it to draw from
    /// (`ext.view`: each seat's counters, the walls between positions). Kept as it came.
    #[serde(default)]
    pub ext: serde_json::Value,
    /// A card game's cards, zone by zone, as this client may see them.
    #[serde(default)]
    pub cards: CardTable,
}

/// The cards of a game in progress: each zone's, by its name (a zone's id; `id:seat` for a
/// seat's own).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CardTable {
    #[serde(default, deserialize_with = "null_as_default")]
    pub zones: BTreeMap<String, CardZone>,
}

/// A zone's cards in order, the bottom one first.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CardZone {
    #[serde(default, deserialize_with = "null_as_default")]
    pub cards: Vec<CardOnTable>,
}

/// One card where it lies: its id, empty for one whose face this client may not see, and
/// whether it lies face up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct CardOnTable {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub up: bool,
}

impl CardOnTable {
    /// Whether its face is shown: it lies face up and this client may see it.
    pub fn shown(&self) -> bool {
        self.up && !self.id.is_empty()
    }
}

/// A zone of the view's table that holds cards last played together (`ZoneView` with `from`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedTrick {
    /// The zone that holds them now.
    pub zone: String,
    /// The zone they were last in, together: where they are shown for a moment.
    pub from: String,
    /// The seat that took them, 0 for none. The card it won them with is the one captioned
    /// with that seat's label.
    pub taken_by: u32,
    pub cards: Vec<CardOnTable>,
    pub captions: Vec<String>,
}

impl FinishedTrick {
    /// The cards by which a client knows these are not the ones shown before.
    pub fn ids(&self) -> Vec<&str> {
        self.cards.iter().map(|c| c.id.as_str()).collect()
    }
}

/// One of a seat's details in the view (`SeatDetail` in Bingle's schema): its label in the
/// game's own words, and its value by its kind. Only the kinds this client shows are here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeatDetail {
    /// Kind `seat`: another seat of the game ("Target: South").
    Seat { label: String, seat: u32 },
    /// Kind `pieces` (API 1.49): pieces standing by the seat and not on the board, each kind
    /// with how many (a pool still to be placed, pieces taken).
    Pieces {
        label: String,
        pieces: Vec<DetailPieces>,
    },
    /// Kind `rows` (API 1.49): lines in the game's own words, each perhaps marked done or not
    /// yet (a checklist).
    Rows { label: String, rows: Vec<DetailRow> },
}

/// One kind of piece in a detail of kind `pieces`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DetailPieces {
    /// A piece type of the game's definition.
    pub piece: String,
    /// The color they are (a name, never paint): the seat's own, or another's for pieces taken.
    pub color: String,
    /// How many there are, none included.
    pub count: u32,
    /// How many there are in all, when the game says.
    #[serde(default)]
    pub of: Option<u32>,
}

/// One line of a detail of kind `rows`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DetailRow {
    /// The line, in the game's own words.
    pub text: String,
    /// Done (true) or not yet (false); a line without it has no mark.
    #[serde(default)]
    pub done: Option<bool>,
    /// More about the line, which this client does not show.
    #[serde(default)]
    pub note: String,
}

impl DetailPieces {
    /// A kind of piece as the view gives it, if it is whole.
    fn read(value: &serde_json::Value) -> Option<DetailPieces> {
        let kind: DetailPieces = serde_json::from_value(value.clone()).ok()?;
        (!kind.piece.is_empty() && !kind.color.is_empty()).then_some(kind)
    }
}

impl DetailRow {
    /// A line as the view gives it, if it has words.
    fn read(value: &serde_json::Value) -> Option<DetailRow> {
        let row: DetailRow = serde_json::from_value(value.clone()).ok()?;
        (!row.text.trim().is_empty()).then_some(row)
    }
}

impl SeatDetail {
    /// A detail as the view gives it, if it is of a kind this client knows and whole.
    fn read(detail: &serde_json::Value) -> Option<SeatDetail> {
        let label = detail["label"].as_str()?.trim();
        if label.is_empty() {
            return None;
        }
        match detail["kind"].as_str()? {
            "seat" => Some(SeatDetail::Seat {
                label: label.to_string(),
                seat: u32::try_from(detail["seat"].as_u64()?).ok()?,
            }),
            "pieces" => {
                let pieces: Vec<DetailPieces> = detail["pieces"]
                    .as_array()?
                    .iter()
                    .filter_map(DetailPieces::read)
                    .collect();
                (!pieces.is_empty()).then(|| SeatDetail::Pieces {
                    label: label.to_string(),
                    pieces,
                })
            }
            "rows" => {
                let rows: Vec<DetailRow> = detail["rows"]
                    .as_array()?
                    .iter()
                    .filter_map(DetailRow::read)
                    .collect();
                (!rows.is_empty()).then(|| SeatDetail::Rows {
                    label: label.to_string(),
                    rows,
                })
            }
            _ => None,
        }
    }
}

/// The items of a list that name themselves by `id`, each with the whole of it.
fn named(list: &serde_json::Value) -> Vec<(&str, &serde_json::Value)> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| Some((item["id"].as_str().filter(|id| !id.is_empty())?, item)))
        .collect()
}

/// A place on a seat's slab, as the view says (`Position::view_sockets`): its words, whether it
/// is done, the tablet lying in it, and the choices (actions' values) a click on it may make:
/// whichever of them the turn offers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Socket {
    pub words: String,
    pub done: bool,
    pub tablet: Option<Tablet>,
    pub choices: Vec<String>,
}

/// A tablet, as the view says: its title, its words, and the color word whose paint its rim
/// is (empty for nobody's); and the piece that lies on it, where one does.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Tablet {
    pub title: String,
    pub words: String,
    pub color: String,
    pub on: Option<PieceOnBoard>,
}

impl Tablet {
    /// A tablet of the view, if this is one: it has a title or words.
    fn read(value: &serde_json::Value) -> Option<Tablet> {
        let text = |key: &str| value[key].as_str().unwrap_or_default().to_string();
        let tablet = Tablet {
            title: text("title"),
            words: text("words"),
            color: text("color"),
            on: PieceOnBoard::deserialize(&value["on"]).ok(),
        };
        (!tablet.title.is_empty() || !tablet.words.is_empty()).then_some(tablet)
    }
}

impl Position {
    /// How many the seat of color word `seat` has in its pool `pool`; 0 when it has none.
    pub fn count(&self, seat: &str, pool: &str) -> u32 {
        self.reserves
            .get(seat)
            .and_then(|r| r.get(pool))
            .and_then(serde_json::Value::as_u64)
            .map_or(0, |n| n.min(u32::MAX as u64) as u32)
    }

    /// Seat `seat`'s counter `id` in the view, if it has one (Fendo's pieces left in stock).
    pub fn view_counter(&self, seat: u32, id: &str) -> Option<u32> {
        self.ext["view"]["seats"][seat.to_string()]["counters"]
            .as_array()?
            .iter()
            .find(|c| c["id"] == id)?["value"]
            .as_u64()
            .map(|n| n.min(u32::MAX as u64) as u32)
    }

    /// Seat `seat`'s counter `id` in the view as it is shown: its label and its number, which
    /// may be below nothing (a score).
    pub fn view_count<'a>(&'a self, seat: u32, id: &'a str) -> Option<(&'a str, i64)> {
        let counter = self.ext["view"]["seats"][seat.to_string()]["counters"]
            .as_array()?
            .iter()
            .find(|c| c["id"] == id)?;
        Some((
            counter["label"].as_str().unwrap_or(id),
            counter["value"].as_i64()?,
        ))
    }

    /// Seat `seat`'s details in the view (API 1.38, Bingle's ADR 0172), in the view's order: what
    /// a game says of a seat that is not a number. A detail describes itself by its kind, and
    /// one of a kind this client does not know is left out whole, so a new kind breaks nothing.
    pub fn view_details(&self, seat: u32) -> Vec<SeatDetail> {
        self.ext["view"]["seats"][seat.to_string()]["details"]
            .as_array()
            .map(|details| details.iter().filter_map(SeatDetail::read).collect())
            .unwrap_or_default()
    }

    /// The pieces of seat `seat`'s detail `id` in the view, if it is of kind `pieces` (API
    /// 1.49): each kind in its color, with how many. None where it has none, or is missing.
    pub fn view_detail_pieces(&self, seat: u32, id: &str) -> Vec<DetailPieces> {
        self.ext["view"]["seats"][seat.to_string()]["details"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["id"] == id && d["kind"] == "pieces")
            .flat_map(|d| d["pieces"].as_array().cloned().unwrap_or_default())
            .filter_map(|p| DetailPieces::read(&p))
            .collect()
    }

    /// What the view holds at a path (`ext.view.a.0.b` for `a.0.b`: a number is a place in a
    /// list), null where it holds nothing.
    pub fn view_at(&self, path: &str) -> &serde_json::Value {
        path.split('.').fold(&self.ext["view"], |at, name| {
            match (at, name.parse::<usize>()) {
                (serde_json::Value::Array(all), Ok(i)) => {
                    all.get(i).unwrap_or(&serde_json::Value::Null)
                }
                _ => &at[name],
            }
        })
    }

    /// A number the view gives something by name, in a map of its own (`ext.view.<map>`): what
    /// a choice costs now, by its value.
    pub fn view_number(&self, map: &str, key: &str) -> Option<i64> {
        self.ext["view"][map][key].as_i64()
    }

    /// The numbers the view lists under a name in a map of its own (`ext.view.<map>.<key>`: what
    /// each step of a track costs), in its order; empty where it lists none.
    pub fn view_numbers(&self, map: &str, key: &str) -> Vec<i64> {
        self.ext["view"][map][key]
            .as_array()
            .map(|all| all.iter().filter_map(serde_json::Value::as_i64).collect())
            .unwrap_or_default()
    }

    /// All the view says of a piece in one of a seat's lists (`ext.view.seats.<seat>.<list>`), by its
    /// id.
    pub fn view_piece(&self, seat: u32, list: &str, piece: &str) -> Option<&serde_json::Value> {
        self.ext["view"]["seats"][seat.to_string()][list]
            .as_array()?
            .iter()
            .find(|e| e["id"] == piece)
    }

    /// What the view says of seat `seat`'s kind of piece `piece`, in a list of its own
    /// (`ext.view.seats.<seat>.<list>`, each entry by its `id`): its field `field`, in words (a
    /// number written out). None where it does not say.
    pub fn view_piece_fact(
        &self,
        seat: u32,
        list: &str,
        piece: &str,
        field: &str,
    ) -> Option<String> {
        match &self.view_piece(seat, list, piece)?[field] {
            serde_json::Value::String(words) if !words.trim().is_empty() => Some(words.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    /// What the view says the game's supply holds, where its pieces are not on the table to be
    /// counted (a bag they are drawn from): `ext.view.supply`, each kind's color word and how
    /// many, in the view's order.
    pub fn view_supply(&self) -> Vec<(&str, u32)> {
        self.ext["view"]["supply"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        let count = row["count"].as_u64()?.min(u32::MAX as u64) as u32;
                        Some((row["color"].as_str()?, count))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// How many of a kind of piece the view says the game's supply holds (`ext.view.supply`,
    /// by the row's `piece`): none where it does not say.
    pub fn view_supply_of(&self, piece: &str) -> u32 {
        self.ext["view"]["supply"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["piece"].as_str() == Some(piece)))
            .and_then(|row| row["count"].as_u64())
            .map_or(0, |n| n.min(u32::MAX as u64) as u32)
    }

    /// What the view calls a choice that has no label of its own in the game's definition (a
    /// team to pick, by its members' names), by the choice's value.
    pub fn choice_words(&self, value: &str) -> Option<&str> {
        self.ext["view"]["labels"][value]
            .as_str()
            .filter(|words| !words.trim().is_empty())
    }

    /// The most seat `seat`'s counter `id` in the view may reach, if it says (the rings a win
    /// wants removed).
    pub fn view_counter_max(&self, seat: u32, id: &str) -> Option<u32> {
        self.ext["view"]["seats"][seat.to_string()]["counters"]
            .as_array()?
            .iter()
            .find(|c| c["id"] == id)?["max"]
            .as_u64()
            .map(|n| n.min(u32::MAX as u64) as u32)
    }

    /// What the view says of seat `seat`'s counter `id`, in words, if it says (what it is made
    /// of): for a card of words, never for the counter's figure.
    pub fn view_counter_note(&self, seat: u32, id: &str) -> Option<&str> {
        self.ext["view"]["seats"][seat.to_string()]["counters"]
            .as_array()?
            .iter()
            .find(|c| c["id"] == id)?["note"]
            .as_str()
            .map(str::trim)
            .filter(|note| !note.is_empty())
    }

    /// The label of seat `seat`'s detail `id` in the view, if it has one ("Pool").
    pub fn view_detail_label(&self, seat: u32, id: &str) -> Option<&str> {
        self.ext["view"]["seats"][seat.to_string()]["details"]
            .as_array()?
            .iter()
            .find(|d| d["id"] == id)?["label"]
            .as_str()
    }

    /// What the view says the seat on impulse is asked to choose, in words ("Choose a Court."):
    /// its `impulse`, else its `prompt` (the same, with the seat's name), as Bingle's page shows
    /// it. Any game whose rules are written in Go may say; others do not.
    pub fn impulse_words(&self) -> Option<&str> {
        let view = &self.ext["view"];
        ["impulse", "prompt"]
            .into_iter()
            .filter_map(|key| view[key].as_str())
            .map(str::trim)
            .find(|words| !words.is_empty())
    }

    /// The positions the view tints, each with the key of the game's legend it is tinted by
    /// (Courtfall's terrain).
    pub fn tints(&self) -> BTreeMap<String, String> {
        self.ext["view"]["tints"]
            .as_object()
            .map(|tints| {
                tints
                    .iter()
                    .filter_map(|(at, key)| Some((at.clone(), key.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The key of the game's legend that position `at` is tinted by: the view's, or, for a game
    /// with no view, the one its declared rules tint it by.
    pub fn tint_at(&self, at: &str) -> Option<&str> {
        let tints = match &self.ext["view"] {
            serde_json::Value::Null => &self.ext["tints"],
            view => &view["tints"],
        };
        tints[at].as_str()
    }

    /// The badges the view marks positions with, each position's in the view's order: keys of
    /// the game's legend (a structure the rules put there, and whose it is). A position it
    /// marks with none is left out.
    pub fn badges(&self) -> BTreeMap<String, Vec<String>> {
        self.ext["view"]["badges"]
            .as_object()
            .map(|badges| {
                badges
                    .iter()
                    .map(|(at, keys)| {
                        let keys: Vec<String> = keys
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|key| Some(key.as_str()?.to_string()))
                            .collect();
                        (at.clone(), keys)
                    })
                    .filter(|(_, keys)| !keys.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A count the view keeps of each of several things, by its name in the view (a draft's
    /// tiles left, by kind); empty when it has none.
    pub fn view_counts(&self, name: &str) -> BTreeMap<String, u32> {
        self.ext["view"][name]
            .as_object()
            .map(|counts| {
                counts
                    .iter()
                    .filter_map(|(kind, n)| {
                        Some((kind.clone(), n.as_u64()?.min(u32::MAX as u64) as u32))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Each zone's cards, bottom first, by the zone's name: the position's own (a declared
    /// game's), else the view's table of them (a game whose rules are written in Go), where a
    /// zone of which nothing may be seen gives only its count, as that many cards face down.
    pub fn card_zones(&self) -> BTreeMap<String, Vec<CardOnTable>> {
        if !self.cards.zones.is_empty() {
            return self
                .cards
                .zones
                .iter()
                .map(|(zone, z)| (zone.clone(), z.cards.clone()))
                .collect();
        }
        let Some(table) = self.ext["view"]["table"].as_array() else {
            return BTreeMap::new();
        };
        table
            .iter()
            .filter_map(|z| {
                let id = z["id"].as_str()?;
                let name = match z["owner"].as_u64().filter(|o| *o > 0) {
                    Some(owner) => format!("{id}:{owner}"),
                    None => id.to_string(),
                };
                let cards: Vec<CardOnTable> = match z["cards"].as_array() {
                    Some(cards) => cards
                        .iter()
                        .map(|c| serde_json::from_value(c.clone()).unwrap_or_default())
                        .collect(),
                    None => {
                        let count = z["count"].as_u64().unwrap_or(0).min(1000) as usize;
                        vec![CardOnTable::default(); count]
                    }
                };
                Some((name, cards))
            })
            .collect()
    }

    /// What the view's table says of each card of a zone, by the zone's name as
    /// [`Position::card_zones`] has it: who played it, for a trick (a seat's label, and a
    /// mark when it took the trick).
    pub fn card_captions(&self) -> BTreeMap<String, Vec<String>> {
        let Some(table) = self.ext["view"]["table"].as_array() else {
            return BTreeMap::new();
        };
        table
            .iter()
            .filter_map(|z| {
                let id = z["id"].as_str()?;
                let name = match z["owner"].as_u64().filter(|o| *o > 0) {
                    Some(owner) => format!("{id}:{owner}"),
                    None => id.to_string(),
                };
                let captions = z["captions"].as_array()?;
                Some((
                    name,
                    captions
                        .iter()
                        .map(|c| c.as_str().unwrap_or_default().to_string())
                        .collect(),
                ))
            })
            .collect()
    }

    /// The zones of the view's table that say where their cards were last played together
    /// (`from`, API 1.45, Bingle's ADR 0182): a finished trick, with the seat that took it.
    pub fn finished_tricks(&self) -> Vec<FinishedTrick> {
        let Some(table) = self.ext["view"]["table"].as_array() else {
            return Vec::new();
        };
        table
            .iter()
            .filter_map(|z| {
                let zone = z["id"].as_str()?.to_string();
                let from = z["from"].as_str().filter(|f| !f.is_empty())?.to_string();
                let cards: Vec<CardOnTable> = z["cards"]
                    .as_array()?
                    .iter()
                    .map(|c| serde_json::from_value(c.clone()).unwrap_or_default())
                    .collect();
                let captions = z["captions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| c.as_str().unwrap_or_default().to_string())
                    .collect();
                Some(FinishedTrick {
                    zone,
                    from,
                    taken_by: z["taken_by"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32,
                    cards,
                    captions,
                })
            })
            .filter(|t| !t.cards.is_empty())
            .collect()
    }

    /// The seats in an order the view lists under a name of its own, in a map of them
    /// (`ext.view.<map>.<key>`: the order the seats would play in after a choice, by the
    /// choice's value), as their numbers; empty when it has none.
    pub fn view_seats(&self, map: &str, key: &str) -> Vec<u32> {
        self.ext["view"][map][key]
            .as_array()
            .map(|all| {
                all.iter()
                    .filter_map(|n| u32::try_from(n.as_u64()?).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The numbers the view lists of seat `seat` under a name of its own
    /// (`ext.view.seats.<seat>.<list>`: what each thing the seat holds is worth), in the
    /// view's order; empty where it lists none, as of a seat whose own they are not this
    /// client's to know.
    pub fn view_seat_numbers(&self, seat: u32, list: &str) -> Vec<i64> {
        self.ext["view"]["seats"][seat.to_string()][list]
            .as_array()
            .map(|all| all.iter().filter_map(serde_json::Value::as_i64).collect())
            .unwrap_or_default()
    }

    /// A word the view says of a seat under a name of its own (`ext.view.seats.<seat>.<name>`).
    pub fn view_seat_word(&self, seat: u32, name: &str) -> Option<&str> {
        self.ext["view"]["seats"][seat.to_string()][name].as_str()
    }

    /// The items of a list the view keeps of a seat (`ext.view.seats.<seat>.<list>`), in its
    /// order: each an object that names itself by `id`, and the whole of it. One that does not
    /// is left out.
    pub fn view_seat_items(&self, seat: u32, list: &str) -> Vec<(&str, &serde_json::Value)> {
        named(&self.ext["view"]["seats"][seat.to_string()][list])
    }

    /// The same of a list of the view's own, by the path to it (`ext.view.a.b` for `a.b`).
    pub fn view_items(&self, path: &str) -> Vec<(&str, &serde_json::Value)> {
        named(
            path.split('.')
                .fold(&self.ext["view"], |at, name| &at[name]),
        )
    }

    /// Seat `seat`'s places the view lists under a name of its own
    /// (`ext.view.seats.<seat>.<list>`), in its order: each one's words, whether it is done,
    /// the tablet lying in it, and the choices it stands for. Empty where it lists none.
    pub fn view_sockets(&self, seat: u32, list: &str) -> Vec<Socket> {
        self.ext["view"]["seats"][seat.to_string()][list]
            .as_array()
            .map(|all| {
                all.iter()
                    .map(|place| Socket {
                        words: place["words"].as_str().unwrap_or_default().to_string(),
                        done: place["done"].as_bool().unwrap_or(false),
                        tablet: Tablet::read(&place["tablet"]),
                        choices: place["choices"]
                            .as_array()
                            .map(|all| {
                                all.iter()
                                    .filter_map(|c| Some(c.as_str()?.to_string()))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The tablets the view keeps in a map of its own (`ext.view.<map>`), by the value of the
    /// choice each is chosen with. Empty where it has none.
    pub fn view_tablets(&self, map: &str) -> BTreeMap<String, Tablet> {
        self.ext["view"][map]
            .as_object()
            .map(|all| {
                all.iter()
                    .filter_map(|(key, tablet)| Some((key.clone(), Tablet::read(tablet)?)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A list of words the view keeps by its name (a patience's suits, each foundation's in
    /// turn); empty when it has none.
    pub fn view_words(&self, name: &str) -> Vec<&str> {
        self.ext["view"][name]
            .as_array()
            .map(|all| all.iter().filter_map(serde_json::Value::as_str).collect())
            .unwrap_or_default()
    }

    /// The choices the view says are drawn on the table rather than as buttons, as the start of
    /// their values (a patience's `from-` and `to-`, and its stock's `draw`).
    pub fn panel_actions(&self) -> Vec<&str> {
        self.view_words("panel_actions")
    }

    /// The walls the view says stand between neighbouring positions (Fendo's fences), each by
    /// its two positions.
    pub fn walls(&self) -> Vec<(String, String)> {
        self.ext["view"]["walls"]
            .as_array()
            .map(|walls| {
                walls
                    .iter()
                    .filter_map(|w| Some((w[0].as_str()?.to_string(), w[1].as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct PieceOnBoard {
    /// The piece's type.
    pub piece: String,
    /// The color word of the seat it belongs to.
    pub color: String,
}

/// A message on `GET /ws/{code}`, of the kinds the client acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The first message: the selections played when the socket subscribed.
    Joined { move_seq: u64 },
    /// One selection was played, the `seq`th of the game; the game now stands as `state`
    /// says, whose `move_seq` and `ply` are the moves played (a move of several selections
    /// is several of these, the count rising with the last).
    Move {
        seq: u64,
        state: GameState,
        /// Who played it, when the server says, and the impulse it is part of (`pace.rs`).
        by: Option<u32>,
        impulse: u64,
        /// The server played it for the seat (a timeout, Auto-Play): not the player's own doing.
        made_for: bool,
        /// What the selection did, as the server says: what a look's moments are played by.
        played: Played,
    },
    /// Something other than a move changed the game (a seat taken, an undo, a resignation).
    /// `seats` are who sits where now; they never say which is this client's.
    State {
        reason: String,
        state: GameState,
        seats: Vec<GameSeat>,
        /// As in [`Game`]: it waits for its host's start, and the host's seat.
        lobby: bool,
        host_seat: Option<u32>,
    },
    /// Somebody said something in the game's chat (`chat.rs`).
    Chat(ChatLine),
    /// A kind this client skips (connections, voice, and any added later).
    Other(String),
}

/// One line of a chat: a game's (`GET /api/games/{code}/chat`), or the global one's, which says
/// no seat. The name and the text are other people's words: shown through `chat::clean`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ChatLine {
    pub id: u64,
    /// The seat it was said from; 0 for a spectator.
    #[serde(default)]
    pub seat: u32,
    pub name: String,
    pub text: String,
    /// The account that said it.
    #[serde(default)]
    pub handle: String,
    /// A guest said it.
    #[serde(default)]
    pub guest: bool,
    /// The server wrote it (a badge earned).
    #[serde(default)]
    pub server: bool,
}

/// What a move did, as the game narrated it (`GET /api/games/{code}/history`, which Bingle's
/// schema does not list). A server's words: shown through `chat::clean`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct HistoryEntry {
    pub ply: u64,
    #[serde(default)]
    pub lines: Vec<String>,
}

/// `POST /api/games/{code}/chat`'s body.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatRequest {
    pub player_name: String,
    pub text: String,
}

impl Event {
    /// A `move` event, from its `data`: as the socket sends it, and as `arrange` lists it.
    pub fn of_move(data: serde_json::Value) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct MoveData {
            seq: u64,
            #[serde(flatten)]
            state: GameState,
        }
        // The impulse the selection is part of, and whether it ended it: the game has then
        // played that many, else one fewer (Bingle's ADR 0114).
        let part_of = data["ply"].as_u64();
        let ended = data["ends_impulse"].as_bool().unwrap_or(false);
        let by = data["seat"].as_u64().and_then(|s| u32::try_from(s).ok());
        let made_for =
            data["auto"].as_bool().unwrap_or(false) || data["auto_play"].as_bool().unwrap_or(false);
        let did = Played::of(&data);
        let d: MoveData = serde_json::from_value(data)?;
        // A move event says where the game stands after it, but not how many moves have been
        // played, as a state read does: its `seq` counts selections, of which a move may be
        // several.
        let mut state = d.state;
        let played = match part_of {
            Some(ply) if ended => ply,
            Some(ply) => ply.saturating_sub(1),
            // A server that does not say: every move one selection.
            None => d.seq,
        };
        state.move_seq = played;
        state.ply = played;
        Ok(Event::Move {
            seq: d.seq,
            state,
            by,
            impulse: part_of.unwrap_or(d.seq),
            made_for,
            played: did,
        })
    }

    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Envelope {
            #[serde(rename = "type")]
            kind: String,
            #[serde(default)]
            data: serde_json::Value,
        }
        #[derive(Deserialize)]
        struct JoinedData {
            move_seq: u64,
        }
        #[derive(Deserialize)]
        struct StateData {
            reason: String,
            #[serde(default, deserialize_with = "null_as_default")]
            seats: Vec<GameSeat>,
            #[serde(default)]
            lobby: bool,
            #[serde(default)]
            host_seat: Option<u32>,
            #[serde(flatten)]
            state: GameState,
        }
        let env: Envelope = serde_json::from_str(text)?;
        Ok(match env.kind.as_str() {
            "joined" => Event::Joined {
                move_seq: serde_json::from_value::<JoinedData>(env.data)?.move_seq,
            },
            "chat" => Event::Chat(serde_json::from_value(env.data)?),
            "move" => Event::of_move(env.data)?,
            "state" => {
                let d: StateData = serde_json::from_value(env.data)?;
                Event::State {
                    reason: d.reason,
                    state: d.state,
                    seats: d.seats,
                    lobby: d.lobby,
                    host_seat: d.host_seat,
                }
            }
            other => Event::Other(other.to_string()),
        })
    }
}

/// What a selection did, as a `move` event says (Bingle's `docs/api.md`): the action it is, by
/// the game's id for it, the kind of piece it moves and whose, and where from and to. Each is
/// empty when the event does not say: an action that names no piece (a battle's Devour), a
/// placement, which comes from nowhere.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Played {
    pub action: String,
    pub piece: String,
    pub color: String,
    pub from: String,
    pub to: String,
    /// The positions a jump went through, and the one aimed at, as the event says (`moves.rs`).
    pub path: Vec<String>,
    pub aim: String,
    /// The move answered a reaction of its seat (API 1.46).
    pub reaction: bool,
    /// The server's notation of the selection.
    pub notation: String,
    /// Who played it, and the move (impulse) it is part of, as the event says beside it: put
    /// here by the table (`Table::apply`), which keeps them together.
    pub seat: Option<u32>,
    pub impulse: u64,
    /// The server made it for its seat (a reaction declined, Auto-Play).
    pub made_for: bool,
}

impl Played {
    fn of(data: &serde_json::Value) -> Played {
        let text = |key: &str| data[key].as_str().unwrap_or_default().to_string();
        Played {
            action: text("action"),
            piece: text("piece"),
            color: text("color"),
            from: text("from"),
            to: text("to"),
            path: crate::moves::texts(&data["path"]),
            aim: text("aim"),
            reaction: data["reaction"].as_bool().unwrap_or(false),
            notation: text("notation"),
            ..Default::default()
        }
    }
}

/// The body of every error answer.
#[derive(Debug, Clone, Deserialize)]
pub struct ErrorBody {
    pub error: String,
}

fn null_as_default<'de, D, T>(de: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(de)?.unwrap_or_default())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.trim().split('.');
        let mut next = || parts.next()?.parse::<u32>().ok();
        let v = Version {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        parts.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Whether a server's API can be used by this client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compatibility {
    Compatible,
    /// The server is older: an earlier major version, or the same major without the additions this
    /// client uses. `None` when it reports no API version at all.
    ServerTooOld(Option<String>),
    /// The server's API has moved on to a major version this client does not know.
    ClientTooOld(String),
    /// What it reports is not a version.
    Unreadable(String),
}

/// Same major, and at least the minor this client was built for (it may use what that minor
/// added). A newer minor or patch only adds what a tolerant client can ignore.
pub fn compatibility(server: Option<&str>) -> Compatibility {
    let Some(reported) = server else {
        return Compatibility::ServerTooOld(None);
    };
    let Some(v) = Version::parse(reported) else {
        return Compatibility::Unreadable(reported.to_string());
    };
    if v.major > API_VERSION.major {
        Compatibility::ClientTooOld(reported.to_string())
    } else if (v.major, v.minor) < (API_VERSION.major, API_VERSION.minor) {
        Compatibility::ServerTooOld(Some(reported.to_string()))
    } else {
        Compatibility::Compatible
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;
    use serde_json::{Map, Value, json};

    #[test]
    fn versions_parse_strictly() {
        assert_eq!(
            Version::parse("1.2.3"),
            Some(Version {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert_eq!(Version::parse("1.2"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
        assert_eq!(Version::parse("v1.2.3"), None);
    }

    #[test]
    fn a_view_says_in_words_what_the_seat_on_impulse_is_asked() {
        let read = |json: &str| serde_json::from_str::<Position>(json).unwrap();
        let both = read(
            r#"{"cells":{},"ext":{"view":{"prompt":"Dark: Choose a Court.","impulse":"Choose a Court."}}}"#,
        );
        assert_eq!(both.impulse_words(), Some("Choose a Court."));
        let prompt =
            read(r#"{"cells":{},"ext":{"view":{"prompt":"Dark: Choose a Court.","impulse":" "}}}"#);
        assert_eq!(prompt.impulse_words(), Some("Dark: Choose a Court."));
        assert_eq!(read(r#"{"cells":{}}"#).impulse_words(), None);
        assert_eq!(
            read(r#"{"cells":{},"ext":{"view":{"impulse":3}}}"#).impulse_words(),
            None
        );
    }

    #[test]
    fn a_view_says_which_positions_it_tints_and_counts_what_is_left() {
        let position: Position = serde_json::from_str(r#"{"cells":{}}"#).unwrap();
        assert!(position.tints().is_empty());
        assert!(position.view_counts("tiles_left").is_empty());
        let position: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"tints":{"d4":"eye","c3":"green","x":1},
            "tiles_left":{"green":3,"blue":0,"red":"many"}}}}"#,
        )
        .unwrap();
        let tints = position.tints();
        assert_eq!(tints.len(), 2);
        assert_eq!(tints["d4"], "eye");
        assert_eq!(tints["c3"], "green");
        let left = position.view_counts("tiles_left");
        assert_eq!(left.len(), 2);
        assert_eq!((left["green"], left["blue"]), (3, 0));
    }

    #[test]
    fn a_view_says_which_positions_it_marks_with_badges() {
        let position: Position = serde_json::from_str(r#"{"cells":{}}"#).unwrap();
        assert!(position.badges().is_empty());
        let position: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"badges":{"d4":["tower-red","burnt"],"c3":[],
            "b2":"tower-red","a1":["flag",7]}}}}"#,
        )
        .unwrap();
        let badges = position.badges();
        // Each position's in the view's order; one with none, or with no list, is left out.
        assert_eq!(badges.len(), 2);
        assert_eq!(badges["d4"], ["tower-red", "burnt"]);
        assert_eq!(badges["a1"], ["flag"]);
    }

    #[test]
    fn a_view_says_each_seats_counters_and_the_walls_between_positions() {
        let position: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"walls":[["d3","e3"],["a1"]],
            "seats":{"1":{"counters":[{"id":"territory","value":0},{"id":"stock","value":6}]},
            "2":{"counters":[{"id":"stock","value":5}]}}}}}"#,
        )
        .unwrap();
        assert_eq!(position.view_counter(1, "stock"), Some(6));
        assert_eq!(position.view_counter(2, "stock"), Some(5));
        assert_eq!(position.view_counter(3, "stock"), None);
        assert_eq!(position.view_counter(2, "territory"), None);
        assert_eq!(position.walls(), [("d3".to_string(), "e3".to_string())]);
        assert!(Position::default().walls().is_empty());
    }

    #[test]
    fn a_view_says_what_choices_cost_and_what_each_seats_pieces_are() {
        let position: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"prices":{"call-imp":2,"pass":0},
            "seats":{"1":{"beasts":[{"id":"imp","strength":1,"speed":"fast","note":""},
            {"id":"ogre","strength":"twice its age"}]}}}}}"#,
        )
        .unwrap();
        assert_eq!(position.view_number("prices", "call-imp"), Some(2));
        assert_eq!(position.view_number("prices", "pass"), Some(0));
        assert_eq!(position.view_number("prices", "hire"), None);
        assert_eq!(position.view_number("costs", "pass"), None);
        let fact = |seat, piece, field| position.view_piece_fact(seat, "beasts", piece, field);
        assert_eq!(fact(1, "imp", "strength").as_deref(), Some("1"));
        assert_eq!(fact(1, "imp", "speed").as_deref(), Some("fast"));
        assert_eq!(
            fact(1, "ogre", "strength").as_deref(),
            Some("twice its age")
        );
        // Empty words, a field or a piece it does not have, another seat's: nothing.
        assert_eq!(fact(1, "imp", "note"), None);
        assert_eq!(fact(1, "ogre", "speed"), None);
        assert_eq!(fact(1, "troll", "strength"), None);
        assert_eq!(fact(2, "imp", "strength"), None);
    }

    #[test]
    fn a_server_must_share_the_major_and_have_at_least_the_minor() {
        use Compatibility::*;
        assert_eq!(compatibility(Some("1.49.0")), Compatible);
        assert_eq!(compatibility(Some("1.49.2")), Compatible);
        assert_eq!(
            compatibility(Some("1.48.1")),
            ServerTooOld(Some("1.48.1".into())),
            "1.48 sends no seat's pieces or rows"
        );
        assert_eq!(
            compatibility(Some("1.45.2")),
            ServerTooOld(Some("1.45.2".into())),
            "1.45 does not say that a move answered a reaction"
        );
        assert_eq!(
            compatibility(Some("1.41.0")),
            ServerTooOld(Some("1.41.0".into())),
            "1.41 does not say which games are withdrawn"
        );
        assert_eq!(
            compatibility(Some("1.37.0")),
            ServerTooOld(Some("1.37.0".into())),
            "1.37 sends no seat's details"
        );
        assert_eq!(
            compatibility(Some("1.35.0")),
            ServerTooOld(Some("1.35.0".into())),
            "1.35 sends no signature for the client's own update"
        );
        assert_eq!(
            compatibility(Some("1.30.0")),
            ServerTooOld(Some("1.30.0".into())),
            "1.30 sends no sample position to draw a card's picture from"
        );
        assert_eq!(
            compatibility(Some("1.19.0")),
            ServerTooOld(Some("1.19.0".into())),
            "1.19 does not say what color a piece turned over becomes"
        );
        assert_eq!(
            compatibility(Some("1.18.0")),
            ServerTooOld(Some("1.18.0".into())),
            "1.18 does not say what a selection turns over"
        );
        assert_eq!(
            compatibility(Some("1.17.3")),
            ServerTooOld(Some("1.17.3".into())),
            "1.17 takes no sign-in code"
        );
        assert_eq!(
            compatibility(Some("1.16.3")),
            ServerTooOld(Some("1.16.3".into())),
            "1.16 offers no client a game's files"
        );
        assert_eq!(
            compatibility(Some("1.13.0")),
            ServerTooOld(Some("1.13.0".into())),
            "1.13 does not say which positions are on which of several boards"
        );
        assert_eq!(
            compatibility(Some("1.9.2")),
            ServerTooOld(Some("1.9.2".into())),
            "1.9 does not say what a selection captures"
        );
        assert_eq!(
            compatibility(Some("1.7.3")),
            ServerTooOld(Some("1.7.3".into())),
            "1.7 does not mark private games"
        );
        assert_eq!(
            compatibility(Some("1.0.9")),
            ServerTooOld(Some("1.0.9".into())),
            "1.0 has no bot matches"
        );
        assert_eq!(
            compatibility(Some("1.1.4")),
            ServerTooOld(Some("1.1.4".into())),
            "1.1 has no goals"
        );
        assert_eq!(
            compatibility(Some("1.3.2")),
            ServerTooOld(Some("1.3.2".into())),
            "1.3's schema has no lobby"
        );
        assert_eq!(
            compatibility(Some("1.4.1")),
            ServerTooOld(Some("1.4.1".into())),
            "1.4 has no sign-in for a client that is not a browser"
        );
        assert_eq!(
            compatibility(Some("1.5.0")),
            ServerTooOld(Some("1.5.0".into())),
            "1.5's schema has no calls"
        );
        assert_eq!(compatibility(Some("2.0.0")), ClientTooOld("2.0.0".into()));
        assert_eq!(
            compatibility(Some("0.9.0")),
            ServerTooOld(Some("0.9.0".into()))
        );
        assert_eq!(compatibility(None), ServerTooOld(None));
        assert_eq!(compatibility(Some("soon")), Unreadable("soon".into()));
    }

    #[test]
    fn unknown_fields_and_nulls_are_tolerated() {
        let games: OpenGames = serde_json::from_value(json!({
            "games": [{
                "room_code": "N5WUVW", "game_def_id": "hex-7", "name": "Hex (7×7)",
                "status": "active", "seats": 2, "open_seats": 0, "players": null,
                "impulse_seat": null, "move_seq": 0, "something_new": {"a": 1}
            }]
        }))
        .unwrap();
        assert_eq!(games.games[0].players, vec![]);
        assert_eq!(games.games[0].impulse_seat, None);
        let none: OpenGames = serde_json::from_value(json!({"games": null})).unwrap();
        assert!(none.games.is_empty());
    }

    // --- Against the published schema ---

    #[test]
    fn events_are_read_by_their_type_and_unknown_ones_skipped() {
        let joined = Event::parse(r#"{"type":"joined","data":{"role":"spectator","status":"active","connected":null,"move_seq":4}}"#).unwrap();
        assert_eq!(joined, Event::Joined { move_seq: 4 });
        let mv = Event::parse(
            r#"{"type":"move","data":{"seq":5,"seat":1,"color":"red","from":"","to":"c3","captured":null,
            "impulse_seat":2,"game_ended":false,"winner_seat":null,"status":"active","board_state":{},"ply":5,
            "ends_impulse":true,
            "state":{"v":2,"cells":{"c3":[{"piece":"stone","color":"red"}]},"ply":5}}}"#,
        )
        .unwrap();
        let Event::Move {
            seq,
            state,
            by,
            made_for,
            played,
            ..
        } = mv
        else {
            panic!("{mv:?}")
        };
        assert_eq!(seq, 5);
        assert_eq!(
            played,
            Played {
                color: "red".into(),
                to: "c3".into(),
                ..Default::default()
            },
            "a placement: where to, and whose; no action or piece said"
        );
        assert_eq!(by, Some(1), "played by seat 1");
        assert!(!made_for);
        assert_eq!(
            state.move_seq, 5,
            "the moves played, as a state read counts them"
        );
        // A move of several selections: its first is the seventh selection of the game and
        // part of the sixth move, which is not played until its last.
        let part = |seq: u64, ends: &str| {
            let text = format!(
                r#"{{"type":"move","data":{{"seq":{seq},"status":"active","ply":6{ends},
                "state":{{"cells":{{}}}}}}}}"#
            );
            match Event::parse(&text).unwrap() {
                Event::Move {
                    seq,
                    state,
                    impulse,
                    ..
                } => {
                    assert_eq!(impulse, 6, "part of the sixth move");
                    (seq, state.move_seq, state.ply)
                }
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(part(7, ""), (7, 5, 5));
        assert_eq!(part(8, r#","ends_impulse":true"#), (8, 6, 6));
        // A server that does not say which move a selection is part of: one each.
        let Event::Move { state: unsaid, .. } =
            Event::parse(r#"{"type":"move","data":{"seq":3,"status":"active"}}"#).unwrap()
        else {
            panic!()
        };
        assert_eq!(unsaid.move_seq, 3);
        assert_eq!(state.impulse_seat, Some(2));
        assert_eq!(state.state.cells["c3"][0].color, "red");
        let seated = Event::parse(
            r#"{"type":"state","data":{"reason":"seat","status":"waiting","impulse_seat":null,
            "move_seq":0,"ply":0,"winner_seat":null,"board_state":"","state":null,"draw_offer_seat":null,
            "lobby":true,"host_seat":2,"seats":[{"seat":2,"color":"blue","name":"Ana"}]}}"#,
        )
        .unwrap();
        let Event::State {
            lobby,
            host_seat,
            seats,
            ..
        } = seated
        else {
            panic!("{seated:?}")
        };
        assert!(lobby);
        assert_eq!(host_seat, Some(2));
        assert_eq!(seats[0].name, "Ana");
        assert_eq!(
            Event::parse(r#"{"type":"voice","data":{"seat":1}}"#).unwrap(),
            Event::Other("voice".into())
        );
        assert!(Event::parse("not json").is_err());
    }

    const SCHEMA: &str = include_str!("../../schema/bingle-api-1.49.0.schema.json");

    fn schema() -> Value {
        serde_json::from_str(SCHEMA).expect("the schema is JSON")
    }

    /// A value that satisfies `node`: with `full`, every property the schema lists is present and
    /// not null where it may be something else; without, only the required ones, and null wherever
    /// null is allowed. A type that reads both is one whose required and optional fields, and
    /// their types, agree with the schema.
    fn instance(root: &Value, node: &Value, full: bool, depth: usize) -> Value {
        assert!(depth < 20, "the schema nests too deep to follow");
        if let Some(r) = node.get("$ref").and_then(Value::as_str) {
            let name = r.strip_prefix("#/$defs/").expect("a local $ref");
            return instance(root, &root["$defs"][name], full, depth + 1);
        }
        for key in ["allOf", "anyOf", "oneOf"] {
            if let Some(options) = node.get(key).and_then(Value::as_array) {
                let pick = options
                    .iter()
                    .find(|o| o.get("type") != Some(&json!("null")))
                    .unwrap_or(&options[0]);
                return instance(root, pick, full, depth + 1);
            }
        }
        if let Some(c) = node.get("const") {
            return c.clone();
        }
        let types: Vec<&str> = match node.get("type") {
            Some(Value::String(t)) => vec![t.as_str()],
            Some(Value::Array(ts)) => ts.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        if !full && types.contains(&"null") {
            return Value::Null;
        }
        match types.iter().find(|t| **t != "null").copied() {
            Some("string") => json!("x"),
            Some("integer") => json!(1),
            Some("number") => json!(1.5),
            Some("boolean") => json!(true),
            Some("array") => match node.get("items") {
                // A type that lists its own kind (a move's selections are moves) ends somewhere.
                Some(items) if full && depth < 10 => {
                    json!([instance(root, items, full, depth + 1)])
                }
                _ => json!([]),
            },
            Some("object") | None if node.get("properties").is_some() => {
                let required: Vec<&str> = node["required"]
                    .as_array()
                    .map(|r| r.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                let mut out = Map::new();
                for (name, prop) in node["properties"].as_object().unwrap() {
                    if full || required.contains(&name.as_str()) {
                        out.insert(name.clone(), instance(root, prop, full, depth + 1));
                    }
                }
                Value::Object(out)
            }
            Some("object") => json!({}),
            _ => Value::Null,
        }
    }

    fn response(root: &Value, endpoint: &str) -> Value {
        root["x-endpoints"]
            .get(endpoint)
            .unwrap_or_else(|| panic!("the schema has no {endpoint}"))["response"]
            .clone()
    }

    fn reads<T: DeserializeOwned>(endpoint: &str) {
        let root = schema();
        let node = response(&root, endpoint);
        for full in [false, true] {
            let value = instance(&root, &node, full, 0);
            if let Err(e) = serde_json::from_value::<T>(value.clone()) {
                panic!(
                    "{} cannot read {endpoint} ({}): {e}\n{value:#}",
                    std::any::type_name::<T>(),
                    if full {
                        "every field"
                    } else {
                        "required fields only"
                    },
                );
            }
        }
    }

    #[test]
    fn the_view_says_what_is_drawn_on_the_table_and_lists_words_by_name() {
        let read = |json: &str| -> Position { serde_json::from_str(json).unwrap() };
        let p = read(
            r#"{"cells":{},"ext":{"view":{"panel_actions":["from-","draw"],
            "suits":["hearts","spades",3]}}}"#,
        );
        assert_eq!(p.panel_actions(), ["from-", "draw"]);
        assert_eq!(p.view_words("suits"), ["hearts", "spades"], "words only");
        assert!(read(r#"{"cells":{}}"#).panel_actions().is_empty());
        assert!(p.view_words("prompt").is_empty());
    }

    #[test]
    fn the_view_lists_the_seats_in_an_order_it_names() {
        let read = |json: &str| -> Position { serde_json::from_str(json).unwrap() };
        let p = read(
            r#"{"cells":{},"ext":{"view":{"ways":{"left":[2,3,1],"right":[2,1,"x",3],
            "odd":7}}}}"#,
        );
        assert_eq!(p.view_seats("ways", "left"), [2, 3, 1]);
        assert_eq!(p.view_seats("ways", "right"), [2, 1, 3], "numbers only");
        assert!(p.view_seats("ways", "odd").is_empty());
        assert!(p.view_seats("ways", "absent").is_empty());
        assert!(p.view_seats("absent", "left").is_empty());
        assert!(
            read(r#"{"cells":{}}"#)
                .view_seats("ways", "left")
                .is_empty()
        );
    }

    #[test]
    fn the_view_lists_numbers_of_a_seat_only_where_it_says_them() {
        let p: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"seats":{
                "1":{"worth":[2,1,"x",3],"odd":7},
                "2":{"counters":[]}}}}}"#,
        )
        .unwrap();
        assert_eq!(p.view_seat_numbers(1, "worth"), [2, 1, 3], "numbers only");
        assert!(p.view_seat_numbers(1, "odd").is_empty());
        assert!(p.view_seat_numbers(2, "worth").is_empty(), "not told");
        assert!(p.view_seat_numbers(3, "worth").is_empty());
        assert!(read_empty().view_seat_numbers(1, "worth").is_empty());
    }

    fn read_empty() -> Position {
        serde_json::from_str(r#"{"cells":{}}"#).unwrap()
    }

    #[test]
    fn a_card_game_reads_its_kinds_of_card_and_the_cards_where_they_lie() {
        let cards: Cards = serde_json::from_str(
            r##"{"suits":{"hearts":{"label":"Hearts","symbol":"♥","color":"#c00"}},
            "suit_order":["hearts"],"back":{},"zones":null,
            "types":[{"id":"hearts-A","suit":"hearts","rank":"A","label":"A","value":1}]}"##,
        )
        .unwrap();
        assert_eq!(cards.type_of("hearts-A").unwrap().rank, "A");
        assert_eq!(
            cards.type_of("hearts-A#1").unwrap().id,
            "hearts-A",
            "a second deck's copy"
        );
        assert!(cards.type_of("spades-A").is_none());
        assert!(cards.zones.is_empty());
        let p: Position = serde_json::from_str(
            r#"{"cells":{},"cards":{"zones":{"t1":{"cards":[{},{"id":"hearts-A","up":true}]},
            "f1":{}}}}"#,
        )
        .unwrap();
        assert_eq!(
            p.card_zones()["t1"],
            p.cards.zones["t1"].cards,
            "the position's own"
        );
        let t1 = &p.cards.zones["t1"].cards;
        assert!(!t1[0].shown() && t1[1].shown());
        assert!(p.cards.zones["f1"].cards.is_empty());
        assert!(
            !CardOnTable {
                id: "x".into(),
                up: false
            }
            .shown(),
            "face down"
        );

        // A game whose rules are written in Go: the view's table, a hidden zone by its count.
        let p: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"table":[
            {"id":"ball1","count":3,"cards":[{},{},{"id":"spades-7","up":true}]},
            {"id":"stock","count":2},{"id":"hand","owner":2,"count":1,"cards":[{}]},
            {"count":4}]}}}"#,
        )
        .unwrap();
        let zones = p.card_zones();
        assert_eq!(zones.len(), 3, "one with no id is left out");
        assert!(zones["ball1"][2].shown() && !zones["ball1"][0].shown());
        assert_eq!(zones["stock"], vec![CardOnTable::default(); 2]);
        assert_eq!(zones["hand:2"].len(), 1, "a seat's own zone, by its owner");
        assert!(read_empty().card_zones().is_empty());
    }

    /// `scripts/release-json.sh` reads the version out of this file's text, for a release's
    /// `release.json`: this holds the text to the form it reads.
    #[test]
    fn the_release_script_can_read_the_api_version() {
        let source = include_str!("api.rs").replace("\r\n", "\n");
        let start = source
            .find("\npub const API_VERSION: Version = Version {\n")
            .expect("the constant starts a line");
        let block = &source[start..];
        let block = &block[..block.find("\n};\n").expect("and its end another")];
        let read: Vec<u32> = block
            .lines()
            .filter_map(|line| {
                let (name, number) = line.strip_prefix("    ")?.split_once(": ")?;
                ["major", "minor", "patch"]
                    .contains(&name)
                    .then(|| number.strip_suffix(',')?.parse().ok())?
            })
            .collect();
        assert_eq!(
            read,
            [API_VERSION.major, API_VERSION.minor, API_VERSION.patch]
        );
    }

    /// What a move event says of where it went, and that it answered a reaction (API 1.46), is
    /// read as a listed move says it.
    #[test]
    fn a_move_event_says_its_squares_and_whether_it_answered_a_reaction() {
        let text = r#"{"type":"move","data":{"seq":9,"status":"active","ply":5,"seat":3,
            "ends_impulse":true,"from":"a1","to":"c3","path":["b2","c3"],"aim":"d4",
            "reaction":true,"auto":true,"state":{"cells":{}}}}"#;
        let Event::Move {
            by,
            made_for,
            played,
            ..
        } = Event::parse(text).unwrap()
        else {
            panic!("a move");
        };
        assert_eq!(by, Some(3));
        assert!(made_for, "declined for the seat");
        assert_eq!(played.path, ["b2", "c3"]);
        assert_eq!(played.aim, "d4");
        assert!(played.reaction);
        let plain = r#"{"type":"move","data":{"seq":1,"status":"active","state":{"cells":{}}}}"#;
        let Event::Move { played, .. } = Event::parse(plain).unwrap() else {
            panic!("a move");
        };
        assert!(!played.reaction && played.path.is_empty() && played.aim.is_empty());
    }

    #[test]
    fn the_schema_is_the_one_for_this_api_version() {
        assert_eq!(
            schema()["x-api-version"].as_str(),
            Some(API_VERSION.to_string().as_str())
        );
    }

    /// The fullest detail the schema allows is read; one of a kind the schema does not list yet
    /// is left out.
    #[test]
    fn a_seat_detail_as_the_schema_describes_it() {
        let root = schema();
        let node = root["$defs"]["SeatDetail"].clone();
        assert!(node.is_object(), "the schema has SeatDetail");
        let mut full = instance(&root, &node, true, 0);
        full["kind"] = "seat".into();
        full["label"] = "Across".into();
        full["seat"] = 3.into();
        let position: Position = serde_json::from_value(serde_json::json!({
            "ext": {"view": {"seats": {"1": {"details": [full, {"id": "x", "label": "X", "kind": "smell", "smell": 1}]}}}}
        }))
        .unwrap();
        assert_eq!(
            position.view_details(1),
            [SeatDetail::Seat {
                label: "Across".into(),
                seat: 3
            }]
        );
        assert!(position.view_details(2).is_empty());
    }

    /// A seat's pieces and rows (API 1.49), with every field the schema has and with only those
    /// it requires, are read; a kind of piece or a line with nothing to show is left out, and a
    /// detail left with none is left out whole.
    #[test]
    fn a_seats_pieces_and_rows_as_the_schema_describes_them() {
        let root = schema();
        let node = root["$defs"]["SeatDetail"].clone();
        let mut pieces = instance(&root, &node, true, 0);
        pieces["kind"] = "pieces".into();
        pieces["label"] = "Pool".into();
        let least = instance(&root, &root["$defs"]["DetailPieces"], false, 0);
        pieces["pieces"]
            .as_array_mut()
            .unwrap()
            .extend([least, json!({"piece": "", "color": "green", "count": 2})]);
        let mut rows = instance(&root, &node, true, 0);
        rows["kind"] = "rows".into();
        rows["label"] = "Earned".into();
        let least = instance(&root, &root["$defs"]["DetailRow"], false, 0);
        rows["rows"]
            .as_array_mut()
            .unwrap()
            .extend([least, json!({"text": "  ", "done": true})]);
        let empty = json!({"id": "e", "label": "Empty", "kind": "rows", "rows": [{"text": ""}]});
        let position: Position = serde_json::from_value(json!({
            "ext": {"view": {"seats": {"1": {"details": [pieces, rows, empty]}}}}
        }))
        .unwrap();
        assert_eq!(
            position.view_details(1),
            [
                SeatDetail::Pieces {
                    label: "Pool".into(),
                    pieces: vec![
                        DetailPieces {
                            piece: "x".into(),
                            color: "x".into(),
                            count: 1,
                            of: Some(1)
                        },
                        DetailPieces {
                            piece: "x".into(),
                            color: "x".into(),
                            count: 1,
                            of: None
                        },
                    ]
                },
                SeatDetail::Rows {
                    label: "Earned".into(),
                    rows: vec![
                        DetailRow {
                            text: "x".into(),
                            done: Some(true),
                            note: "x".into()
                        },
                        DetailRow {
                            text: "x".into(),
                            done: None,
                            note: String::new()
                        },
                    ]
                },
            ]
        );
    }

    /// A line of a chat with every field the schema has, with only those it requires, and one of
    /// the global chat.
    #[test]
    fn a_chat_line_as_the_schema_describes_it() {
        let root = schema();
        let node = root["$defs"]["ChatLine"].clone();
        assert!(node.is_object(), "the schema has ChatLine");
        for full in [false, true] {
            let line: ChatLine =
                serde_json::from_value(instance(&root, &node, full, 0)).expect("a line");
            assert_eq!((line.id, line.seat, line.guest), (1, 1, full));
        }
        let global: ChatLine =
            serde_json::from_str(r#"{"id":7,"name":"@ana","text":"hi","at":"now"}"#).unwrap();
        assert_eq!((global.id, global.seat), (7, 0));
        let Event::Chat(line) = Event::parse(
            r#"{"type":"chat","data":{"id":3,"seat":2,"color":"white","name":"Bo","text":"hi",
            "at":"2026-12-03 10:00:00","handle":"bo"}}"#,
        )
        .unwrap() else {
            panic!("a chat line");
        };
        assert_eq!((line.id, line.seat, &*line.handle), (3, 2, "bo"));
    }

    /// The fullest zone the schema allows is read for the finished trick it says; one with no
    /// `from` is no finished trick.
    #[test]
    fn a_finished_trick_as_the_schema_describes_it() {
        let root = schema();
        let node = root["$defs"]["ZoneView"].clone();
        assert!(node.is_object(), "the schema has ZoneView");
        let mut full = instance(&root, &node, true, 0);
        full["id"] = "last".into();
        full["from"] = "trick".into();
        full["taken_by"] = 3.into();
        full["cards"] = serde_json::json!([{"id": "a", "up": true}, {"id": "b", "up": true}]);
        full["captions"] = serde_json::json!(["Fox", "Owl"]);
        let plain = serde_json::json!({"id": "trick", "count": 0});
        let position: Position = serde_json::from_value(serde_json::json!({
            "ext": {"view": {"table": [full, plain]}}
        }))
        .unwrap();
        let tricks = position.finished_tricks();
        assert_eq!(tricks.len(), 1);
        assert_eq!(
            (
                tricks[0].zone.as_str(),
                tricks[0].from.as_str(),
                tricks[0].taken_by
            ),
            ("last", "trick", 3)
        );
        assert_eq!(tricks[0].ids(), ["a", "b"]);
        assert_eq!(tricks[0].captions, ["Fox", "Owl"]);
        assert!(Position::default().finished_tricks().is_empty());
    }

    #[test]
    fn the_types_read_what_the_schema_describes() {
        reads::<Index>("GET /api");
        reads::<GuestKey>("POST /api/guest");
        reads::<Vec<GameDef>>("GET /api/game-defs");
        reads::<OpenGames>("GET /api/games");
        reads::<OwnGames>("GET /api/me/games");
        reads::<GameInfo>("GET /api/game-defs/{id}");
        reads::<ClientIndex>("GET /api/game-defs/{id}/clients/{client}");
        reads::<ClientBuilds>("GET /api/client");
        reads::<Vec<BotInfo>>("GET /api/bots");
        reads::<BotMatchResponse>("POST /api/bot-matches");
        reads::<Game>("GET /api/games/{code}");
        reads::<GameState>("GET /api/games/{code}/state");
        reads::<CreateGameResponse>("POST /api/games");
        reads::<Selections>("GET /api/games/{code}/selections");
        reads::<MoveResponse>("POST /api/games/{code}/moves");
        reads::<JoinResponse>("POST /api/games/{code}/join");
        reads::<GameState>("POST /api/games/{code}/resign");
        reads::<AddBotResult>("POST /api/games/{code}/bots");
        reads::<SessionTokenResponse>("POST /auth/login");
        reads::<SessionTokenResponse>("POST /auth/second");
        reads::<ClientSignIn>("POST /auth/client");
        reads::<Me>("GET /auth/me");
        reads::<LogoutResponse>("POST /auth/logout");
        reads::<FriendsList>("GET /api/friends");
        reads::<FriendSettings>("GET /api/friends/settings");
        reads::<FriendSettings>("PUT /api/friends/settings");
        reads::<HereResponse>("POST /api/here");
        reads::<DirectMessage>("POST /api/dm");
        reads::<DirectHistory>("POST /api/dm/history");
        reads::<DirectThreads>("POST /api/dm/threads");
        reads::<OkResponse>("POST /api/dm/call");
        reads::<OkResponse>("POST /api/dm/signal");
        reads::<RtcConfig>("GET /api/rtc/config");
        reads::<VoicePeers>("GET /api/games/{code}/voice");
        reads::<VoicePeers>("POST /api/games/{code}/voice");
        reads::<OkResponse>("POST /api/games/{code}/voice/signal");
        for call in [
            "request",
            "answer",
            "remove",
            "invite",
            "invite-answer",
            "dismiss",
        ] {
            reads::<OkResponse>(&format!("POST /api/friends/{call}"));
        }
        for call in ["start", "seat", "leave", "remove"] {
            reads::<GameStatus>(&format!("POST /api/games/{{code}}/{call}"));
        }
        let root = schema();
        for full in [false, true] {
            serde_json::from_value::<ErrorBody>(instance(&root, &root["x-error"], full, 0))
                .expect("the error body");
        }
    }

    #[test]
    fn the_events_the_client_acts_on_read_as_the_schema_describes_them() {
        let root = schema();
        let arms = root["$defs"]["WebSocketEvent"]["oneOf"]
            .as_array()
            .expect("the events are a oneOf");
        let mut acted_on = Vec::new();
        for arm in arms {
            let kind = arm["properties"]["type"]["const"].as_str().unwrap();
            for full in [false, true] {
                let text = instance(&root, arm, full, 0).to_string();
                let event = Event::parse(&text)
                    .unwrap_or_else(|e| panic!("cannot read a {kind} event ({e}): {text}"));
                if !matches!(event, Event::Other(_)) {
                    acted_on.push(kind);
                }
            }
        }
        acted_on.dedup();
        assert_eq!(acted_on, ["joined", "move", "state", "chat"]);
    }

    /// Every field `sent` has is in the schema of `endpoint`'s request, and every field the schema
    /// requires is sent.
    fn sends(endpoint: &str, sent: Value) {
        let root = schema();
        let node = &root["x-endpoints"][endpoint]["request"];
        let node = match node.get("$ref").and_then(Value::as_str) {
            Some(r) => &root["$defs"][r.strip_prefix("#/$defs/").unwrap()],
            None => node,
        };
        let props = node["properties"].as_object().unwrap();
        for name in node["required"].as_array().into_iter().flatten() {
            assert!(
                sent.get(name.as_str().unwrap()).is_some(),
                "{endpoint}: {name} missing"
            );
        }
        for name in sent.as_object().unwrap().keys() {
            assert!(
                props.contains_key(name),
                "{endpoint}: {name} is not in the schema"
            );
        }
    }

    #[test]
    fn the_requests_have_what_the_schema_requires() {
        fn json(v: impl Serialize) -> Value {
            serde_json::to_value(v).unwrap()
        }
        sends(
            "POST /api/bot-matches",
            json(BotMatchRequest::new("g", vec!["a".into(), "b".into()])),
        );
        sends(
            "POST /api/games",
            json(CreateGameRequest::new("g", "Ana", Some("mcts".into()))),
        );
        sends(
            "POST /api/games",
            json(CreateGameRequest::new("g", "Ana", None)),
        );
        sends(
            "POST /api/games",
            json(CreateGameRequest {
                seat: Some(2),
                seat_bots: [("1".to_string(), "random".to_string())].into(),
                clock_seconds: Some(300),
                clock_increment_seconds: Some(3),
                move_time_seconds: Some(60),
                ..CreateGameRequest::new("g", "Ana", None)
            }),
        );
        sends(
            "POST /api/games/{code}/join",
            json(JoinRequest {
                player_name: "Ana".into(),
                role: "player".into(),
            }),
        );
        sends(
            "POST /api/games/{code}/resign",
            json(PlayerRequest {
                player_name: "Ana".into(),
            }),
        );
        for call in ["start", "leave"] {
            sends(
                &format!("POST /api/games/{{code}}/{call}"),
                json(PlayerRequest {
                    player_name: "Ana".into(),
                }),
            );
        }
        for call in ["seat", "remove"] {
            sends(
                &format!("POST /api/games/{{code}}/{call}"),
                json(SeatRequest {
                    player_name: "Ana".into(),
                    seat: 2,
                }),
            );
        }
        for seat in [None, Some(2)] {
            sends(
                "POST /api/games/{code}/bots",
                json(AddBotRequest {
                    player_name: "Ana".into(),
                    bot: "mcts".into(),
                    seat,
                }),
            );
        }
        sends(
            "POST /api/games",
            json(CreateGameRequest {
                lobby: true,
                reserved_seats: [("2".to_string(), "bob".to_string())].into(),
                ..CreateGameRequest::new("g", "Ana", None)
            }),
        );
        for body in [
            FriendBody {
                handle: "bo".into(),
                ..Default::default()
            },
            FriendBody {
                handle: "bo".into(),
                accept: Some(true),
                ..Default::default()
            },
            FriendBody {
                handle: "bo".into(),
                room: "AB12CD".into(),
                ..Default::default()
            },
            FriendBody {
                room: "AB12CD".into(),
                accept: Some(false),
                ..Default::default()
            },
        ] {
            sends("POST /api/friends/request", json(body));
        }
        sends(
            "PUT /api/friends/settings",
            json(FriendSettings {
                mail_requests: false,
                show_presence: true,
                accept_invites: true,
                mail_messages: true,
            }),
        );
        sends("POST /api/here", json(HereRequest { here: false }));
        sends(
            "POST /api/dm",
            json(DirectMessageRequest {
                to: "addr".into(),
                text: "hello".into(),
            }),
        );
        for body in [
            DirectCallRequest {
                to: "addr".into(),
                join: true,
            },
            DirectCallRequest {
                to: String::new(),
                join: false,
            },
        ] {
            sends("POST /api/dm/call", json(body));
        }
        sends(
            "POST /api/dm/signal",
            json(DirectSignalRequest {
                to: "addr".into(),
                kind: "retry".into(),
                data: serde_json::json!({}),
            }),
        );
        for active in [true, false] {
            sends(
                "POST /api/games/{code}/voice",
                json(VoiceRequest {
                    player_name: "Ana".into(),
                    active,
                }),
            );
        }
        sends(
            "POST /api/games/{code}/voice/signal",
            json(VoiceSignalRequest {
                player_name: "Ana".into(),
                to: 2,
                kind: "offer".into(),
                data: serde_json::json!({"type": "offer", "sdp": "v=0"}),
            }),
        );
        sends(
            "POST /api/dm/history",
            json(DirectHistoryRequest {
                with: "addr".into(),
                limit: 200,
            }),
        );
        sends(
            "POST /api/dm/read",
            json(DirectReadRequest {
                with: "addr".into(),
                id: 7,
            }),
        );
        sends(
            "POST /auth/login",
            json(LoginRequest {
                handle: "ana".into(),
                password: "secret".into(),
                token: true,
            }),
        );
        sends(
            "POST /auth/login",
            json(CodeLoginRequest {
                code: "bgc_once".into(),
            }),
        );
        sends(
            "POST /auth/client",
            json(CodeLoginRequest {
                code: "bgj_once".into(),
            }),
        );
        for (code, recovery_code) in [("123456", ""), ("", "abcd-efgh")] {
            sends(
                "POST /auth/second",
                json(SecondRequest {
                    pending: "p".into(),
                    code: code.into(),
                    recovery_code: recovery_code.into(),
                }),
            );
        }
        sends(
            "POST /api/games/{code}/moves",
            json(MoveRequest {
                player_name: "Ana".into(),
                notation: "d4".into(),
                ply: 3,
            }),
        );
    }

    #[test]
    fn the_voice_events_read_as_the_schema_describes_them() {
        let root = schema();
        let arms = root["$defs"]["WebSocketEvent"]["oneOf"].as_array().unwrap();
        let mut acted_on = Vec::new();
        for arm in arms {
            let kind = arm["properties"]["type"]["const"].as_str().unwrap();
            for full in [false, true] {
                let text = instance(&root, arm, full, 0).to_string();
                let event = VoiceEvent::parse(&text)
                    .unwrap_or_else(|e| panic!("cannot read a {kind} event ({e}): {text}"));
                if !matches!(event, VoiceEvent::Other(_)) {
                    acted_on.push(kind);
                }
            }
        }
        acted_on.dedup();
        assert_eq!(acted_on, ["joined", "voice", "rtc"]);
        assert_eq!(
            VoiceEvent::parse(r#"{"type":"voice","data":{"kind":"leave","seat":2,"name":"Bo"}}"#)
                .unwrap(),
            VoiceEvent::Voice {
                join: false,
                seat: 2,
                name: "Bo".into()
            }
        );
    }

    #[test]
    fn the_account_events_the_client_acts_on_read_as_the_schema_describes_them() {
        let root = schema();
        let arms = root["$defs"]["DirectWebSocketEvent"]["oneOf"]
            .as_array()
            .expect("the events are a oneOf");
        let mut acted_on = Vec::new();
        for arm in arms {
            let kind = arm["properties"]["type"]["const"].as_str().unwrap();
            for full in [false, true] {
                let text = instance(&root, arm, full, 0).to_string();
                let event = AccountEvent::parse(&text)
                    .unwrap_or_else(|e| panic!("cannot read a {kind} event ({e}): {text}"));
                if !matches!(event, AccountEvent::Other(_)) {
                    acted_on.push(kind);
                }
            }
        }
        acted_on.dedup();
        assert_eq!(
            acted_on,
            ["ready", "dm", "dm-read", "dm-call", "dm-rtc", "friends"]
        );
    }

    #[test]
    fn selections_read_as_the_server_sends_them() {
        let s: Selections = serde_json::from_str(
            r#"{"seat":2,"ply":1,"made":[],"options":[
            {"notation":"a1","action":"place","piece":"stone","to":"a1",
             "gestures":[{"kind":"piece","value":"stone"},{"kind":"pos","value":"a1"}]},
            {"notation":"swap","action":"swap","gestures":[{"kind":"action","value":"swap"}]},
            {"notation":"c3^e5x","action":"jump","from":"c3","to":"e5","captures":["d4"],
             "path":["e5"],"gestures":[{"kind":"pos","value":"c3"},{"kind":"pos","value":"e5"}]},
            {"notation":"d3","action":"place","to":"d3","converts":["d4"],"converts_to":{"d4":"black"},
             "gestures":[{"kind":"pos","value":"d3"}]}],
            "complete":false}"#,
        )
        .unwrap();
        assert_eq!(s.ply, 1);
        assert_eq!(s.options[0].to.as_deref(), Some("a1"));
        assert!(s.options[0].captures.is_empty(), "absent: it takes nothing");
        assert_eq!(s.options[2].captures, ["d4"]);
        assert_eq!(s.options[2].path, ["e5"], "where it lands");
        assert!(
            s.options[0].path.is_empty(),
            "absent: it lands nowhere on the way"
        );
        assert!(
            s.options[2].converts_to.is_empty(),
            "absent: it turns nothing over"
        );
        assert_eq!(
            s.options[3].converts_to,
            BTreeMap::from([("d4".to_string(), "black".to_string())])
        );
        assert!(s.options[0].gestures[1].is_pos());
        assert_eq!(s.options[1].to, None);
        let done: Selections = serde_json::from_str(
            r#"{"seat":2,"ply":1,"made":["a1"],"options":[],"complete":true}"#,
        )
        .unwrap();
        assert!(done.complete);
        assert_eq!(s.state, None);
        // With the position after them, and what its view asks next.
        let more: Selections = serde_json::from_str(
            r#"{"seat":1,"ply":18,"made":["j7-e7"],"options":[],"complete":false,
            "state":{"v":2,"cells":{"e7":[{"piece":"ring","color":"white"}]},"ply":19,
            "ext":{"view":{"impulse":"Choose a line to remove.","tints":{"f7":"row"}}}}}"#,
        )
        .unwrap();
        let after = more.state.unwrap();
        assert_eq!(after.cells["e7"][0].piece, "ring");
        assert_eq!(after.impulse_words(), Some("Choose a line to remove."));
        assert_eq!(after.tints()["f7"], "row");
    }

    #[test]
    fn the_view_says_who_played_each_card_what_each_seat_counts_and_what_a_choice_is_called() {
        let read = |text: &str| serde_json::from_str::<Position>(text).unwrap();
        let p = read(
            r#"{"cells":{},"ext":{"view":{
                "table":[{"id":"trick","count":2,"cards":[{"id":"a","up":true},{"id":"b","up":true}],
                          "captions":["Fox","Owl ★"]},
                         {"id":"hand","owner":2,"count":1,"cards":[{"id":"c"}]}],
                "seats":{"2":{"counters":[{"id":"score","label":"Points","value":-4},
                                          {"id":"tricks","label":"Tricks","value":3}]}},
                "labels":{"side-2":"Team with Owl","side-3":" "}}}}"#,
        );
        let captions = p.card_captions();
        assert_eq!(captions["trick"], ["Fox", "Owl ★"]);
        assert!(
            !captions.contains_key("hand:2"),
            "none for a zone that has none"
        );
        // A card of a hand is known by its id though it does not lie face up.
        let hand = &p.card_zones()["hand:2"];
        assert!(!hand[0].id.is_empty() && !hand[0].shown());
        assert_eq!(
            p.view_count(2, "score"),
            Some(("Points", -4)),
            "below nothing"
        );
        assert_eq!(p.view_count(2, "tricks"), Some(("Tricks", 3)));
        assert_eq!(p.view_count(2, "taken"), None);
        assert_eq!(p.view_count(1, "score"), None);
        assert_eq!(p.choice_words("side-2"), Some("Team with Owl"));
        assert_eq!(p.choice_words("side-3"), None, "blank");
        assert_eq!(p.choice_words("side-4"), None);
        assert!(read(r#"{"cells":{}}"#).card_captions().is_empty());
    }

    #[test]
    fn a_seats_places_and_the_tablets_a_choice_offers_are_read_from_the_view() {
        let p: Position = serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{
                "seats":{"2":{"places":[
                    {"words":"Pay 4.","choices":["pay-4",7]},
                    {"words":"Pay 6.","done":true,"tablet":{"title":"Hidden","words":"Before\nIt hides.","color":"blue"},"choices":["hide"]},
                    {"words":"Win.","done":true,"tablet":{}},
                    {"words":"Lose.","done":true,"tablet":{"title":"Held","on":{"piece":"imp","color":"red"}}}
                ]}},
                "tiles":{"pick-a":{"title":"A","words":"a"},"pick-b":{"words":"b"},"odd":3}
            }}}"#,
        )
        .unwrap();
        let places = p.view_sockets(2, "places");
        assert_eq!(places.len(), 4);
        assert_eq!(
            places[0],
            Socket {
                words: "Pay 4.".into(),
                done: false,
                tablet: None,
                // What is not a word is left out.
                choices: vec!["pay-4".into()],
            }
        );
        let hidden = Tablet {
            title: "Hidden".into(),
            words: "Before\nIt hides.".into(),
            color: "blue".into(),
            on: None,
        };
        assert!(places[1].done);
        assert_eq!(places[1].tablet.as_ref(), Some(&hidden));
        assert_eq!(places[1].choices, ["hide"]);
        assert!(places[2].choices.is_empty());
        // A tablet with nothing on it is none.
        assert!(places[2].done && places[2].tablet.is_none());
        // One with a piece lying on it.
        let on = places[3].tablet.as_ref().and_then(|t| t.on.as_ref());
        assert_eq!(on.map(|p| (&*p.piece, &*p.color)), Some(("imp", "red")));
        assert!(p.view_sockets(1, "places").is_empty());
        assert!(p.view_sockets(2, "absent").is_empty());
        let tiles = p.view_tablets("tiles");
        assert_eq!(tiles.keys().collect::<Vec<_>>(), ["pick-a", "pick-b"]);
        assert_eq!(tiles["pick-b"].title, "");
        assert_eq!(tiles["pick-a"].color, "");
        assert!(p.view_tablets("absent").is_empty());
    }
}
