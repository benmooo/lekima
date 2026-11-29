//! Command line surface. This file is the contract with humans and agents:
//! names, flags and help text are API.

use std::{net::SocketAddr, path::PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use lekima_domain::Quality;

#[derive(Debug, Parser)]
#[command(
    name = "lekima",
    version,
    about = "NetEase Cloud Music in your terminal — vim-first, agent-native",
    long_about = "A keyboard-driven NetEase Cloud Music player.\n\n\
                  Playback is owned by a small background daemon, so music keeps \
                  playing after the TUI closes and every command works from scripts \
                  and code agents. Use --json for machine-readable output.",
    propagate_version = true
)]
pub struct Cli {
    /// Unix socket of the player daemon.
    #[arg(long, global = true, env = "LEKIMA_SOCKET", value_name = "PATH")]
    pub socket: Option<PathBuf>,

    /// Emit one JSON object instead of human-readable output.
    #[arg(long, global = true)]
    pub json: bool,

    /// Suppress non-essential output.
    #[arg(long, short, global = true)]
    pub quiet: bool,

    #[command(subcommand)]
    pub command: TopCommand,
}

#[derive(Debug, Subcommand)]
pub enum TopCommand {
    /// Open the interactive player.
    Tui {
        /// Launch directly into Zen Mode (reactive circular spectrum and radiating lyrics).
        #[arg(long)]
        zen: bool,
    },

    /// Serve a control API for phones and other devices.
    Serve {
        /// Serve the HTTP API (the only transport).
        #[arg(long)]
        http: bool,

        /// Address to bind; use `0.0.0.0:8787` to accept LAN connections.
        #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8787")]
        bind: SocketAddr,
    },

    /// Play a search query, track ids, or a playlist.
    Play {
        /// Search query, e.g. `lekima play bohemian rhapsody`.
        #[arg(value_name = "QUERY")]
        query: Vec<String>,

        /// Play specific track ids (repeatable).
        #[arg(long = "id", value_name = "ID")]
        ids: Vec<u64>,

        /// Play every track of a playlist.
        #[arg(long, value_name = "ID")]
        playlist: Option<u64>,
    },

    /// Pause playback.
    Pause,

    /// Resume playback.
    Resume,

    /// Toggle between playing and paused.
    Toggle,

    /// Stop playback and clear the current track.
    Stop,

    /// Play the next track.
    Next,

    /// Play the previous track.
    Prev,

    /// Seek to an absolute position or by a relative offset.
    Seek {
        /// `1:23`, `83`, `83s`, `+10s`, `-10s`, `2m`.
        #[arg(value_name = "POSITION", allow_hyphen_values = true)]
        position: String,
    },

    /// Show or change the volume.
    Volume {
        /// Percent (`70`, `70%`) or fraction (`0.7`).
        #[arg(value_name = "LEVEL")]
        level: Option<String>,

        /// Mute output.
        #[arg(long, conflicts_with = "unmute")]
        mute: bool,

        /// Unmute output.
        #[arg(long)]
        unmute: bool,
    },

    /// Daily recommendations.
    Daily {
        /// Start playing instead of listing.
        #[arg(long)]
        play: bool,
    },

    /// Personal FM controls.
    Fm {
        #[command(subcommand)]
        action: FmCommand,
    },

    /// Official charts.
    Toplist {
        #[command(subcommand)]
        action: ToplistCommand,
    },

    /// The account's music cloud.
    Cloud {
        #[arg(long, default_value_t = 100)]
        limit: u32,
        #[arg(long, default_value_t = 0)]
        offset: u32,
        /// Start playing instead of listing.
        #[arg(long)]
        play: bool,
    },

    /// Like the current or a specific track.
    Like {
        #[arg(long, value_name = "ID")]
        id: Option<u64>,
        /// Remove the like instead of adding it.
        #[arg(long)]
        unlike: bool,
    },

    /// The account's liked tracks.
    Liked {
        /// Start playing instead of listing.
        #[arg(long)]
        play: bool,
    },

    /// Inspect or modify the play queue.
    Queue {
        #[command(subcommand)]
        action: Option<QueueCommand>,
    },

    /// Search the catalogue.
    Search {
        #[arg(value_name = "QUERY", required = true)]
        query: Vec<String>,

        /// What to search for.
        #[arg(long, value_enum, default_value_t = Kind::Track)]
        kind: Kind,

        #[arg(long, default_value_t = 40)]
        limit: u32,

        #[arg(long, default_value_t = 0)]
        offset: u32,
    },

    /// List or open playlists.
    Playlist {
        #[command(subcommand)]
        action: PlaylistCommand,
    },

    /// Show an artist and their albums.
    Artist {
        #[command(subcommand)]
        action: ArtistCommand,
    },

    /// Show, play or queue an album.
    Album {
        #[command(subcommand)]
        action: AlbumCommand,
    },

    /// Print lyrics for a track (requires ncmapi 1.1).
    Lyrics {
        #[arg(long, value_name = "ID")]
        id: Option<u64>,
        /// Include translations when the provider has them.
        #[arg(long)]
        translate: bool,
    },

    /// Print public comments for a track.
    Comments {
        #[arg(long, value_name = "ID")]
        id: Option<u64>,
        #[arg(long, default_value_t = 20)]
        limit: u16,
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },

    /// Show configured plugin hooks and whether they are running.
    Hooks,

    /// Show what you have listened to, newest first.
    History {
        /// How many plays to show.
        #[arg(long, default_value_t = 50, value_name = "N")]
        limit: usize,
    },

    /// Stop (pause) playback after a delay. `30m`, `1h`, `90s`, `off`.
    Sleep {
        #[arg(value_name = "DURATION")]
        spec: String,
    },

    /// Show or set the streaming quality for subsequent tracks.
    Quality {
        #[arg(value_enum)]
        quality: Option<QualityArg>,
    },

    /// Show the current playback state.
    Status,

    /// Save a session cookie so the provider accepts requests.
    Login {
        /// File containing the cookie header; `-` reads stdin.
        #[arg(long, value_name = "PATH")]
        cookie_file: Option<PathBuf>,

        /// Sign in with a QR code.
        ///
        /// Opens the web player in a dedicated browser profile and captures the
        /// session automatically; falls back to a terminal QR code when no
        /// browser is installed or the browser flow is skipped.
        #[arg(long)]
        qr: bool,

        /// Skip the browser and print the QR code in the terminal.
        #[arg(long, requires = "qr")]
        no_browser: bool,
    },

    /// Remove the stored session.
    Logout,

    /// Show the signed-in account.
    Whoami,

    /// Internal: host macOS Now Playing and media keys.
    #[command(hide = true)]
    MediaHost,

    /// List audio output devices.
    Devices,

    /// Select an output device (`default` restores the system default).
    AudioDevice {
        #[arg(value_name = "NAME")]
        device: String,
    },

    /// Manage the persistent stream cache.
    Cache {
        #[command(subcommand)]
        action: CacheCommand,
    },

    /// List the available colour themes.
    Themes,

    /// Show or change interface preferences.
    ///
    /// Reports the effective theme, glyph set, density, motion policy and
    /// translation flag. Flags write through the same config as the TUI.
    Ui {
        /// Theme name from `lekima themes`, or `auto`.
        #[arg(long, value_name = "NAME")]
        theme: Option<String>,

        /// Glyph set: `unicode` or `ascii`.
        #[arg(long, value_name = "SET")]
        glyphs: Option<String>,

        /// Row rhythm: `compact` or `comfortable`.
        #[arg(long, value_name = "MODE")]
        density: Option<String>,

        /// Animation policy: `auto`, `full` or `reduced`.
        #[arg(long, value_name = "MODE")]
        motion: Option<String>,

        /// Lyrics offset in milliseconds, applied when the TUI starts.
        #[arg(long, value_name = "MS", allow_hyphen_values = true)]
        lyrics_offset: Option<i64>,

        /// Translated lyrics under the original: `on` or `off`.
        #[arg(long, alias = "lyrics-translation", value_name = "on|off")]
        translation: Option<String>,

        /// Zen Mode visualiser style: `disc`, `ring` or `orbit`.
        #[arg(long, value_name = "STYLE")]
        zen_style: Option<String>,
    },

    /// Run an MCP (Model Context Protocol) server over stdio.
    Mcp,

    /// Stream daemon events as newline-delimited JSON.
    Watch {
        /// Comma-separated kinds: status,queue,like. Default: all.
        #[arg(long, value_name = "KINDS")]
        events: Option<String>,
        /// Replay frames after this sequence number.
        #[arg(long)]
        since: Option<u64>,
    },

    /// Manage the background player daemon.
    Daemon {
        #[command(subcommand)]
        action: DaemonCommand,
    },

    /// Check installation, configuration, session and audio device.
    Doctor,

    /// Machine-readable command catalogue.
    Capabilities,

    /// Generate shell completions.
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[derive(Debug, Subcommand)]
pub enum CacheCommand {
    /// Show cache usage and limits.
    Status,
    /// Remove every cached stream.
    Clear,
    /// Set the capacity in MiB; the daemon restarts.
    Limit {
        #[arg(value_name = "MB")]
        mb: u64,
    },
    /// Enable the cache; the daemon restarts.
    On,
    /// Disable the cache; the daemon restarts.
    Off,
}

#[derive(Debug, Subcommand)]
pub enum FmCommand {
    /// Start the personal FM station.
    Start,
    /// Skip the current track.
    Next {
        /// Also remove it from the station.
        #[arg(long)]
        trash: bool,
    },
    /// Stop FM.
    Stop,
}

#[derive(Debug, Subcommand)]
pub enum ToplistCommand {
    /// List the official charts.
    List,
    /// Show a chart's tracks, optionally playing it.
    Show {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(long)]
        play: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum QueueCommand {
    /// List queued tracks.
    List,
    /// Append tracks to the queue.
    Add {
        #[arg(value_name = "QUERY")]
        query: Vec<String>,
        #[arg(long = "id", value_name = "ID")]
        ids: Vec<u64>,
        /// Insert after the current track instead of at the end.
        #[arg(long)]
        next: bool,
    },
    /// Remove a queued track by index.
    Remove {
        #[arg(value_name = "INDEX")]
        index: usize,
    },
    /// Move a queued track to a new index.
    Move {
        #[arg(value_name = "FROM")]
        from: usize,
        #[arg(value_name = "TO")]
        to: usize,
    },
    /// Remove everything from the queue.
    Clear,
}

#[derive(Debug, Subcommand)]
pub enum PlaylistCommand {
    /// List the signed-in user's playlists.
    List,
    /// Show the tracks of a playlist.
    Show {
        #[arg(value_name = "ID")]
        id: u64,
    },
    /// Create a playlist and print its id.
    Create {
        #[arg(value_name = "NAME")]
        name: String,
        #[arg(long, value_name = "TEXT")]
        description: Option<String>,
        /// Hide the playlist from the public profile.
        #[arg(long)]
        private: bool,
    },
    /// Rename a playlist.
    Rename {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(value_name = "NAME")]
        name: String,
    },
    /// Replace a playlist's description.
    Describe {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(value_name = "TEXT")]
        description: String,
    },
    /// Add tracks to a playlist by id.
    Add {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(long, value_name = "IDS", value_delimiter = ',', required = true)]
        ids: Vec<u64>,
    },
    /// Remove tracks from a playlist by id.
    Remove {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(long, value_name = "IDS", value_delimiter = ',', required = true)]
        ids: Vec<u64>,
    },
    /// Delete a playlist. Requires `--yes`.
    Delete {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ArtistCommand {
    /// Show an artist profile: counts, aliases and biography.
    Show {
        #[arg(value_name = "ID")]
        id: u64,
    },
    /// List an artist's albums, newest first.
    Albums {
        #[arg(value_name = "ID")]
        id: u64,
        #[arg(long, default_value_t = 20)]
        limit: u32,
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },
}

#[derive(Debug, Subcommand)]
pub enum AlbumCommand {
    /// Show an album's metadata and track list.
    Show {
        #[arg(value_name = "ID")]
        id: u64,
    },
    /// Replace the queue with the album and start playing.
    Play {
        #[arg(value_name = "ID")]
        id: u64,
    },
    /// Append the album to the queue.
    Queue {
        #[arg(value_name = "ID")]
        id: u64,
        /// Insert directly after the current track.
        #[arg(long)]
        next: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum DaemonCommand {
    /// Start the daemon in the background.
    Start,
    /// Stop the daemon.
    Stop,
    /// Report whether the daemon is running.
    Status,
    /// Run in the foreground (internal; used by autostart).
    Run {
        /// Detach from the terminal and log to file.
        #[arg(long)]
        detached: bool,
    },
    /// Print the tail of the daemon log.
    Logs {
        #[arg(long, default_value_t = 40)]
        lines: usize,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum QualityArg {
    Standard,
    Higher,
    Exhigh,
    Lossless,
}

impl From<QualityArg> for Quality {
    fn from(value: QualityArg) -> Self {
        match value {
            QualityArg::Standard => Self::Standard,
            QualityArg::Higher => Self::Higher,
            QualityArg::Exhigh => Self::Exhigh,
            QualityArg::Lossless => Self::Lossless,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Kind {
    /// Every catalogue kind, merged.
    All,
    Track,
    Album,
    Artist,
    Playlist,
}

impl From<Kind> for lekima_domain::SearchKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::All => Self::All,
            Kind::Track => Self::Track,
            Kind::Album => Self::Album,
            Kind::Artist => Self::Artist,
            Kind::Playlist => Self::Playlist,
        }
    }
}
