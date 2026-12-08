//! Visual language.
//!
//! The TUI deliberately avoids the boxed-widget look of the archived Go player.
//! It reads like a console: a single HUD line, a rule, a dense list, and a
//! command bar. Colour is an accent, not a decoration — dim text carries
//! structure, neon marks state.
//!
//! See `docs/sprint-2/tui-visual-design.md` for the rationale.

use ratatui::style::Color;

/// Canonical theme names, in settings-cycle order.
pub const THEMES: [&str; 18] = [
    "system",
    "cyber",
    "amber",
    "mono",
    "dracula",
    "gruvbox",
    "nord",
    "synthwave",
    "matrix",
    "solarized",
    "tokyonight",
    "catppuccin",
    "light",
    "solarized-light",
    "catppuccin-latte",
    "gruvbox-light",
    "tokyonight-day",
    "rose-pine-dawn",
];

/// Glyph set: block-drawing for modern terminals, ASCII for stripped-down ones.
#[derive(Debug, Clone, Copy)]
pub struct Glyphs {
    pub ascii: bool,
    pub active: &'static str,
    pub playing: &'static str,
    pub paused: &'static str,
    pub stopped: &'static str,
    pub meter_full: &'static str,
    pub meter_empty: &'static str,
    pub rule: &'static str,
    pub divider: &'static str,
    pub separator: &'static str,
    pub hud_separator: &'static str,
    pub wave: [&'static str; 8],
    pub liked: &'static str,
    /// A play that covered enough of the track to count as completed.
    pub completed: &'static str,
    pub cursor: &'static str,
    pub loading: &'static str,
    pub spinner: [&'static str; 4],
    pub ellipsis: &'static str,
    pub enter: &'static str,
    pub reply: &'static str,
    pub more: &'static str,
    pub progress_full: &'static str,
    pub progress_empty: &'static str,
    /// Bytes that are local but not yet played. Distinct from the played rail
    /// so the state survives `NO_COLOR`.
    pub progress_buffered: &'static str,
    pub progress_head: &'static str,
    pub repeat: &'static str,
    pub shuffle: &'static str,
    pub sleep: &'static str,
    // Catalogue and pane identity. One glyph per concept, reused everywhere the
    // concept appears (rail, sidebar, pane title, hints).
    pub tracks: &'static str,
    pub albums: &'static str,
    pub artists: &'static str,
    pub playlists: &'static str,
    pub queue: &'static str,
    pub lyrics: &'static str,
    pub history: &'static str,
    pub daily: &'static str,
    pub fm: &'static str,
    pub charts: &'static str,
    pub cloud: &'static str,
}

impl Glyphs {
    pub const UNICODE: Self = Self {
        ascii: false,
        active: "▌",
        playing: "▶",
        paused: "‖",
        stopped: "■",
        meter_full: "█",
        meter_empty: "░",
        rule: "─",
        divider: "│",
        separator: "·",
        hud_separator: "┃",
        wave: ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"],
        liked: "♥",
        completed: "✓",
        cursor: "▌",
        loading: "◌",
        spinner: ["◐", "◓", "◑", "◒"],
        ellipsis: "…",
        enter: "⏎",
        reply: "↳",
        more: "↓",
        progress_full: "━",
        progress_empty: "─",
        progress_buffered: "┄",
        progress_head: "●",
        repeat: "⟲",
        shuffle: "⇄",
        sleep: "☾",
        tracks: "♪",
        albums: "▣",
        artists: "☺",
        playlists: "≡",
        queue: "≣",
        lyrics: "♫",
        history: "↺",
        daily: "☀",
        fm: "◉",
        charts: "▲",
        cloud: "☁",
    };

    pub const ASCII: Self = Self {
        ascii: true,
        active: ">",
        playing: ">",
        paused: "||",
        stopped: "[]",
        meter_full: "#",
        meter_empty: "-",
        rule: "-",
        divider: "|",
        separator: "|",
        hud_separator: "|",
        wave: [" ", ".", ":", "-", "=", "+", "*", "#"],
        liked: "*",
        completed: "*",
        cursor: "_",
        loading: "~",
        spinner: ["|", "/", "-", "\\"],
        ellipsis: "...",
        enter: "Enter",
        reply: "->",
        more: "v",
        progress_full: "=",
        progress_empty: "-",
        progress_buffered: ".",
        progress_head: ">",
        repeat: "R",
        shuffle: "S",
        sleep: "Z",
        tracks: "t",
        albums: "a",
        artists: "r",
        playlists: "p",
        queue: "q",
        lyrics: "l",
        history: "h",
        daily: "d",
        fm: "f",
        charts: "c",
        cloud: "o",
    };

    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "ascii" => Self::ASCII,
            _ => Self::UNICODE,
        }
    }
}

/// Vertical rhythm of tables and lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    #[default]
    Compact,
    Comfortable,
}

impl Density {
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "comfortable" | "relaxed" | "roomy" => Self::Comfortable,
            _ => Self::Compact,
        }
    }
}

/// Animation policy. `Auto` follows the terminal (`TERM=dumb`, CI).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Auto,
    Full,
    Reduced,
}

impl Motion {
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "full" => Self::Full,
            "reduced" | "none" | "off" => Self::Reduced,
            _ => Self::Auto,
        }
    }

    /// Resolves `Auto` against the environment.
    #[must_use]
    pub fn resolve(self, quiescent: bool) -> Self {
        match self {
            Self::Auto if quiescent => Self::Reduced,
            Self::Auto => Self::Full,
            other => other,
        }
    }

    #[must_use]
    pub fn is_reduced(self) -> bool {
        matches!(self, Self::Reduced)
    }
}

/// Terminal colour capability.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ColorMode {
    #[default]
    Truecolor,
    Ansi256,
    Ansi16,
    Mono,
}

impl ColorMode {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "truecolor" | "24bit" | "full" => Some(Self::Truecolor),
            "256" | "ansi256" => Some(Self::Ansi256),
            "16" | "ansi16" | "ansi" => Some(Self::Ansi16),
            "mono" | "none" | "off" => Some(Self::Mono),
            _ => None,
        }
    }

    /// `NO_COLOR` forces mono; otherwise `LEKIMA_COLOR` names the capability.
    /// Without either, `COLORTERM`/`TERM` decide and an unknown or dumb
    /// terminal falls back to mono.
    #[must_use]
    pub fn from_env() -> Self {
        if std::env::var_os("NO_COLOR").is_some() {
            return Self::Mono;
        }
        if let Ok(value) = std::env::var("LEKIMA_COLOR")
            && let Some(mode) = Self::from_name(&value)
        {
            return mode;
        }
        let colorterm = std::env::var("COLORTERM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if colorterm.contains("truecolor") || colorterm.contains("24bit") {
            return Self::Truecolor;
        }
        if colorterm.contains("256") {
            return Self::Ansi256;
        }
        let term = std::env::var("TERM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if term.contains("256color") {
            Self::Ansi256
        } else if term == "dumb" {
            Self::Mono
        } else {
            // An unset or unknown TERM says nothing about colour; assume the
            // palette is displayable rather than silently going monochrome.
            Self::Truecolor
        }
    }
}

/// Nearest xterm-256 index for an RGB colour (6×6×6 cube, else grey ramp).
fn rgb_to_256(red: u8, green: u8, blue: u8) -> u8 {
    if red == green && green == blue {
        if red < 8 {
            return 16;
        }
        if red > 238 {
            return 231;
        }
        return 232 + (red - 8) / 10;
    }
    let step = |value: u8| -> u8 {
        match value {
            0..=47 => 0,
            48..=114 => 1,
            115..=154 => 2,
            155..=194 => 3,
            195..=234 => 4,
            _ => 5,
        }
    };
    16 + 36 * step(red) + 6 * step(green) + step(blue)
}

/// Best-effort 16-colour approximation: keep hue, lose the neon.
fn rgb_to_16(red: u8, green: u8, blue: u8) -> Color {
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    if max.saturating_sub(min) < 24 {
        return if max < 96 {
            Color::Black
        } else if max < 180 {
            Color::Gray
        } else {
            Color::White
        };
    }
    let bright = max >= 160;
    let index = match (red >= max / 2, green >= max / 2, blue >= max / 2) {
        (true, false, false) => 1,
        (false, true, false) => 2,
        (true, true, false) => 3,
        (false, false, true) => 4,
        (true, false, true) => 5,
        (false, true, true) => 6,
        _ => 7,
    };
    match (index, bright) {
        (1, false) => Color::Red,
        (2, false) => Color::Green,
        (3, false) => Color::Yellow,
        (4, false) => Color::Blue,
        (5, false) => Color::Magenta,
        (6, false) => Color::Cyan,
        (7, false) => Color::Gray,
        (1, true) => Color::LightRed,
        (2, true) => Color::LightGreen,
        (3, true) => Color::LightYellow,
        (4, true) => Color::LightBlue,
        (5, true) => Color::LightMagenta,
        (6, true) => Color::LightCyan,
        _ => Color::White,
    }
}

/// Colours and accents for one visual theme.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    /// Primary neon: playing state, selection marker, active border.
    pub accent: Color,
    /// Secondary neon: metadata, labels, the queue counter.
    pub accent_alt: Color,
    /// Warning/hot accent: errors, likes, destructive confirmations.
    pub hot: Color,
    /// Caution accent: paused state, transient notices.
    pub warn: Color,
    pub text: Color,
    pub muted: Color,
    pub dim: Color,
    /// The palette's design background. Not painted unless the user opts into
    /// a solid ground; it exists so contrast is measurable in tests.
    pub ground: Color,
    /// Selected row background/foreground.
    pub selection_bg: Color,
    pub selection_fg: Color,
    /// Focused panel headers and the rule under the HUD.
    pub panel: Color,
    /// Overlay borders.
    pub overlay: Color,
    /// Mode badge background/foreground.
    pub badge_bg: Color,
    pub badge_fg: Color,
    /// Progress and volume meter.
    pub meter_full: Color,
    pub meter_empty: Color,
    pub glyphs: Glyphs,
    pub density: Density,
    /// Animation policy; `Reduced` freezes spinners and hides the spectrum.
    pub motion: Motion,
}

/// WCAG 2.x relative luminance of an 8-bit RGB colour.
fn relative_luminance(red: u8, green: u8, blue: u8) -> f64 {
    fn channel(value: u8) -> f64 {
        let value = f64::from(value) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.212_6 * channel(red) + 0.715_2 * channel(green) + 0.072_2 * channel(blue)
}

/// WCAG 2.x contrast ratio between two colours.
///
/// Returns `None` for palette-independent colours such as [`Color::Reset`],
/// whose real value depends on the terminal. The theme contract is therefore
/// checked against [`Theme::ground`] rather than the screen.
#[must_use]
pub fn contrast_ratio(foreground: Color, background: Color) -> Option<f64> {
    let (Color::Rgb(fr, fg, fb), Color::Rgb(br, bg, bb)) = (foreground, background) else {
        return None;
    };
    let foreground = relative_luminance(fr, fg, fb);
    let background = relative_luminance(br, bg, bb);
    let (lighter, darker) = if foreground >= background {
        (foreground, background)
    } else {
        (background, foreground)
    };
    Some((lighter + 0.05) / (darker + 0.05))
}

impl Theme {
    /// Spring-green / cyan / magenta, on the terminal's own background.
    #[must_use]
    pub const fn cyber() -> Self {
        Self {
            accent: Color::Rgb(0, 255, 156),
            accent_alt: Color::Rgb(0, 229, 255),
            hot: Color::Rgb(255, 46, 136),
            warn: Color::Rgb(255, 176, 0),
            text: Color::Rgb(200, 214, 229),
            muted: Color::Rgb(132, 148, 165),
            dim: Color::Rgb(45, 55, 64),
            ground: Color::Rgb(5, 7, 10),
            selection_bg: Color::Rgb(0, 62, 52),
            selection_fg: Color::Rgb(210, 255, 240),
            panel: Color::Rgb(0, 169, 138),
            overlay: Color::Rgb(255, 46, 136),
            badge_bg: Color::Rgb(0, 255, 156),
            badge_fg: Color::Rgb(0, 0, 0),
            meter_full: Color::Rgb(0, 255, 156),
            meter_empty: Color::Rgb(42, 54, 62),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Amber phosphor, for people who miss their VT220.
    #[must_use]
    pub const fn amber() -> Self {
        Self {
            accent: Color::Rgb(255, 176, 0),
            accent_alt: Color::Rgb(255, 214, 102),
            hot: Color::Rgb(255, 90, 31),
            warn: Color::Rgb(255, 214, 102),
            text: Color::Rgb(226, 206, 170),
            muted: Color::Rgb(140, 118, 82),
            dim: Color::Rgb(58, 48, 34),
            ground: Color::Rgb(12, 8, 4),
            selection_bg: Color::Rgb(66, 44, 0),
            selection_fg: Color::Rgb(255, 236, 190),
            panel: Color::Rgb(184, 128, 0),
            overlay: Color::Rgb(255, 90, 31),
            badge_bg: Color::Rgb(255, 176, 0),
            badge_fg: Color::Rgb(0, 0, 0),
            meter_full: Color::Rgb(255, 176, 0),
            meter_empty: Color::Rgb(52, 44, 32),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// No colour at all: structure is carried by weight and glyphs.
    #[must_use]
    pub const fn mono() -> Self {
        Self {
            accent: Color::White,
            accent_alt: Color::Gray,
            hot: Color::White,
            warn: Color::Gray,
            text: Color::White,
            muted: Color::Gray,
            dim: Color::DarkGray,
            ground: Color::Reset,
            selection_bg: Color::White,
            selection_fg: Color::Black,
            panel: Color::Gray,
            overlay: Color::White,
            badge_bg: Color::White,
            badge_fg: Color::Black,
            meter_full: Color::White,
            meter_empty: Color::DarkGray,
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// The terminal's own palette: default foreground/background plus the ANSI
    /// colours, so the TUI matches whatever colour scheme the terminal (and the
    /// operating system behind it) is already using.
    ///
    /// No RGB values are baked in. Text and ground use [`Color::Reset`], and the
    /// selection is reverse video, so a light or dark terminal keeps its own
    /// contrast. This is the closest thing to OpenCode's `system` theme: the
    /// application inherits the host's colours instead of imposing a palette.
    #[must_use]
    pub const fn system() -> Self {
        Self {
            accent: Color::Cyan,
            accent_alt: Color::Blue,
            hot: Color::Red,
            warn: Color::Yellow,
            text: Color::Reset,
            muted: Color::DarkGray,
            dim: Color::DarkGray,
            ground: Color::Reset,
            selection_bg: Color::Reset,
            selection_fg: Color::Reset,
            panel: Color::Cyan,
            overlay: Color::Red,
            badge_bg: Color::Cyan,
            badge_fg: Color::Black,
            meter_full: Color::Cyan,
            meter_empty: Color::DarkGray,
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// True when the selection should be drawn as reverse video rather than a
    /// fixed background, so it stays legible on any terminal palette.
    #[must_use]
    pub fn selection_is_reversed(self) -> bool {
        self.selection_fg == Color::Reset && self.selection_bg == Color::Reset
    }

    /// Light terminal: dark text and muted fills, for light backgrounds.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            accent: Color::Rgb(0, 121, 107),
            accent_alt: Color::Rgb(21, 101, 192),
            hot: Color::Rgb(194, 24, 91),
            warn: Color::Rgb(179, 71, 0),
            text: Color::Rgb(26, 32, 39),
            muted: Color::Rgb(82, 96, 109),
            dim: Color::Rgb(138, 148, 160),
            ground: Color::Rgb(255, 255, 255),
            selection_bg: Color::Rgb(204, 232, 226),
            selection_fg: Color::Rgb(11, 31, 27),
            panel: Color::Rgb(0, 105, 92),
            overlay: Color::Rgb(194, 24, 91),
            badge_bg: Color::Rgb(0, 105, 92),
            badge_fg: Color::Rgb(255, 255, 255),
            meter_full: Color::Rgb(0, 121, 107),
            meter_empty: Color::Rgb(215, 222, 229),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Dracula: violet ground, green/cyan/pink accents.
    #[must_use]
    pub const fn dracula() -> Self {
        Self {
            accent: Color::Rgb(80, 250, 123),
            accent_alt: Color::Rgb(139, 233, 253),
            hot: Color::Rgb(255, 121, 198),
            warn: Color::Rgb(241, 250, 140),
            text: Color::Rgb(248, 248, 242),
            muted: Color::Rgb(154, 164, 207),
            dim: Color::Rgb(68, 71, 90),
            ground: Color::Rgb(40, 42, 54),
            selection_bg: Color::Rgb(68, 71, 90),
            selection_fg: Color::Rgb(248, 248, 242),
            panel: Color::Rgb(189, 147, 249),
            overlay: Color::Rgb(255, 121, 198),
            badge_bg: Color::Rgb(80, 250, 123),
            badge_fg: Color::Rgb(40, 42, 54),
            meter_full: Color::Rgb(80, 250, 123),
            meter_empty: Color::Rgb(68, 71, 90),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Gruvbox: warm retro palette.
    #[must_use]
    pub const fn gruvbox() -> Self {
        Self {
            accent: Color::Rgb(184, 187, 38),
            accent_alt: Color::Rgb(131, 165, 152),
            hot: Color::Rgb(255, 123, 102),
            warn: Color::Rgb(250, 189, 47),
            text: Color::Rgb(235, 219, 178),
            muted: Color::Rgb(168, 153, 132),
            dim: Color::Rgb(80, 73, 69),
            ground: Color::Rgb(40, 40, 40),
            selection_bg: Color::Rgb(60, 56, 54),
            selection_fg: Color::Rgb(251, 241, 199),
            panel: Color::Rgb(215, 153, 33),
            overlay: Color::Rgb(251, 73, 52),
            badge_bg: Color::Rgb(184, 187, 38),
            badge_fg: Color::Rgb(40, 40, 40),
            meter_full: Color::Rgb(184, 187, 38),
            meter_empty: Color::Rgb(60, 56, 54),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Nord: arctic blues and frost.
    #[must_use]
    pub const fn nord() -> Self {
        Self {
            accent: Color::Rgb(163, 190, 140),
            accent_alt: Color::Rgb(136, 192, 208),
            hot: Color::Rgb(224, 154, 136),
            warn: Color::Rgb(235, 203, 139),
            text: Color::Rgb(216, 222, 233),
            muted: Color::Rgb(129, 161, 193),
            dim: Color::Rgb(76, 86, 106),
            ground: Color::Rgb(46, 52, 64),
            selection_bg: Color::Rgb(67, 76, 94),
            selection_fg: Color::Rgb(236, 239, 244),
            panel: Color::Rgb(129, 161, 193),
            overlay: Color::Rgb(191, 97, 106),
            badge_bg: Color::Rgb(163, 190, 140),
            badge_fg: Color::Rgb(46, 52, 64),
            meter_full: Color::Rgb(136, 192, 208),
            meter_empty: Color::Rgb(67, 76, 94),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Synthwave: magenta and electric cyan.
    #[must_use]
    pub const fn synthwave() -> Self {
        Self {
            accent: Color::Rgb(0, 240, 255),
            accent_alt: Color::Rgb(255, 46, 136),
            hot: Color::Rgb(255, 46, 136),
            warn: Color::Rgb(255, 204, 0),
            text: Color::Rgb(240, 230, 255),
            muted: Color::Rgb(157, 123, 216),
            dim: Color::Rgb(59, 42, 90),
            ground: Color::Rgb(26, 11, 46),
            selection_bg: Color::Rgb(42, 27, 74),
            selection_fg: Color::Rgb(255, 255, 255),
            panel: Color::Rgb(185, 103, 255),
            overlay: Color::Rgb(255, 46, 136),
            badge_bg: Color::Rgb(255, 46, 136),
            badge_fg: Color::Rgb(0, 0, 0),
            meter_full: Color::Rgb(0, 240, 255),
            meter_empty: Color::Rgb(42, 27, 74),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Matrix: phosphor green on black.
    #[must_use]
    pub const fn matrix() -> Self {
        Self {
            accent: Color::Rgb(0, 255, 65),
            accent_alt: Color::Rgb(0, 204, 51),
            hot: Color::Rgb(255, 85, 85),
            warn: Color::Rgb(255, 255, 85),
            text: Color::Rgb(184, 255, 192),
            muted: Color::Rgb(77, 143, 90),
            dim: Color::Rgb(18, 61, 28),
            ground: Color::Rgb(0, 0, 0),
            selection_bg: Color::Rgb(10, 61, 24),
            selection_fg: Color::Rgb(216, 255, 221),
            panel: Color::Rgb(0, 170, 51),
            overlay: Color::Rgb(255, 85, 85),
            badge_bg: Color::Rgb(0, 255, 65),
            badge_fg: Color::Rgb(0, 0, 0),
            meter_full: Color::Rgb(0, 255, 65),
            meter_empty: Color::Rgb(18, 61, 28),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Solarized Dark.
    #[must_use]
    pub const fn solarized() -> Self {
        Self {
            accent: Color::Rgb(181, 137, 0),
            accent_alt: Color::Rgb(42, 161, 152),
            hot: Color::Rgb(240, 113, 103),
            warn: Color::Rgb(224, 160, 48),
            text: Color::Rgb(147, 161, 161),
            muted: Color::Rgb(147, 161, 161),
            dim: Color::Rgb(7, 54, 66),
            ground: Color::Rgb(0, 43, 54),
            selection_bg: Color::Rgb(7, 54, 66),
            selection_fg: Color::Rgb(238, 232, 213),
            panel: Color::Rgb(79, 168, 232),
            overlay: Color::Rgb(220, 50, 47),
            badge_bg: Color::Rgb(181, 137, 0),
            badge_fg: Color::Rgb(0, 43, 54),
            meter_full: Color::Rgb(42, 161, 152),
            meter_empty: Color::Rgb(7, 54, 66),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Tokyo Night.
    #[must_use]
    pub const fn tokyonight() -> Self {
        Self {
            accent: Color::Rgb(158, 206, 106),
            accent_alt: Color::Rgb(122, 162, 247),
            hot: Color::Rgb(247, 118, 142),
            warn: Color::Rgb(224, 175, 104),
            text: Color::Rgb(192, 202, 245),
            muted: Color::Rgb(138, 147, 192),
            dim: Color::Rgb(41, 46, 66),
            ground: Color::Rgb(26, 27, 38),
            selection_bg: Color::Rgb(47, 53, 73),
            selection_fg: Color::Rgb(192, 202, 245),
            panel: Color::Rgb(187, 154, 247),
            overlay: Color::Rgb(247, 118, 142),
            badge_bg: Color::Rgb(122, 162, 247),
            badge_fg: Color::Rgb(26, 27, 38),
            meter_full: Color::Rgb(122, 162, 247),
            meter_empty: Color::Rgb(41, 46, 66),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Catppuccin Mocha.
    #[must_use]
    pub const fn catppuccin() -> Self {
        Self {
            accent: Color::Rgb(166, 227, 161),
            accent_alt: Color::Rgb(137, 180, 250),
            hot: Color::Rgb(243, 139, 168),
            warn: Color::Rgb(249, 226, 175),
            text: Color::Rgb(205, 214, 244),
            muted: Color::Rgb(149, 154, 175),
            dim: Color::Rgb(49, 50, 68),
            ground: Color::Rgb(30, 30, 46),
            selection_bg: Color::Rgb(69, 71, 90),
            selection_fg: Color::Rgb(205, 214, 244),
            panel: Color::Rgb(203, 166, 247),
            overlay: Color::Rgb(243, 139, 168),
            badge_bg: Color::Rgb(166, 227, 161),
            badge_fg: Color::Rgb(30, 30, 46),
            meter_full: Color::Rgb(137, 180, 250),
            meter_empty: Color::Rgb(49, 50, 68),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Solarized Light: warm cream ground with crisp solarized inks.
    #[must_use]
    pub const fn solarized_light() -> Self {
        Self {
            accent: Color::Rgb(33, 138, 130),
            accent_alt: Color::Rgb(24, 105, 166),
            hot: Color::Rgb(196, 42, 39),
            warn: Color::Rgb(140, 102, 0),
            text: Color::Rgb(88, 110, 117),
            muted: Color::Rgb(88, 110, 117),
            dim: Color::Rgb(147, 161, 161),
            ground: Color::Rgb(253, 246, 227),
            selection_bg: Color::Rgb(238, 232, 213),
            selection_fg: Color::Rgb(7, 54, 66),
            panel: Color::Rgb(24, 105, 166),
            overlay: Color::Rgb(196, 42, 39),
            badge_bg: Color::Rgb(20, 114, 107),
            badge_fg: Color::Rgb(253, 246, 227),
            meter_full: Color::Rgb(33, 138, 130),
            meter_empty: Color::Rgb(238, 232, 213),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Catppuccin Latte: soft off-white ground with pastel-inspired inks.
    #[must_use]
    pub const fn catppuccin_latte() -> Self {
        Self {
            accent: Color::Rgb(56, 148, 36),
            accent_alt: Color::Rgb(26, 93, 224),
            hot: Color::Rgb(210, 15, 57),
            warn: Color::Rgb(158, 92, 0),
            text: Color::Rgb(76, 79, 105),
            muted: Color::Rgb(92, 95, 119),
            dim: Color::Rgb(156, 160, 176),
            ground: Color::Rgb(239, 241, 245),
            selection_bg: Color::Rgb(204, 208, 218),
            selection_fg: Color::Rgb(76, 79, 105),
            panel: Color::Rgb(136, 57, 239),
            overlay: Color::Rgb(210, 15, 57),
            badge_bg: Color::Rgb(45, 128, 30),
            badge_fg: Color::Rgb(255, 255, 255),
            meter_full: Color::Rgb(26, 93, 224),
            meter_empty: Color::Rgb(204, 208, 218),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Gruvbox Light: warm parchment ground with retro earthy inks.
    #[must_use]
    pub const fn gruvbox_light() -> Self {
        Self {
            accent: Color::Rgb(121, 116, 14),
            accent_alt: Color::Rgb(7, 102, 120),
            hot: Color::Rgb(157, 0, 6),
            warn: Color::Rgb(148, 92, 10),
            text: Color::Rgb(60, 56, 54),
            muted: Color::Rgb(102, 92, 84),
            dim: Color::Rgb(168, 153, 132),
            ground: Color::Rgb(251, 241, 199),
            selection_bg: Color::Rgb(235, 219, 178),
            selection_fg: Color::Rgb(40, 40, 40),
            panel: Color::Rgb(175, 58, 3),
            overlay: Color::Rgb(157, 0, 6),
            badge_bg: Color::Rgb(7, 102, 120),
            badge_fg: Color::Rgb(251, 241, 199),
            meter_full: Color::Rgb(121, 116, 14),
            meter_empty: Color::Rgb(213, 196, 161),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Tokyo Night Day: cool crisp daylight ground with vivid cobalt inks.
    #[must_use]
    pub const fn tokyonight_day() -> Self {
        Self {
            accent: Color::Rgb(88, 117, 57),
            accent_alt: Color::Rgb(41, 91, 181),
            hot: Color::Rgb(186, 26, 74),
            warn: Color::Rgb(118, 88, 44),
            text: Color::Rgb(52, 59, 88),
            muted: Color::Rgb(86, 95, 137),
            dim: Color::Rgb(150, 156, 176),
            ground: Color::Rgb(225, 226, 231),
            selection_bg: Color::Rgb(196, 200, 218),
            selection_fg: Color::Rgb(34, 38, 58),
            panel: Color::Rgb(120, 71, 189),
            overlay: Color::Rgb(186, 26, 74),
            badge_bg: Color::Rgb(41, 91, 181),
            badge_fg: Color::Rgb(255, 255, 255),
            meter_full: Color::Rgb(41, 91, 181),
            meter_empty: Color::Rgb(196, 200, 218),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Rosé Pine Dawn: warm rosy paper with muted pine and berry inks.
    #[must_use]
    pub const fn rose_pine_dawn() -> Self {
        Self {
            accent: Color::Rgb(40, 105, 131),
            accent_alt: Color::Rgb(52, 114, 125),
            hot: Color::Rgb(168, 72, 100),
            warn: Color::Rgb(152, 86, 10),
            text: Color::Rgb(87, 82, 121),
            muted: Color::Rgb(108, 103, 138),
            dim: Color::Rgb(152, 147, 165),
            ground: Color::Rgb(250, 244, 237),
            selection_bg: Color::Rgb(242, 233, 222),
            selection_fg: Color::Rgb(87, 82, 121),
            panel: Color::Rgb(118, 92, 148),
            overlay: Color::Rgb(168, 72, 100),
            badge_bg: Color::Rgb(40, 105, 131),
            badge_fg: Color::Rgb(250, 244, 237),
            meter_full: Color::Rgb(40, 105, 131),
            meter_empty: Color::Rgb(223, 218, 217),
            glyphs: Glyphs::UNICODE,
            density: Density::Compact,
            motion: Motion::Auto,
        }
    }

    /// Applies a configured animation policy. `LEKIMA_MOTION` wins.
    #[must_use]
    pub fn with_motion(mut self, spec: &str) -> Self {
        let requested = std::env::var("LEKIMA_MOTION")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map_or_else(
                || Motion::from_name(spec),
                |value| Motion::from_name(&value),
            );
        self.motion = requested.resolve(quiescent_terminal());
        self
    }

    /// Downgrades every RGB colour to the terminal's capability. `Mono`
    /// returns the monochrome palette with the caller's glyphs and density.
    #[must_use]
    pub fn with_color_mode(self, mode: ColorMode) -> Self {
        let map = |color: Color| match mode {
            ColorMode::Truecolor => color,
            ColorMode::Ansi256 => match color {
                Color::Rgb(red, green, blue) => Color::Indexed(rgb_to_256(red, green, blue)),
                other => other,
            },
            ColorMode::Ansi16 => match color {
                Color::Rgb(red, green, blue) => rgb_to_16(red, green, blue),
                other => other,
            },
            ColorMode::Mono => color,
        };
        if mode == ColorMode::Mono {
            let mut mono = Self::mono();
            mono.glyphs = self.glyphs;
            mono.density = self.density;
            mono.motion = self.motion;
            return mono;
        }
        Self {
            accent: map(self.accent),
            accent_alt: map(self.accent_alt),
            hot: map(self.hot),
            warn: map(self.warn),
            text: map(self.text),
            muted: map(self.muted),
            dim: map(self.dim),
            ground: map(self.ground),
            selection_bg: map(self.selection_bg),
            selection_fg: map(self.selection_fg),
            panel: map(self.panel),
            overlay: map(self.overlay),
            badge_bg: map(self.badge_bg),
            badge_fg: map(self.badge_fg),
            meter_full: map(self.meter_full),
            meter_empty: map(self.meter_empty),
            ..self
        }
    }

    /// Resolves the configured theme, glyph set and density.
    ///
    /// Precedence: `NO_COLOR` (mono) > `LEKIMA_THEME` > the configured theme.
    /// `auto` picks the light palette when `COLORFGBG` reports a light
    /// background and `cyber` otherwise; `system` defers to the terminal's own
    /// foreground, background and ANSI palette.
    #[must_use]
    pub fn resolve(name: &str, glyphs: &str, density: &str) -> Self {
        let env = std::env::var("LEKIMA_THEME").ok();
        let auto_light = std::env::var("COLORFGBG")
            .ok()
            .and_then(|value| value.rsplit(';').next()?.parse::<u8>().ok())
            .is_some_and(|background| background >= 7);
        let mut theme = Self::resolve_with(
            name,
            glyphs,
            density,
            env.as_deref(),
            std::env::var_os("NO_COLOR").is_some(),
            auto_light,
        );
        theme.motion = Motion::from_name(
            &std::env::var("LEKIMA_MOTION").unwrap_or_else(|_| "auto".to_owned()),
        )
        .resolve(quiescent_terminal());
        theme.with_color_mode(ColorMode::from_env())
    }

    /// Pure resolver used by tests and by [`Self::resolve`].
    #[must_use]
    pub fn resolve_with(
        name: &str,
        glyphs: &str,
        density: &str,
        env_name: Option<&str>,
        no_color: bool,
        auto_light: bool,
    ) -> Self {
        let mut theme = if no_color {
            Self::mono()
        } else {
            let requested = env_name
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or(name)
                .trim()
                .to_ascii_lowercase();
            match requested.as_str() {
                "auto" if auto_light => Self::light(),
                "auto" => Self::cyber(),
                "default" => Self::system(),
                "cyber" => Self::cyber(),
                "light" | "light-terminal" => Self::light(),
                "dark" | "dark-terminal" => Self::cyber(),
                "amber" => Self::amber(),
                "mono" | "none" | "monochrome" => Self::mono(),
                "system" | "terminal" | "native" => Self::system(),
                "dracula" => Self::dracula(),
                "gruvbox" | "gruv" => Self::gruvbox(),
                "nord" => Self::nord(),
                "synthwave" | "synth" => Self::synthwave(),
                "matrix" => Self::matrix(),
                "solarized" | "solarized-dark" => Self::solarized(),
                "solarized-light" => Self::solarized_light(),
                "tokyonight" | "tokyo-night" | "tokyo" => Self::tokyonight(),
                "tokyonight-day" | "tokyo-night-day" | "tokyo-day" => Self::tokyonight_day(),
                "catppuccin" | "mocha" => Self::catppuccin(),
                "catppuccin-latte" | "latte" => Self::catppuccin_latte(),
                "gruvbox-light" | "gruv-light" => Self::gruvbox_light(),
                "rose-pine-dawn" | "rosepine-dawn" | "dawn" => Self::rose_pine_dawn(),
                _ => Self::system(),
            }
        };
        theme.glyphs = Glyphs::from_name(glyphs);
        theme.density = Density::from_name(density);
        theme
    }

    /// Parses a colour capability name for the preview harness and CLI.
    #[must_use]
    pub fn color_mode(name: &str) -> Option<ColorMode> {
        ColorMode::from_name(name)
    }

    /// Canonical name for a theme alias; `None` when the name is unknown.
    #[must_use]
    pub fn canonical_name(name: &str) -> Option<&'static str> {
        let requested = name.trim().to_ascii_lowercase();
        Some(match requested.as_str() {
            "auto" => "auto",
            "default" => "system",
            "dark" | "dark-terminal" => "cyber",
            "light" | "light-terminal" => "light",
            "mono" | "none" | "monochrome" => "mono",
            "system" | "terminal" | "native" => "system",
            "amber" => "amber",
            "gruvbox" | "gruv" => "gruvbox",
            "gruvbox-light" | "gruv-light" => "gruvbox-light",
            "synthwave" | "synth" => "synthwave",
            "solarized" | "solarized-dark" => "solarized",
            "solarized-light" => "solarized-light",
            "tokyonight" | "tokyo-night" | "tokyo" => "tokyonight",
            "tokyonight-day" | "tokyo-night-day" | "tokyo-day" => "tokyonight-day",
            "catppuccin" | "mocha" => "catppuccin",
            "catppuccin-latte" | "latte" => "catppuccin-latte",
            "rose-pine-dawn" | "rosepine-dawn" | "dawn" => "rose-pine-dawn",
            "cyber" => "cyber",
            "dracula" => "dracula",
            "nord" => "nord",
            "matrix" => "matrix",
            _ => return None,
        })
    }

    /// The palette a user will actually see, given environment overrides.
    #[must_use]
    pub fn resolved_name(configured: &str) -> &'static str {
        if std::env::var_os("NO_COLOR").is_some() {
            return "mono";
        }
        let requested = std::env::var("LEKIMA_THEME")
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| configured.to_owned());
        match Self::canonical_name(&requested).unwrap_or("system") {
            "auto" => {
                let light = std::env::var("COLORFGBG")
                    .ok()
                    .and_then(|value| value.rsplit(';').next()?.parse::<u8>().ok())
                    .is_some_and(|background| background >= 7);
                if light { "light" } else { "cyber" }
            }
            other => other,
        }
    }

    #[must_use]
    pub fn is_mono(self) -> bool {
        // `system` also uses a reset ground (it inherits the terminal), so the
        // monochrome palette is identified by its white ink as well.
        self.ground == Color::Reset && self.accent == Color::White && self.text == Color::White
    }
}

/// True on terminals where nothing should animate (`TERM=dumb`, CI).
fn quiescent_terminal() -> bool {
    std::env::var_os("CI").is_some()
        || std::env::var("TERM").is_ok_and(|term| term.eq_ignore_ascii_case("dumb"))
}

#[cfg(test)]
mod tests {
    use ratatui::style::Color;

    use super::Theme;

    #[test]
    fn unknown_theme_names_fall_back_to_system() {
        assert_eq!(
            Theme::resolve_with("nope", "unicode", "compact", None, false, false).accent,
            Theme::system().accent
        );
        assert_eq!(
            Theme::resolve_with("default", "unicode", "compact", None, false, false).accent,
            Theme::system().accent
        );
    }

    #[test]
    fn named_themes_and_variants_resolve() {
        assert_eq!(
            Theme::resolve_with("amber", "unicode", "compact", None, false, false).accent,
            Theme::amber().accent
        );
        assert!(Theme::resolve_with("mono", "unicode", "compact", None, false, false).is_mono());
        assert_eq!(
            Theme::resolve_with("cyber", "ascii", "comfortable", None, false, false)
                .glyphs
                .active,
            ">"
        );
        assert_eq!(
            Theme::resolve_with("cyber", "ascii", "comfortable", None, false, false).density,
            super::Density::Comfortable
        );
    }

    #[test]
    fn system_theme_defers_to_the_terminal_palette() {
        let theme = Theme::resolve_with("system", "unicode", "compact", None, false, false);
        let system = Theme::system();
        assert_eq!(theme.accent, system.accent);
        assert_eq!(theme.text, system.text);
        assert_eq!(Theme::canonical_name("system"), Some("system"));
        assert_eq!(Theme::canonical_name("terminal"), Some("system"));
        // Default foreground and background come from the terminal.
        assert_eq!(theme.text, Color::Reset);
        assert_eq!(theme.ground, Color::Reset);
        // Accents use ANSI slots, so the terminal's palette supplies the values.
        for color in [
            theme.accent,
            theme.accent_alt,
            theme.hot,
            theme.warn,
            theme.panel,
            theme.overlay,
            theme.badge_bg,
            theme.meter_full,
        ] {
            assert!(
                !matches!(color, Color::Rgb(..)),
                "{color:?} would bypass the terminal palette"
            );
        }
        // Selection is reverse video, legible on light and dark terminals alike.
        assert!(theme.selection_is_reversed());
        assert!(!theme.is_mono(), "system must not be mistaken for mono");
        assert!(
            !Theme::resolve_with("cyber", "unicode", "compact", None, false, false)
                .selection_is_reversed()
        );
    }

    #[test]
    fn environment_and_light_theme_resolve() {
        let light = Theme::resolve_with("light", "unicode", "compact", None, false, true);
        assert_eq!(light.accent, Theme::light().accent);
        let auto = Theme::resolve_with("auto", "unicode", "compact", None, false, true);
        assert_eq!(auto.text, Theme::light().text);
        let env = Theme::resolve_with("cyber", "unicode", "compact", Some("light"), false, false);
        assert_eq!(env.text, Theme::light().text);
        let no_color =
            Theme::resolve_with("light", "unicode", "compact", Some("light"), true, true);
        assert!(no_color.is_mono());
    }

    #[test]
    fn light_themes_and_aliases_resolve() {
        for (input, canonical, expected) in [
            (
                "solarized-light",
                "solarized-light",
                Theme::solarized_light(),
            ),
            ("latte", "catppuccin-latte", Theme::catppuccin_latte()),
            (
                "catppuccin-latte",
                "catppuccin-latte",
                Theme::catppuccin_latte(),
            ),
            ("gruv-light", "gruvbox-light", Theme::gruvbox_light()),
            ("gruvbox-light", "gruvbox-light", Theme::gruvbox_light()),
            ("tokyo-day", "tokyonight-day", Theme::tokyonight_day()),
            ("tokyonight-day", "tokyonight-day", Theme::tokyonight_day()),
            ("dawn", "rose-pine-dawn", Theme::rose_pine_dawn()),
            ("rose-pine-dawn", "rose-pine-dawn", Theme::rose_pine_dawn()),
        ] {
            assert_eq!(Theme::canonical_name(input), Some(canonical));
            let resolved = Theme::resolve_with(input, "unicode", "compact", None, false, false);
            assert_eq!(resolved.accent, expected.accent, "{input}");
            assert_eq!(resolved.ground, expected.ground, "{input}");
        }
    }

    #[test]
    fn concept_glyphs_are_single_cell_and_present() {
        use unicode_width::UnicodeWidthStr;

        for glyphs in [super::Glyphs::UNICODE, super::Glyphs::ASCII] {
            let concepts = [
                ("tracks", glyphs.tracks),
                ("albums", glyphs.albums),
                ("artists", glyphs.artists),
                ("playlists", glyphs.playlists),
                ("queue", glyphs.queue),
                ("lyrics", glyphs.lyrics),
                ("history", glyphs.history),
                ("daily", glyphs.daily),
                ("fm", glyphs.fm),
                ("charts", glyphs.charts),
                ("cloud", glyphs.cloud),
                ("liked", glyphs.liked),
            ];
            for (name, glyph) in concepts {
                assert!(!glyph.is_empty(), "{name} is empty");
                assert_eq!(
                    glyph.width(),
                    1,
                    "{name} = {glyph:?} is {} cells, which breaks the HUD",
                    glyph.width()
                );
            }
        }
    }

    #[test]
    fn every_canonical_theme_has_a_distinct_accent() {
        let mut accents = std::collections::HashSet::new();
        for name in super::THEMES {
            let theme = Theme::resolve_with(name, "unicode", "compact", None, false, false);
            accents.insert(format!("{:?}", theme.accent));
        }
        assert_eq!(accents.len(), super::THEMES.len());
    }

    #[test]
    fn every_palette_meets_the_contrast_floors() {
        use super::contrast_ratio;

        let palettes = [
            ("cyber", Theme::cyber()),
            ("amber", Theme::amber()),
            ("light", Theme::light()),
            ("dracula", Theme::dracula()),
            ("gruvbox", Theme::gruvbox()),
            ("nord", Theme::nord()),
            ("synthwave", Theme::synthwave()),
            ("matrix", Theme::matrix()),
            ("solarized", Theme::solarized()),
            ("solarized-light", Theme::solarized_light()),
            ("tokyonight", Theme::tokyonight()),
            ("tokyonight-day", Theme::tokyonight_day()),
            ("catppuccin", Theme::catppuccin()),
            ("catppuccin-latte", Theme::catppuccin_latte()),
            ("gruvbox-light", Theme::gruvbox_light()),
            ("rose-pine-dawn", Theme::rose_pine_dawn()),
        ];
        for (name, theme) in palettes {
            let ratio = |color| {
                contrast_ratio(color, theme.ground)
                    .unwrap_or_else(|| panic!("{name}: ground must be an RGB colour"))
            };
            for (role, value) in [
                ("text", theme.text),
                ("muted", theme.muted),
                ("panel", theme.panel),
                ("accent_alt", theme.accent_alt),
                ("warn", theme.warn),
                ("hot", theme.hot),
            ] {
                assert!(
                    ratio(value) >= 4.5,
                    "{name}: {role} is {:.2}:1, below the 4.5 floor",
                    ratio(value)
                );
            }
            assert!(
                ratio(theme.accent) >= 3.0,
                "{name}: accent is {:.2}:1, below the 3.0 marker floor",
                ratio(theme.accent)
            );
            assert!(
                contrast_ratio(theme.selection_fg, theme.selection_bg)
                    .is_some_and(|ratio| ratio >= 4.5),
                "{name}: selection pair"
            );
            assert!(
                contrast_ratio(theme.badge_fg, theme.badge_bg).is_some_and(|ratio| ratio >= 4.5),
                "{name}: badge pair"
            );
        }
    }

    #[test]
    fn colour_modes_downgrade_rgb() {
        use super::{ColorMode, rgb_to_256};

        let sixteen = Theme::cyber().with_color_mode(ColorMode::Ansi16);
        for color in [
            sixteen.accent,
            sixteen.text,
            sixteen.muted,
            sixteen.hot,
            sixteen.selection_bg,
        ] {
            assert!(!matches!(color, Color::Rgb(..)), "{color:?} is still RGB");
        }

        let indexed = Theme::cyber().with_color_mode(ColorMode::Ansi256);
        assert!(matches!(indexed.accent, Color::Indexed(_)));

        let mono = Theme::cyber().with_color_mode(ColorMode::Mono);
        assert!(mono.is_mono());
        assert_eq!(mono.selection_bg, Color::White);
        assert_eq!(mono.selection_fg, Color::Black);

        assert_eq!(rgb_to_256(0, 0, 0), 16);
        assert_eq!(rgb_to_256(255, 255, 255), 231);
        assert_eq!(rgb_to_256(0, 255, 0), 46);
    }

    #[test]
    fn motion_names_resolve() {
        use super::Motion;

        assert_eq!(Motion::from_name("reduced"), Motion::Reduced);
        assert_eq!(Motion::from_name("FULL"), Motion::Full);
        assert_eq!(Motion::from_name("auto"), Motion::Auto);
        assert_eq!(Motion::Auto.resolve(true), Motion::Reduced);
        assert_eq!(Motion::Auto.resolve(false), Motion::Full);
        assert!(Motion::Reduced.is_reduced());
    }

    #[test]
    fn mono_has_no_measurable_ground() {
        assert_eq!(
            super::contrast_ratio(Theme::mono().text, Theme::mono().ground),
            None
        );
    }

    #[test]
    fn system_has_no_measurable_ground() {
        // The real background belongs to the terminal, so contrast is the
        // terminal's contract rather than the palette's.
        assert_eq!(
            super::contrast_ratio(Theme::system().text, Theme::system().ground),
            None
        );
    }
}
