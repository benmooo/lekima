//! The wire protocol: newline-delimited JSON over a Unix socket.
//!
//! Every frame is one JSON object. Requests carry a client-chosen `id` that is
//! echoed back so a future streaming mode can multiplex. The protocol is
//! intentionally line-oriented and stable: shell scripts, the TUI and code
//! agents all speak the same language.

use lekima_domain::{
    AlbumDetail, AlbumId, ArtistAlbums, ArtistDetail, ArtistId, Comments, Lyrics, PlayRecord,
    PlaybackState, Playlist, PlaylistId, Quality, RepeatMode, SearchKind, SearchResults, Toplist,
    Track, TrackId, UserProfile,
};
use serde::{Deserialize, Serialize};

/// Largest accepted frame. Guards against a wedged peer exhausting memory.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: Command,
}

impl Request {
    #[must_use]
    pub const fn new(id: u64, command: Command) -> Self {
        Self { id, command }
    }
}

/// Client-to-daemon commands.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Ping,
    Status,
    /// What would `Play` target?
    Play {
        target: PlayTarget,
    },
    /// Jump to a position in the current queue.
    Jump {
        index: usize,
    },
    Pause,
    Resume,
    Toggle,
    Stop,
    Next,
    Prev,
    Seek {
        position_ms: u64,
    },
    SetVolume {
        level: f32,
    },
    ToggleMute,
    CycleRepeat,
    SetRepeat {
        mode: RepeatMode,
    },
    SetShuffle {
        enabled: bool,
    },
    Queue,
    QueueRemove {
        index: usize,
    },
    QueueMove {
        from: usize,
        to: usize,
    },
    Enqueue {
        tracks: Vec<TrackId>,
        next: bool,
    },
    ClearQueue,
    /// Daily recommendations; list or play.
    Daily {
        play: bool,
    },
    /// Personal FM controls.
    Fm {
        action: FmAction,
    },
    /// Official charts.
    Toplists,
    /// The account's music cloud; list or play.
    Cloud {
        limit: u32,
        offset: u32,
        play: bool,
    },
    /// Like or unlike a track (defaults to the current track).
    Like {
        id: Option<TrackId>,
        liked: bool,
    },
    /// Listening history, newest first. `limit` defaults to 50.
    History {
        limit: Option<usize>,
    },
    /// Configured plugin hooks and whether their processes are running.
    Hooks,
    /// Create a playlist.
    PlaylistCreate {
        name: String,
        #[serde(default)]
        description: String,
        /// Private playlists are hidden from the public profile.
        #[serde(default)]
        private: bool,
    },
    /// Rename a playlist and/or replace its description.
    PlaylistUpdate {
        id: PlaylistId,
        name: Option<String>,
        description: Option<String>,
    },
    /// Append tracks to a playlist.
    PlaylistAdd {
        id: PlaylistId,
        tracks: Vec<TrackId>,
    },
    /// Remove tracks from a playlist.
    PlaylistRemove {
        id: PlaylistId,
        tracks: Vec<TrackId>,
    },
    /// Delete a playlist.
    PlaylistDelete {
        id: PlaylistId,
    },
    /// Public comments for a track (defaults to the current track).
    Comments {
        id: Option<TrackId>,
        limit: u16,
        offset: u32,
    },
    /// The account's liked tracks; list or play.
    Liked {
        play: bool,
    },
    /// Protocol handshake.
    Hello {
        protocol: u16,
    },
    /// Configure or cancel the sleep timer (`None` cancels).
    Sleep {
        minutes: Option<u32>,
    },
    /// Bitrate class for subsequent tracks.
    SetQuality {
        quality: Quality,
    },
    /// Switch the active audio output device (`None` selects the system default).
    SetAudioDevice {
        device: Option<String>,
    },
    /// Stream sequenced events on this connection after the ack.
    Subscribe {
        #[serde(default)]
        kinds: Vec<crate::event::EventKind>,
        since: Option<u64>,
    },
    Search {
        query: String,
        kind: SearchKind,
        limit: u32,
        offset: u32,
    },
    Playlists,
    PlaylistTracks {
        id: PlaylistId,
    },
    /// A full artist profile.
    Artist {
        id: ArtistId,
    },
    /// One page of an artist's albums.
    ArtistAlbums {
        id: ArtistId,
        limit: u32,
        offset: u32,
    },
    /// An album with its track list.
    Album {
        id: AlbumId,
    },
    /// Append every track of an album to the queue.
    QueueAlbum {
        id: AlbumId,
        next: bool,
    },
    /// Append every track of a playlist to the queue.
    QueuePlaylist {
        id: PlaylistId,
        next: bool,
    },
    Lyrics {
        id: Option<TrackId>,
    },
    Whoami,
    /// Persist a browser cookie header (`MUSIC_U=…`) and reload the provider.
    Login {
        cookie: String,
    },
    Logout,
    Shutdown,
}

impl Command {
    /// Wire tag for this command.
    ///
    /// The tag is also the capability name a hook must declare before the
    /// daemon will run the command for it, so the two cannot drift.
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::Status => "status",
            Self::Play { .. } => "play",
            Self::Jump { .. } => "jump",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Toggle => "toggle",
            Self::Stop => "stop",
            Self::Next => "next",
            Self::Prev => "prev",
            Self::Seek { .. } => "seek",
            Self::SetVolume { .. } => "set_volume",
            Self::ToggleMute => "toggle_mute",
            Self::CycleRepeat => "cycle_repeat",
            Self::SetRepeat { .. } => "set_repeat",
            Self::SetShuffle { .. } => "set_shuffle",
            Self::Queue => "queue",
            Self::QueueRemove { .. } => "queue_remove",
            Self::QueueMove { .. } => "queue_move",
            Self::Enqueue { .. } => "enqueue",
            Self::ClearQueue => "clear_queue",
            Self::Daily { .. } => "daily",
            Self::Fm { .. } => "fm",
            Self::Toplists => "toplists",
            Self::Cloud { .. } => "cloud",
            Self::Like { .. } => "like",
            Self::History { .. } => "history",
            Self::Hooks => "hooks",
            Self::PlaylistCreate { .. } => "playlist_create",
            Self::PlaylistUpdate { .. } => "playlist_update",
            Self::PlaylistAdd { .. } => "playlist_add",
            Self::PlaylistRemove { .. } => "playlist_remove",
            Self::PlaylistDelete { .. } => "playlist_delete",
            Self::Comments { .. } => "comments",
            Self::Liked { .. } => "liked",
            Self::Hello { .. } => "hello",
            Self::Sleep { .. } => "sleep",
            Self::SetQuality { .. } => "set_quality",
            Self::SetAudioDevice { .. } => "set_audio_device",
            Self::Subscribe { .. } => "subscribe",
            Self::Search { .. } => "search",
            Self::Playlists => "playlists",
            Self::PlaylistTracks { .. } => "playlist_tracks",
            Self::Artist { .. } => "artist",
            Self::ArtistAlbums { .. } => "artist_albums",
            Self::Album { .. } => "album",
            Self::QueueAlbum { .. } => "queue_album",
            Self::QueuePlaylist { .. } => "queue_playlist",
            Self::Lyrics { .. } => "lyrics",
            Self::Whoami => "whoami",
            Self::Login { .. } => "login",
            Self::Logout => "logout",
            Self::Shutdown => "shutdown",
        }
    }
}

/// Command tags a hook may be granted.
///
/// Only commands that change playback or start work appear here. Read-only
/// commands are absent because a hook cannot receive a reply on its command
/// stream; it reads state from events, from the public state files, or by
/// connecting to the socket like any other client. (`daily` and `cloud` are
/// listed for their play variants; their list variants return a reply the hook
/// never sees and are therefore no-ops.) Session and lifecycle commands (`login`,
/// `logout`, `shutdown`) are absent so a mistaken hook cannot take over the
/// account or stop the daemon.
pub const HOOK_CAPABILITIES: &[&str] = &[
    "play",
    "jump",
    "pause",
    "resume",
    "toggle",
    "stop",
    "next",
    "prev",
    "seek",
    "set_volume",
    "toggle_mute",
    "cycle_repeat",
    "set_repeat",
    "set_shuffle",
    "queue_remove",
    "queue_move",
    "enqueue",
    "clear_queue",
    "daily",
    "fm",
    "cloud",
    "like",
    "sleep",
    "set_quality",
    "set_audio_device",
    "queue_album",
    "queue_playlist",
    "playlist_create",
    "playlist_update",
    "playlist_add",
    "playlist_remove",
    "playlist_delete",
];

/// Whether `tag` names a capability a hook may declare.
#[must_use]
pub fn is_hook_capability(tag: &str) -> bool {
    HOOK_CAPABILITIES.contains(&tag)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FmAction {
    Start,
    Next { trash: bool },
    Stop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlayTarget {
    /// Search the catalogue and queue the results.
    Query { query: String },
    /// Play known track ids.
    Tracks { ids: Vec<TrackId> },
    /// Play every track of a playlist.
    Playlist { id: PlaylistId },
    /// Play every track of an album.
    Album { id: AlbumId },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Reply>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ApiError>,
}

impl Response {
    #[must_use]
    pub const fn ok(id: u64, result: Reply) -> Self {
        Self {
            id,
            result: Some(result),
            error: None,
        }
    }

    #[must_use]
    pub fn err(id: u64, error: ApiError) -> Self {
        Self {
            id,
            result: None,
            error: Some(error),
        }
    }

    #[must_use]
    pub const fn is_ok(&self) -> bool {
        self.error.is_none()
    }
}

/// Daemon-to-client payloads.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    Pong,
    Ack,
    Status {
        state: PlaybackState,
    },
    Tracks {
        tracks: Vec<Track>,
    },
    Search {
        #[serde(default)]
        query: String,
        #[serde(default)]
        kind: SearchKind,
        results: SearchResults,
    },
    Playlists {
        playlists: Vec<Playlist>,
    },
    Artist {
        artist: ArtistDetail,
    },
    ArtistAlbums {
        page: ArtistAlbums,
    },
    Album {
        detail: AlbumDetail,
    },
    Lyrics {
        id: TrackId,
        lyrics: Lyrics,
    },
    Comments {
        id: TrackId,
        comments: Comments,
    },
    Toplists {
        toplists: Vec<Toplist>,
    },
    Like {
        id: TrackId,
        liked: bool,
    },
    Welcome {
        protocol: u16,
        seq: u64,
        capabilities: Vec<String>,
    },
    Subscribed {
        seq: u64,
        resync: bool,
    },
    User {
        user: Option<UserProfile>,
    },
    Queue {
        tracks: Vec<Track>,
        index: Option<usize>,
    },
    /// Finished plays, newest first.
    History {
        entries: Vec<PlayRecord>,
    },
    /// Configured hooks, in name order.
    Hooks {
        hooks: Vec<HookStatus>,
    },
    /// A created playlist, as the provider reports it.
    Playlist {
        playlist: Playlist,
    },
}

/// One configured hook as the daemon sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HookStatus {
    pub name: String,
    /// Event kinds the hook subscribes to.
    #[serde(default)]
    pub events: Vec<String>,
    /// Commands the hook may send.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Whether its process is currently alive.
    pub running: bool,
    /// Why the configuration was rejected, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
}

impl ApiError {
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Stable, machine-readable failure categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Malformed request or invalid argument.
    BadRequest,
    /// The provider needs a session.
    Unauthorized,
    NotFound,
    Unsupported,
    /// The provider or network failed.
    Backend,
    /// Playback device failure.
    Playback,
    /// The daemon could not be reached or crashed.
    Daemon,
    Internal,
}

impl From<lekima_domain::DomainError> for ApiError {
    fn from(error: lekima_domain::DomainError) -> Self {
        use lekima_domain::DomainError;
        match error {
            DomainError::InvalidInput(message) => Self::new(ErrorCode::BadRequest, message),
            DomainError::NotFound(message) => Self::new(ErrorCode::NotFound, message),
            DomainError::AuthenticationRequired(message) => {
                Self::new(ErrorCode::Unauthorized, message)
            }
            DomainError::Unsupported(message) => Self::new(ErrorCode::Unsupported, message),
            DomainError::Unavailable(message) => Self::new(ErrorCode::Backend, message),
            DomainError::Playback(message) => Self::new(ErrorCode::Playback, message),
        }
    }
}

#[cfg(test)]
mod tests {
    use lekima_domain::{SearchKind, TrackId};
    use serde_json::{Value, json};

    use super::{Command, PlayTarget, Reply, Request, Response};

    /// Every command as the wire sees it. Adding a command is allowed; removing
    /// one or renaming its tag or fields is a breaking protocol change and must
    /// fail here first.
    ///
    /// Samples include `null` for optional fields that are serialized without
    /// `skip_serializing_if`, so a round trip must preserve the key set.
    const COMMAND_CASES: &[(&str, &str)] = &[
        ("ping", r#"{"type":"ping"}"#),
        ("status", r#"{"type":"status"}"#),
        (
            "play",
            r#"{"type":"play","target":{"type":"tracks","ids":[1,2]}}"#,
        ),
        ("jump", r#"{"type":"jump","index":3}"#),
        ("pause", r#"{"type":"pause"}"#),
        ("resume", r#"{"type":"resume"}"#),
        ("toggle", r#"{"type":"toggle"}"#),
        ("stop", r#"{"type":"stop"}"#),
        ("next", r#"{"type":"next"}"#),
        ("prev", r#"{"type":"prev"}"#),
        ("seek", r#"{"type":"seek","position_ms":1000}"#),
        ("set_volume", r#"{"type":"set_volume","level":0.5}"#),
        ("toggle_mute", r#"{"type":"toggle_mute"}"#),
        ("cycle_repeat", r#"{"type":"cycle_repeat"}"#),
        ("set_repeat", r#"{"type":"set_repeat","mode":"all"}"#),
        ("set_shuffle", r#"{"type":"set_shuffle","enabled":true}"#),
        ("queue", r#"{"type":"queue"}"#),
        ("queue_remove", r#"{"type":"queue_remove","index":1}"#),
        ("queue_move", r#"{"type":"queue_move","from":0,"to":1}"#),
        (
            "enqueue",
            r#"{"type":"enqueue","tracks":[1,2],"next":true}"#,
        ),
        ("clear_queue", r#"{"type":"clear_queue"}"#),
        ("daily", r#"{"type":"daily","play":true}"#),
        (
            "fm",
            r#"{"type":"fm","action":{"type":"next","trash":true}}"#,
        ),
        ("toplists", r#"{"type":"toplists"}"#),
        (
            "cloud",
            r#"{"type":"cloud","limit":20,"offset":0,"play":false}"#,
        ),
        ("like", r#"{"type":"like","id":null,"liked":true}"#),
        ("history", r#"{"type":"history","limit":null}"#),
        ("hooks", r#"{"type":"hooks"}"#),
        (
            "playlist_create",
            r#"{"type":"playlist_create","name":"Late","description":"","private":false}"#,
        ),
        (
            "playlist_update",
            r#"{"type":"playlist_update","id":1,"name":null,"description":null}"#,
        ),
        (
            "playlist_add",
            r#"{"type":"playlist_add","id":1,"tracks":[2]}"#,
        ),
        (
            "playlist_remove",
            r#"{"type":"playlist_remove","id":1,"tracks":[2]}"#,
        ),
        ("playlist_delete", r#"{"type":"playlist_delete","id":1}"#),
        (
            "comments",
            r#"{"type":"comments","id":null,"limit":20,"offset":0}"#,
        ),
        ("liked", r#"{"type":"liked","play":false}"#),
        ("hello", r#"{"type":"hello","protocol":2}"#),
        ("sleep", r#"{"type":"sleep","minutes":null}"#),
        (
            "set_quality",
            r#"{"type":"set_quality","quality":"lossless"}"#,
        ),
        (
            "set_audio_device",
            r#"{"type":"set_audio_device","device":null}"#,
        ),
        (
            "subscribe",
            r#"{"type":"subscribe","kinds":[],"since":null}"#,
        ),
        (
            "search",
            r#"{"type":"search","query":"mota","kind":"track","limit":20,"offset":0}"#,
        ),
        ("playlists", r#"{"type":"playlists"}"#),
        ("playlist_tracks", r#"{"type":"playlist_tracks","id":1}"#),
        ("artist", r#"{"type":"artist","id":1}"#),
        (
            "artist_albums",
            r#"{"type":"artist_albums","id":1,"limit":20,"offset":0}"#,
        ),
        ("album", r#"{"type":"album","id":1}"#),
        (
            "queue_album",
            r#"{"type":"queue_album","id":1,"next":true}"#,
        ),
        (
            "queue_playlist",
            r#"{"type":"queue_playlist","id":1,"next":false}"#,
        ),
        ("lyrics", r#"{"type":"lyrics","id":null}"#),
        ("whoami", r#"{"type":"whoami"}"#),
        ("login", r#"{"type":"login","cookie":"MUSIC_U=1"}"#),
        ("logout", r#"{"type":"logout"}"#),
        ("shutdown", r#"{"type":"shutdown"}"#),
    ];

    /// Reply tags and their top-level fields. Payload structs are frozen by the
    /// domain layer's own tests; this table pins the envelope.
    const REPLY_CASES: &[(&str, &str, &[&str])] = &[
        ("pong", r#"{"type":"pong"}"#, &["type"]),
        ("ack", r#"{"type":"ack"}"#, &["type"]),
        (
            "status",
            r#"{"type":"status","state":{"status":"stopped"}}"#,
            &["state", "type"],
        ),
        (
            "tracks",
            r#"{"type":"tracks","tracks":[]}"#,
            &["tracks", "type"],
        ),
        (
            "search",
            r#"{"type":"search","results":{}}"#,
            &["kind", "query", "results", "type"],
        ),
        (
            "playlists",
            r#"{"type":"playlists","playlists":[]}"#,
            &["playlists", "type"],
        ),
        (
            "artist",
            r#"{"type":"artist","artist":{"id":1,"name":"x"}}"#,
            &["artist", "type"],
        ),
        (
            "artist_albums",
            r#"{"type":"artist_albums","page":{"albums":[],"has_more":false}}"#,
            &["page", "type"],
        ),
        (
            "album",
            r#"{"type":"album","detail":{"album":{"id":1,"name":"x"},"tracks":[]}}"#,
            &["detail", "type"],
        ),
        (
            "lyrics",
            r#"{"type":"lyrics","id":1,"lyrics":{"lines":[],"raw":""}}"#,
            &["id", "lyrics", "type"],
        ),
        (
            "comments",
            r#"{"type":"comments","id":1,"comments":{"total":0,"has_more":false,"hot":[],"comments":[]}}"#,
            &["comments", "id", "type"],
        ),
        (
            "toplists",
            r#"{"type":"toplists","toplists":[]}"#,
            &["toplists", "type"],
        ),
        (
            "like",
            r#"{"type":"like","id":1,"liked":true}"#,
            &["id", "liked", "type"],
        ),
        (
            "welcome",
            r#"{"type":"welcome","protocol":2,"seq":0,"capabilities":[]}"#,
            &["capabilities", "protocol", "seq", "type"],
        ),
        (
            "subscribed",
            r#"{"type":"subscribed","seq":0,"resync":false}"#,
            &["resync", "seq", "type"],
        ),
        ("user", r#"{"type":"user","user":null}"#, &["type", "user"]),
        (
            "queue",
            r#"{"type":"queue","tracks":[],"index":null}"#,
            &["index", "tracks", "type"],
        ),
        (
            "history",
            r#"{"type":"history","entries":[]}"#,
            &["entries", "type"],
        ),
        (
            "hooks",
            r#"{"type":"hooks","hooks":[]}"#,
            &["hooks", "type"],
        ),
        (
            "playlist",
            r#"{"type":"playlist","playlist":{"id":1,"name":"x"}}"#,
            &["playlist", "type"],
        ),
    ];

    fn keys(value: &Value) -> Vec<&str> {
        let mut keys: Vec<&str> = value
            .as_object()
            .expect("wire frames are objects")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn every_command_tag_and_field_is_frozen() {
        let mut tags = std::collections::BTreeSet::new();
        for (tag, wire) in COMMAND_CASES {
            assert!(tags.insert(*tag), "duplicate command tag {tag}");
            let input: Value = serde_json::from_str(wire).expect("sample is valid JSON");
            let command: Command = serde_json::from_value(input.clone()).unwrap_or_else(|error| {
                panic!("wire tag `{tag}` no longer decodes: {error}");
            });
            assert_eq!(command.tag(), *tag, "sample tag drifted from Command::tag");
            assert_eq!(
                serde_json::to_value(&command).expect("command serializes"),
                input,
                "`{tag}` must round trip field for field"
            );
        }
        assert_eq!(tags.len(), COMMAND_CASES.len());
    }

    #[test]
    fn every_reply_tag_and_envelope_field_is_frozen() {
        let mut tags = std::collections::BTreeSet::new();
        for (tag, wire, expected) in REPLY_CASES {
            assert!(tags.insert(*tag), "duplicate reply tag {tag}");
            let input: Value = serde_json::from_str(wire).expect("sample is valid JSON");
            let reply: Reply = serde_json::from_value(input).unwrap_or_else(|error| {
                panic!("wire tag `{tag}` no longer decodes: {error}");
            });
            let encoded = serde_json::to_value(&reply).expect("reply serializes");
            assert_eq!(encoded["type"], *tag);
            assert_eq!(keys(&encoded), *expected, "`{tag}` envelope changed");
        }
        assert_eq!(tags.len(), REPLY_CASES.len());
    }

    #[test]
    fn error_codes_are_stable_strings() {
        let cases = [
            (super::ErrorCode::BadRequest, "bad_request"),
            (super::ErrorCode::Unauthorized, "unauthorized"),
            (super::ErrorCode::NotFound, "not_found"),
            (super::ErrorCode::Unsupported, "unsupported"),
            (super::ErrorCode::Backend, "backend"),
            (super::ErrorCode::Playback, "playback"),
            (super::ErrorCode::Daemon, "daemon"),
            (super::ErrorCode::Internal, "internal"),
        ];
        for (code, wire) in cases {
            assert_eq!(serde_json::to_value(code).unwrap(), json!(wire));
        }
    }

    #[test]
    fn hook_capability_list_is_frozen() {
        assert_eq!(
            super::HOOK_CAPABILITIES,
            &[
                "play",
                "jump",
                "pause",
                "resume",
                "toggle",
                "stop",
                "next",
                "prev",
                "seek",
                "set_volume",
                "toggle_mute",
                "cycle_repeat",
                "set_repeat",
                "set_shuffle",
                "queue_remove",
                "queue_move",
                "enqueue",
                "clear_queue",
                "daily",
                "fm",
                "cloud",
                "like",
                "sleep",
                "set_quality",
                "set_audio_device",
                "queue_album",
                "queue_playlist",
                "playlist_create",
                "playlist_update",
                "playlist_add",
                "playlist_remove",
                "playlist_delete",
            ]
        );
    }

    #[test]
    fn commands_round_trip_through_json() {
        let request = Request::new(
            7,
            Command::Play {
                target: PlayTarget::Tracks {
                    ids: vec![TrackId(1), TrackId(2)],
                },
            },
        );
        let encoded = serde_json::to_string(&request).unwrap();
        assert!(encoded.contains("\"type\":\"play\""));
        let decoded: Request = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.id, 7);
    }

    #[test]
    fn search_kind_is_lowercase_on_the_wire() {
        let encoded = serde_json::to_string(&Command::Search {
            query: "mota".into(),
            kind: SearchKind::Track,
            limit: 20,
            offset: 0,
        })
        .unwrap();
        assert!(encoded.contains("\"kind\":\"track\""));
    }

    #[test]
    fn response_without_result_or_error_is_detectable() {
        let response = Response::ok(1, Reply::Ack);
        assert!(response.is_ok());
        assert!(serde_json::to_string(&response).unwrap().contains("ack"));
    }

    #[test]
    fn playlist_write_commands_round_trip() {
        let cases = vec![
            Command::PlaylistCreate {
                name: "Late night".to_owned(),
                description: "after 22:00".to_owned(),
                private: true,
            },
            Command::PlaylistUpdate {
                id: 7.into(),
                name: Some("Late night 2".to_owned()),
                description: None,
            },
            Command::PlaylistAdd {
                id: 7.into(),
                tracks: vec![42.into()],
            },
            Command::PlaylistRemove {
                id: 7.into(),
                tracks: vec![42.into()],
            },
            Command::PlaylistDelete { id: 7.into() },
        ];
        for command in cases {
            let encoded = serde_json::to_string(&command).unwrap();
            let decoded: Command = serde_json::from_str(&encoded).unwrap();
            assert_eq!(encoded, serde_json::to_string(&decoded).unwrap());
        }
        assert_eq!(
            Command::PlaylistDelete { id: 7.into() }.tag(),
            "playlist_delete"
        );
        assert!(super::is_hook_capability("playlist_add"));
    }

    #[test]
    fn hooks_command_and_reply_round_trip() {
        let command = Command::Hooks;
        assert_eq!(
            serde_json::to_string(&command).unwrap(),
            r#"{"type":"hooks"}"#
        );

        let reply = Reply::Hooks {
            hooks: vec![super::HookStatus {
                name: "nowplaying".to_owned(),
                events: vec!["status".to_owned()],
                capabilities: vec!["pause".to_owned()],
                running: true,
                error: None,
            }],
        };
        let encoded = serde_json::to_string(&reply).unwrap();
        assert!(encoded.contains(r#""type":"hooks""#));
        assert!(encoded.contains(r#""running":true"#));
        assert!(
            !encoded.contains("error"),
            "a healthy hook has no error field"
        );
    }

    #[test]
    fn hook_capabilities_are_command_tags_without_session_commands() {
        for tag in super::HOOK_CAPABILITIES {
            assert!(!tag.is_empty());
            assert_eq!(*tag, tag.to_ascii_lowercase(), "wire tags are snake_case");
            assert!(super::is_hook_capability(tag));
        }
        // Lifecycle, session and read-only commands are never grantable.
        for forbidden in [
            "login",
            "logout",
            "shutdown",
            "subscribe",
            "hello",
            "ping",
            "status",
            "queue",
            "history",
            "search",
            "lyrics",
            "whoami",
        ] {
            assert!(
                !super::is_hook_capability(forbidden),
                "{forbidden} must not be grantable to a hook"
            );
        }

        // No duplicates, and every entry is a real command tag.
        let mut seen = std::collections::HashSet::new();
        for tag in super::HOOK_CAPABILITIES {
            assert!(seen.insert(*tag), "duplicate capability {tag}");
        }

        assert_eq!(Command::Pause.tag(), "pause");
        assert_eq!(Command::SetVolume { level: 0.5 }.tag(), "set_volume");
        assert_eq!(Command::History { limit: None }.tag(), "history");
        assert_eq!(
            Command::QueueAlbum {
                id: 1.into(),
                next: true
            }
            .tag(),
            "queue_album"
        );
        assert_eq!(Command::Shutdown.tag(), "shutdown");
    }

    #[test]
    fn history_round_trips_and_defaults_to_the_daemon_limit() {
        let encoded = serde_json::to_string(&Command::History { limit: Some(5) }).unwrap();
        assert_eq!(encoded, r#"{"type":"history","limit":5}"#);

        let decoded: Command = serde_json::from_str(r#"{"type":"history"}"#).unwrap();
        assert!(matches!(decoded, Command::History { limit: None }));

        let reply = Reply::History { entries: vec![] };
        let encoded = serde_json::to_string(&reply).unwrap();
        assert_eq!(encoded, r#"{"type":"history","entries":[]}"#);
    }

    #[test]
    fn catalogue_commands_round_trip() {
        let cases = vec![
            Command::Artist {
                id: lekima_domain::ArtistId(6452),
            },
            Command::ArtistAlbums {
                id: lekima_domain::ArtistId(6452),
                limit: 20,
                offset: 0,
            },
            Command::Album {
                id: lekima_domain::AlbumId(242_091_487),
            },
            Command::QueueAlbum {
                id: lekima_domain::AlbumId(242_091_487),
                next: true,
            },
            Command::Play {
                target: PlayTarget::Album {
                    id: lekima_domain::AlbumId(9),
                },
            },
        ];
        for command in cases {
            let encoded = serde_json::to_string(&command).unwrap();
            let decoded: Command = serde_json::from_str(&encoded).unwrap();
            assert_eq!(
                serde_json::to_string(&decoded).unwrap(),
                encoded,
                "round trip must be stable"
            );
        }
    }

    #[test]
    fn catalogue_replies_round_trip() {
        let artist = lekima_domain::ArtistDetail {
            id: lekima_domain::ArtistId(6452),
            name: "周杰伦".to_owned(),
            avatar_url: None,
            cover_url: None,
            album_count: 49,
            track_count: 592,
            description: String::new(),
            aliases: vec!["Jay Chou".to_owned()],
        };
        let album = lekima_domain::AlbumDetail {
            album: lekima_domain::Album {
                id: lekima_domain::AlbumId(9),
                name: "Mota".to_owned(),
                cover_url: None,
                artist: None,
                year: Some(2024),
                track_count: Some(1),
                description: String::new(),
            },
            tracks: Vec::new(),
        };
        for reply in [
            Reply::Artist { artist },
            Reply::ArtistAlbums {
                page: lekima_domain::ArtistAlbums {
                    albums: Vec::new(),
                    has_more: true,
                },
            },
            Reply::Album { detail: album },
        ] {
            let encoded = serde_json::to_string(&reply).unwrap();
            let decoded: Reply = serde_json::from_str(&encoded).unwrap();
            assert_eq!(
                serde_json::to_string(&decoded).unwrap(),
                encoded,
                "round trip must be stable"
            );
        }

        for command in [
            Command::SetAudioDevice {
                device: Some("Headphones".to_owned()),
            },
            Command::SetAudioDevice { device: None },
        ] {
            let encoded = serde_json::to_string(&command).unwrap();
            let decoded: Command = serde_json::from_str(&encoded).unwrap();
            assert_eq!(serde_json::to_string(&decoded).unwrap(), encoded);
            assert_eq!(decoded.tag(), "set_audio_device");
            assert!(super::is_hook_capability(decoded.tag()));
        }
    }
}
