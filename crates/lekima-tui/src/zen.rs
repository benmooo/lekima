//! Zen Mode: Braille/ASCII polar spectrum visualiser and arc-contour radiating lyrics.
//!
//! Pure geometry, signal interpolation, and layout math with zero I/O and no
//! `unsafe`, so every visualiser style, emission pulse, and CJK wrapping rule
//! is deterministically unit-tested.

use std::f32::consts::{PI, TAU};

use lekima_domain::{Lyrics, PlaybackStatus};
use ratatui::style::Color;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::theme::Theme;

/// Canonical Zen visualiser styles in cycle order.
pub const ZEN_STYLES: [&str; 3] = ["disc", "ring", "orbit"];

/// Angular velocity for the spinning platter (~33 1/3 RPM feel at 20 Hz).
const DISC_PHASE_STEP_RAD: f32 = 0.08;
/// Duration of the radial emission ripple on lyric transition (6 frames = 300 ms at 20 Hz).
pub const PULSE_DURATION_FRAMES: u8 = 6;
/// Peak threshold above which radial spikes flare in `theme.hot`.
const HOT_PEAK_THRESHOLD: f32 = 0.82;
/// ASCII brightness ramp (strictly `<= U+007E`).
const ASCII_RAMP: [char; 10] = [' ', '.', ':', '-', '=', '+', '*', '#', '%', '@'];

/// Visualiser style inside Zen Mode (`v` cycles).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ZenStyle {
    /// Spinning CD/vinyl platter with rotating specular glint and full outer radial spectrum.
    #[default]
    Disc,
    /// Pure reactive circular audio spectrum wave with inner harmonic echo.
    Ring,
    /// Calm concentric harmonic rings breathing with bass/mid/treble energy.
    Orbit,
}

impl ZenStyle {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disc => "disc",
            Self::Ring => "ring",
            Self::Orbit => "orbit",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Disc => "DISC",
            Self::Ring => "RING",
            Self::Orbit => "ORBIT",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Disc => Self::Ring,
            Self::Ring => Self::Orbit,
            Self::Orbit => Self::Disc,
        }
    }

    /// Parses a configured style name, falling back to [`Self::Disc`].
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match Self::canonical_name(name) {
            Some("ring") => Self::Ring,
            Some("orbit") => Self::Orbit,
            _ => Self::Disc,
        }
    }

    /// Canonical style name for a CLI/config alias; `None` when unknown.
    #[must_use]
    pub fn canonical_name(name: &str) -> Option<&'static str> {
        match name.trim().to_ascii_lowercase().as_str() {
            "disc" | "cd" | "vinyl" | "turntable" => Some("disc"),
            "ring" | "wave" | "spectrum" => Some("ring"),
            "orbit" | "halo" | "calm" => Some("orbit"),
            _ => None,
        }
    }
}

/// Client-side state for Zen Mode held on [`crate::app::App`].
#[derive(Debug, Clone, PartialEq)]
pub struct ZenState {
    pub style: ZenStyle,
    pub show_lyrics: bool,
    pub show_chrome: bool,
    /// Current platter/wave rotation angle in radians.
    pub phase_rad: f32,
    /// Last active lyric index observed, used to trigger the emission ripple.
    pub last_lyric_index: Option<usize>,
    /// Remaining frames of the lyric-change radial emission pulse (`0..=6`).
    pub pulse_frames: u8,
}

impl Default for ZenState {
    fn default() -> Self {
        Self {
            style: ZenStyle::Disc,
            show_lyrics: true,
            show_chrome: true,
            phase_rad: 0.45,
            last_lyric_index: None,
            pulse_frames: 0,
        }
    }
}

impl ZenState {
    /// Advances animation phase and lyric emission pulse on each 50 ms tick.
    pub fn advance_tick(
        &mut self,
        status: PlaybackStatus,
        reduced_motion: bool,
        active_lyric: Option<usize>,
    ) {
        if active_lyric != self.last_lyric_index {
            self.last_lyric_index = active_lyric;
            if active_lyric.is_some() && !reduced_motion && status == PlaybackStatus::Playing {
                self.pulse_frames = PULSE_DURATION_FRAMES;
            } else {
                self.pulse_frames = 0;
            }
        } else if self.pulse_frames > 0 {
            self.pulse_frames = if reduced_motion {
                0
            } else {
                self.pulse_frames.saturating_sub(1)
            };
        }

        if reduced_motion {
            return;
        }
        match status {
            PlaybackStatus::Playing => {
                self.phase_rad = (self.phase_rad + DISC_PHASE_STEP_RAD) % TAU;
            }
            PlaybackStatus::Stopped => {
                self.phase_rad = 0.45;
            }
            PlaybackStatus::Paused => {}
        }
    }
}

/// Responsive layout tier for Zen Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenBreakpoint {
    /// `< 24` cols or `< 4` rows: brand chip only.
    Micro,
    /// `24..=39` cols or `4..=9` rows: state + title + 1-line lyric + clock.
    Tiny,
    /// `40..=55` cols or `10..=15` rows: compact horizontal wave + lyric + rail.
    Narrow,
    /// `56..=95` cols or `16..=21` rows: centered Braille circle + stacked lyrics.
    Stacked,
    /// `>= 96` cols and `>= 22` rows: circular spectrum + arc-contour radiating lyrics.
    Arc,
}

#[must_use]
pub const fn classify_breakpoint(width: u16, height: u16) -> ZenBreakpoint {
    if width < 24 || height < 4 {
        ZenBreakpoint::Micro
    } else if width < 40 || height < 10 {
        ZenBreakpoint::Tiny
    } else if width < 56 || height < 16 {
        ZenBreakpoint::Narrow
    } else if width < 96 || height < 22 {
        ZenBreakpoint::Stacked
    } else {
        ZenBreakpoint::Arc
    }
}

/// Instantaneous frequency-band energy envelopes derived from `PlaybackState.wave`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EnergyEnvelope {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub rms: f32,
    pub peak: f32,
}

impl EnergyEnvelope {
    /// Computes bass/mid/treble/RMS/peak envelopes from normalized FFT bands (`0.0..=1.0`).
    #[must_use]
    pub fn from_wave(wave: &[f32]) -> Self {
        if wave.is_empty() {
            return Self::default();
        }
        let n = wave.len();
        let bass_end = (n / 5).max(1);
        let mid_end = ((n * 3) / 5).max(bass_end);

        let mean = |slice: &[f32]| -> f32 {
            if slice.is_empty() {
                0.0
            } else {
                slice.iter().map(|value| value.clamp(0.0, 1.0)).sum::<f32>() / slice.len() as f32
            }
        };

        let bass = mean(&wave[..bass_end]);
        let mid = mean(&wave[bass_end..mid_end]);
        let treble = mean(&wave[mid_end..]);
        let rms = mean(wave);
        let peak = wave
            .iter()
            .map(|value| value.clamp(0.0, 1.0))
            .fold(0.0_f32, f32::max);

        Self {
            bass,
            mid,
            treble,
            rms,
            peak,
        }
    }
}

/// Maps arbitrary-length FFT bands smoothly onto `spokes` polar samples around `0..2π`.
///
/// The spectrum is mirrored symmetrically across the vertical axis so bass
/// anchors the lower/side curves, mids wrap the flanks, and treble crests the
/// upper arc with smooth cosine interpolation between adjacent bands.
#[must_use]
pub fn sample_polar_bands(wave: &[f32], spokes: usize) -> Vec<f32> {
    if spokes == 0 {
        return Vec::new();
    }
    if wave.is_empty() {
        return vec![0.0; spokes];
    }
    let last = wave.len() - 1;
    (0..spokes)
        .map(|spoke| {
            // Map 0..spokes onto 0..1..0 for seamless left/right symmetry.
            let t = spoke as f32 / spokes as f32;
            let folded = if t <= 0.5 { t * 2.0 } else { (1.0 - t) * 2.0 };
            let pos = folded * last as f32;
            let i0 = (pos.floor() as usize).min(last);
            let i1 = (i0 + 1).min(last);
            let frac = pos - i0 as f32;
            // Cosine interpolation prevents sharp polygonal corners.
            let smooth = (1.0 - (frac * PI).cos()) * 0.5;
            let v0 = wave[i0].clamp(0.0, 1.0);
            let v1 = wave[i1].clamp(0.0, 1.0);
            v0 + (v1 - v0) * smooth
        })
        .collect()
}

/// Priority-ordered semantic colour role for canvas cells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToneRole {
    #[default]
    Empty = 0,
    Dim = 1,
    Panel = 2,
    AccentAlt = 3,
    Accent = 4,
    Text = 5,
    Warn = 6,
    Hot = 7,
}

impl ToneRole {
    #[must_use]
    pub const fn color(self, theme: &Theme) -> Color {
        match self {
            Self::Empty => Color::Reset,
            Self::Dim => theme.dim,
            Self::Panel => theme.panel,
            Self::AccentAlt => theme.accent_alt,
            Self::Accent => theme.accent,
            Self::Text => theme.text,
            Self::Warn => theme.warn,
            Self::Hot => theme.hot,
        }
    }
}

/// Pure sub-pixel canvas supporting Unicode Braille (`2×4` dots/cell) and ASCII density twins.
#[derive(Debug, Clone)]
pub struct ZenCanvas {
    width: u16,
    height: u16,
    ascii: bool,
    /// Braille bitmasks (when `!ascii`) or hit counters (when `ascii`), row-major.
    bits: Vec<u8>,
    roles: Vec<ToneRole>,
}

impl ZenCanvas {
    #[must_use]
    pub fn new(width: u16, height: u16, ascii: bool) -> Self {
        let len = usize::from(width).saturating_mul(usize::from(height));
        Self {
            width,
            height,
            ascii,
            bits: vec![0; len],
            roles: vec![ToneRole::Empty; len],
        }
    }

    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u16 {
        self.height
    }

    /// Virtual pixel width (`width * 2`).
    #[must_use]
    pub const fn pixel_width(&self) -> i32 {
        (self.width as i32) * 2
    }

    /// Virtual pixel height (`height * 4`).
    #[must_use]
    pub const fn pixel_height(&self) -> i32 {
        (self.height as i32) * 4
    }

    /// Plots one virtual pixel `(px, py)` in `[0..width*2, 0..height*4]`.
    pub fn set_pixel(&mut self, px: i32, py: i32, role: ToneRole) {
        if px < 0 || py < 0 || px >= self.pixel_width() || py >= self.pixel_height() {
            return;
        }
        let cx = (px / 2) as usize;
        let cy = (py / 4) as usize;
        let index = cy * usize::from(self.width) + cx;
        if index >= self.bits.len() {
            return;
        }
        if self.ascii {
            self.bits[index] = self.bits[index].saturating_add(1);
        } else {
            let bit = braille_bit((px % 2) as u8, (py % 4) as u8);
            self.bits[index] |= bit;
        }
        if role > self.roles[index] {
            self.roles[index] = role;
        }
    }

    /// Draws an integer line segment in virtual pixel space (Bresenham).
    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, role: ToneRole) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.set_pixel(x0, y0, role);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                if x0 == x1 {
                    break;
                }
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                if y0 == y1 {
                    break;
                }
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draws a circle arc in virtual pixel space.
    pub fn draw_arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_rad: f32,
        end_rad: f32,
        role: ToneRole,
    ) {
        if radius < 0.5 {
            return;
        }
        let span = (end_rad - start_rad).abs();
        let steps = ((radius * span * 1.5).ceil() as usize).clamp(8, 360);
        for step in 0..=steps {
            let frac = step as f32 / steps as f32;
            let angle = start_rad + (end_rad - start_rad) * frac;
            let px = (cx + radius * angle.cos()).round() as i32;
            let py = (cy + radius * angle.sin()).round() as i32;
            self.set_pixel(px, py, role);
        }
    }

    /// Draws a full circle in virtual pixel space.
    pub fn draw_circle(&mut self, cx: f32, cy: f32, radius: f32, role: ToneRole) {
        self.draw_arc(cx, cy, radius, 0.0, TAU, role);
    }

    /// Returns the rendered character and semantic colour role for terminal cell `(x, y)`.
    #[must_use]
    pub fn cell_at(&self, x: u16, y: u16) -> (char, ToneRole) {
        if x >= self.width || y >= self.height {
            return (' ', ToneRole::Empty);
        }
        let index = usize::from(y) * usize::from(self.width) + usize::from(x);
        let bits = self.bits[index];
        if bits == 0 {
            return (' ', ToneRole::Empty);
        }
        let role = self.roles[index];
        let glyph = if self.ascii {
            let idx = (usize::from(bits)).min(ASCII_RAMP.len() - 1);
            ASCII_RAMP[idx]
        } else {
            char::from_u32(0x2800 | u32::from(bits)).unwrap_or(' ')
        };
        (glyph, role)
    }
}

/// Maps local Braille sub-pixel `(dx in 0..2, dy in 0..4)` to its Unicode dot bit.
const fn braille_bit(dx: u8, dy: u8) -> u8 {
    match (dx, dy) {
        (0, 0) => 0x01,
        (0, 1) => 0x02,
        (0, 2) => 0x04,
        (0, 3) => 0x40,
        (1, 0) => 0x08,
        (1, 1) => 0x10,
        (1, 2) => 0x20,
        (1, 3) => 0x80,
        _ => 0,
    }
}

/// Parameters controlling how the circular visualiser is rasterized.
#[derive(Debug, Clone, Copy)]
pub struct VisualiserInput<'a> {
    pub width: u16,
    pub height: u16,
    pub style: ZenStyle,
    pub wave: &'a [f32],
    pub status: PlaybackStatus,
    pub phase_rad: f32,
    pub reduced_motion: bool,
    pub pulse_frames: u8,
    pub ascii: bool,
}

/// Rasterizes the active [`ZenStyle`] into a [`ZenCanvas`].
#[must_use]
pub fn rasterize_visualiser(input: VisualiserInput<'_>) -> ZenCanvas {
    let mut canvas = ZenCanvas::new(input.width, input.height, input.ascii);
    if input.width < 6 || input.height < 4 {
        return canvas;
    }

    let cx = canvas.pixel_width() as f32 * 0.5;
    let cy = canvas.pixel_height() as f32 * 0.5;
    let max_r = cx.min(cy) - 1.5;
    if max_r < 4.0 {
        return canvas;
    }

    let playing = input.status == PlaybackStatus::Playing;
    let paused = input.status == PlaybackStatus::Paused;
    let phase = if input.reduced_motion {
        0.45
    } else {
        input.phase_rad
    };
    let rim_role = if paused {
        ToneRole::Warn
    } else if playing {
        ToneRole::Panel
    } else {
        ToneRole::Dim
    };

    let active_wave: &[f32] = if playing && !input.reduced_motion {
        input.wave
    } else {
        &[]
    };
    let env = EnergyEnvelope::from_wave(active_wave);

    match input.style {
        ZenStyle::Disc => {
            rasterize_disc(
                &mut canvas,
                cx,
                cy,
                max_r,
                active_wave,
                phase,
                rim_role,
                playing && !input.reduced_motion,
            );
        }
        ZenStyle::Ring => {
            rasterize_ring(
                &mut canvas,
                cx,
                cy,
                max_r,
                active_wave,
                phase,
                rim_role,
                playing && !input.reduced_motion,
            );
        }
        ZenStyle::Orbit => {
            rasterize_orbit(
                &mut canvas,
                cx,
                cy,
                max_r,
                env,
                phase,
                rim_role,
                playing && !input.reduced_motion,
            );
        }
    }

    // Radial lyric-change emission ripple on the right equatorial arc.
    if input.pulse_frames > 0 && !input.reduced_motion && playing {
        let progress = 1.0 - (f32::from(input.pulse_frames) / f32::from(PULSE_DURATION_FRAMES));
        let ripple_r = max_r * (0.68 + 0.30 * progress);
        let ripple_role = if input.pulse_frames >= 4 {
            ToneRole::Accent
        } else {
            ToneRole::AccentAlt
        };
        canvas.draw_arc(cx, cy, ripple_r, -0.55, 0.55, ripple_role);
    }

    canvas
}

#[allow(clippy::too_many_arguments)]
fn rasterize_disc(
    canvas: &mut ZenCanvas,
    cx: f32,
    cy: f32,
    max_r: f32,
    wave: &[f32],
    phase: f32,
    rim_role: ToneRole,
    animate_spectrum: bool,
) {
    let r_disc = max_r * 0.62;
    let r_spindle = (r_disc * 0.28).max(3.0);

    // Inner spindle & label ring.
    canvas.draw_circle(cx, cy, r_spindle, rim_role);

    // Concentric vinyl/CD grooves with rotating phase breaks.
    let groove_count = ((r_disc - r_spindle) / 3.2).floor() as usize;
    for idx in 1..=groove_count.clamp(1, 5) {
        let frac = idx as f32 / (groove_count.max(1) as f32 + 1.0);
        let r = r_spindle + (r_disc - r_spindle) * frac;
        let offset = phase + idx as f32 * 0.7;
        // Two broken arcs per groove create unmistakable rotation cues.
        canvas.draw_arc(cx, cy, r, offset, offset + PI * 0.78, ToneRole::Dim);
        canvas.draw_arc(cx, cy, r, offset + PI, offset + PI * 1.78, ToneRole::Dim);
    }

    // Opposing specular sheen glints rotating across the platter surface.
    let glint_inner = r_spindle + (r_disc - r_spindle) * 0.25;
    let glint_outer = r_disc - 1.2;
    if glint_outer > glint_inner {
        for side in [0.0_f32, PI] {
            let base_angle = phase + side;
            let r_mid = (glint_inner + glint_outer) * 0.5;
            canvas.draw_arc(
                cx,
                cy,
                r_mid,
                base_angle - 0.24,
                base_angle + 0.24,
                ToneRole::AccentAlt,
            );
            canvas.draw_arc(
                cx,
                cy,
                glint_outer,
                base_angle - 0.14,
                base_angle + 0.14,
                ToneRole::Text,
            );
        }
    }

    // Outer platter rim.
    canvas.draw_circle(cx, cy, r_disc, rim_role);

    // Full reactive radial audio spectrum radiating off the platter rim.
    let spokes = 72;
    if animate_spectrum && !wave.is_empty() {
        let levels = sample_polar_bands(wave, spokes);
        let max_spike = (max_r - r_disc).max(1.5);
        for (idx, level) in levels.into_iter().enumerate() {
            let angle = (idx as f32 / spokes as f32) * TAU + phase * 0.25;
            let spike = level * max_spike;
            if spike < 0.45 {
                continue;
            }
            let x0 = (cx + (r_disc + 0.6) * angle.cos()).round() as i32;
            let y0 = (cy + (r_disc + 0.6) * angle.sin()).round() as i32;
            let x1 = (cx + (r_disc + 0.6 + spike) * angle.cos()).round() as i32;
            let y1 = (cy + (r_disc + 0.6 + spike) * angle.sin()).round() as i32;

            let spoke_role = if idx % 3 == 0 {
                ToneRole::AccentAlt
            } else {
                ToneRole::Accent
            };
            canvas.draw_line(x0, y0, x1, y1, spoke_role);
            if level >= HOT_PEAK_THRESHOLD {
                canvas.set_pixel(x1, y1, ToneRole::Hot);
            }
        }
    } else {
        // Static sculptural halo when paused, stopped, or reduced motion.
        canvas.draw_circle(cx, cy, r_disc + (max_r - r_disc) * 0.28, ToneRole::Dim);
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_ring(
    canvas: &mut ZenCanvas,
    cx: f32,
    cy: f32,
    max_r: f32,
    wave: &[f32],
    phase: f32,
    rim_role: ToneRole,
    animate_spectrum: bool,
) {
    let r_base = max_r * 0.62;
    canvas.draw_circle(cx, cy, r_base, rim_role);

    let spokes = 80;
    if animate_spectrum && !wave.is_empty() {
        let levels = sample_polar_bands(wave, spokes);
        let max_out = (max_r - r_base).max(1.5);
        let max_in = r_base * 0.30;
        for (idx, level) in levels.into_iter().enumerate() {
            let angle = (idx as f32 / spokes as f32) * TAU + phase * 0.18;
            let cos = angle.cos();
            let sin = angle.sin();
            let out = level * max_out;
            let inner = level * max_in;

            if out >= 0.4 {
                let x0 = (cx + r_base * cos).round() as i32;
                let y0 = (cy + r_base * sin).round() as i32;
                let x1 = (cx + (r_base + out) * cos).round() as i32;
                let y1 = (cy + (r_base + out) * sin).round() as i32;
                let role = if idx % 2 == 0 {
                    ToneRole::Accent
                } else {
                    ToneRole::AccentAlt
                };
                canvas.draw_line(x0, y0, x1, y1, role);
                if level >= HOT_PEAK_THRESHOLD {
                    canvas.set_pixel(x1, y1, ToneRole::Hot);
                }
            }
            if inner >= 0.7 {
                let ix = (cx + (r_base - inner) * cos).round() as i32;
                let iy = (cy + (r_base - inner) * sin).round() as i32;
                canvas.set_pixel(ix, iy, ToneRole::Panel);
            }
        }
    } else {
        canvas.draw_circle(cx, cy, r_base * 0.78, ToneRole::Dim);
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_orbit(
    canvas: &mut ZenCanvas,
    cx: f32,
    cy: f32,
    max_r: f32,
    env: EnergyEnvelope,
    phase: f32,
    rim_role: ToneRole,
    animate_spectrum: bool,
) {
    let rings = [
        (max_r * 0.42, env.bass, 2.0_f32, rim_role),
        (max_r * 0.66, env.mid, 3.0_f32, ToneRole::Accent),
        (max_r * 0.86, env.treble, 4.0_f32, ToneRole::AccentAlt),
    ];

    for (idx, (base_r, energy, harmonic, role)) in rings.into_iter().enumerate() {
        let effective_role = if animate_spectrum { role } else { rim_role };
        let steps = ((base_r * TAU * 1.4).ceil() as usize).clamp(48, 240);
        for step in 0..=steps {
            let angle = (step as f32 / steps as f32) * TAU;
            let wobble = if animate_spectrum {
                let dir = if idx % 2 == 0 { 1.0 } else { -1.0 };
                energy * (max_r * 0.12) * (harmonic * angle + dir * phase * 1.4).sin()
            } else {
                0.0
            };
            let r = (base_r + wobble).clamp(2.0, max_r);
            let px = (cx + r * angle.cos()).round() as i32;
            let py = (cy + r * angle.sin()).round() as i32;
            let pixel_role = if animate_spectrum && energy >= HOT_PEAK_THRESHOLD && step % 6 == 0 {
                ToneRole::Hot
            } else {
                effective_role
            };
            canvas.set_pixel(px, py, pixel_role);
        }
    }
}

/// Computes the right-hand horizontal anchor column along a circle's outer contour.
///
/// Terminal rows are roughly twice as tall as columns, so `dy_rows` is scaled by
/// `2.0` to match the circular geometry in cell coordinates.
#[must_use]
pub fn arc_anchor_x(cx_cells: f32, r_outer_cells: f32, dy_rows: f32, gap: u16) -> u16 {
    let dy_scaled = dy_rows * 2.0;
    let under = (r_outer_cells * r_outer_cells - dy_scaled * dy_scaled).max(0.0);
    let edge = cx_cells + under.sqrt();
    (edge.ceil().max(0.0) as u16).saturating_add(gap)
}

/// Builds the radial acoustic bridge linking the spectrum rim to a lyric row.
#[must_use]
pub fn emission_bridge(distance: usize, rms: f32, pulse_frames: u8, ascii: bool) -> String {
    match distance {
        0 => {
            if ascii {
                if pulse_frames >= 4 || rms >= 0.55 {
                    ".-==>".to_owned()
                } else if pulse_frames > 0 || rms >= 0.25 {
                    ".-=>".to_owned()
                } else {
                    "-->".to_owned()
                }
            } else if pulse_frames >= 4 || rms >= 0.55 {
                "·┄━━▶".to_owned()
            } else if pulse_frames > 0 || rms >= 0.25 {
                "·┄━▶".to_owned()
            } else {
                "┄━▶".to_owned()
            }
        }
        1 => {
            if ascii {
                "-".to_owned()
            } else {
                "┄".to_owned()
            }
        }
        _ => {
            if ascii {
                ".".to_owned()
            } else {
                "·".to_owned()
            }
        }
    }
}

/// One laid-out lyric row radiating from the circular spectrum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArcLyricRow {
    pub y: u16,
    pub bridge_x: u16,
    pub bridge: String,
    pub text_x: u16,
    pub text: String,
    pub is_active: bool,
    pub is_translation: bool,
    pub is_continuation: bool,
    pub distance: usize,
}

/// Inputs for laying out arc-contour radiating lyrics beside the circular spectrum.
#[derive(Debug, Clone, Copy)]
pub struct ArcLyricsLayout<'a> {
    pub lyrics: &'a Lyrics,
    pub active_index: Option<usize>,
    pub show_translation: bool,
    pub stage_x: u16,
    pub stage_y: u16,
    pub stage_width: u16,
    pub stage_height: u16,
    /// Circle center X in absolute terminal columns.
    pub cx_cells: f32,
    /// Circle center Y in absolute terminal rows.
    pub cy_rows: f32,
    /// Circle outer radius in terminal columns.
    pub r_outer_cells: f32,
    pub rms: f32,
    pub pulse_frames: u8,
    pub ascii: bool,
}

/// Lays out active and surrounding lyric lines curving along the right contour of the spectrum.
#[must_use]
pub fn layout_arc_lyrics(input: ArcLyricsLayout<'_>) -> Vec<ArcLyricRow> {
    if input.lyrics.is_empty() || input.stage_width < 20 || input.stage_height < 5 {
        return Vec::new();
    }

    let ellipsis = if input.ascii { "..." } else { "…" };
    let right_limit = input
        .stage_x
        .saturating_add(input.stage_width)
        .saturating_sub(1);
    let top_limit = input.stage_y;
    let bottom_limit = input.stage_y.saturating_add(input.stage_height);

    // Before the first timestamp, anchor on line 0 as upcoming so the stage is never blank.
    let center_idx = input.active_index.unwrap_or(0);
    let has_active = input.active_index.is_some();
    let center_y = input.cy_rows.round().clamp(
        f32::from(top_limit),
        f32::from(bottom_limit.saturating_sub(1)),
    ) as u16;

    // Short outward launch shift during the first 3 frames of a line transition.
    let launch_shift: u16 = match input.pulse_frames {
        5..=6 => 2,
        3..=4 => 1,
        _ => 0,
    };

    let mut rows = Vec::new();

    // 1. Active (or opening) lyric at equator `center_y`, wrapping up to 2 lines.
    if let Some(line) = input.lyrics.lines.get(center_idx) {
        let base_x = arc_anchor_x(input.cx_cells, input.r_outer_cells, 0.0, 2);
        let bridge_x = base_x.min(right_limit.saturating_sub(6));
        let bridge = if has_active {
            emission_bridge(0, input.rms, input.pulse_frames, input.ascii)
        } else {
            emission_bridge(1, 0.0, 0, input.ascii)
        };
        let bridge_w = UnicodeWidthStr::width(bridge.as_str()) as u16;
        let text_x = bridge_x
            .saturating_add(bridge_w)
            .saturating_add(1)
            .saturating_add(launch_shift)
            .min(right_limit.saturating_sub(4));
        let max_w = usize::from(right_limit.saturating_sub(text_x));
        let wrapped = wrap_cells(&line.text, max_w, 2, ellipsis);

        let mut next_below_y = center_y.saturating_add(1);
        for (line_no, segment) in wrapped.into_iter().enumerate() {
            let y = center_y.saturating_add(line_no as u16);
            if y >= bottom_limit {
                break;
            }
            rows.push(ArcLyricRow {
                y,
                bridge_x,
                bridge: if line_no == 0 {
                    bridge.clone()
                } else {
                    String::new()
                },
                text_x,
                text: segment,
                is_active: has_active,
                is_translation: false,
                is_continuation: line_no > 0,
                distance: if has_active { 0 } else { 1 },
            });
            next_below_y = y.saturating_add(1);
        }

        // Optional translation immediately beneath the active line.
        if has_active
            && input.show_translation
            && let Some(translation) = &line.translation
            && next_below_y < bottom_limit
        {
            let trans_w = usize::from(right_limit.saturating_sub(text_x));
            let text = truncate_cells(translation, trans_w, ellipsis);
            if !text.is_empty() {
                rows.push(ArcLyricRow {
                    y: next_below_y,
                    bridge_x,
                    bridge: String::new(),
                    text_x,
                    text,
                    is_active: false,
                    is_translation: true,
                    is_continuation: false,
                    distance: 0,
                });
                next_below_y = next_below_y.saturating_add(1);
            }
        }

        // Context radius: 2 lines above/below normally, 3 on tall stages.
        let context_count: usize = if input.stage_height >= 24 { 3 } else { 2 };

        // 2. Sung lines above the equator, curving back inward around the top arc.
        let mut above_y = center_y;
        for step in 1..=context_count {
            let Some(lyric_idx) = center_idx.checked_sub(step) else {
                break;
            };
            if above_y <= top_limit {
                break;
            }
            above_y = above_y.saturating_sub(1);
            let dy = f32::from(above_y) - input.cy_rows;
            let anchor = arc_anchor_x(input.cx_cells, input.r_outer_cells, dy, 2);
            let bridge_x = anchor.min(right_limit.saturating_sub(6));
            let bridge = emission_bridge(step, 0.0, 0, input.ascii);
            let bridge_w = UnicodeWidthStr::width(bridge.as_str()) as u16;
            let text_x = bridge_x.saturating_add(bridge_w).saturating_add(1);
            if text_x >= right_limit {
                continue;
            }
            let max_w = usize::from(right_limit.saturating_sub(text_x));
            let text = truncate_cells(&input.lyrics.lines[lyric_idx].text, max_w, ellipsis);
            rows.push(ArcLyricRow {
                y: above_y,
                bridge_x,
                bridge,
                text_x,
                text,
                is_active: false,
                is_translation: false,
                is_continuation: false,
                distance: step,
            });
        }

        // 3. Upcoming lines below the equator, curving back inward around the lower arc.
        let mut below_y = next_below_y;
        for step in 1..=context_count {
            let Some(upcoming) = input.lyrics.lines.get(center_idx + step) else {
                break;
            };
            if below_y >= bottom_limit {
                break;
            }
            let dy = f32::from(below_y) - input.cy_rows;
            let anchor = arc_anchor_x(input.cx_cells, input.r_outer_cells, dy, 2);
            let bridge_x = anchor.min(right_limit.saturating_sub(6));
            let bridge = emission_bridge(step, 0.0, 0, input.ascii);
            let bridge_w = UnicodeWidthStr::width(bridge.as_str()) as u16;
            let text_x = bridge_x.saturating_add(bridge_w).saturating_add(1);
            if text_x < right_limit {
                let max_w = usize::from(right_limit.saturating_sub(text_x));
                let text = truncate_cells(&upcoming.text, max_w, ellipsis);
                rows.push(ArcLyricRow {
                    y: below_y,
                    bridge_x,
                    bridge,
                    text_x,
                    text,
                    is_active: false,
                    is_translation: false,
                    is_continuation: false,
                    distance: step,
                });
            }
            below_y = below_y.saturating_add(1);
        }
    }

    rows.sort_by_key(|row| row.y);
    rows
}

/// One centered lyric line for stacked/compact Zen viewports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackedLyricRow {
    pub text: String,
    pub is_active: bool,
    pub is_translation: bool,
}

/// Builds up to 3–4 centered lyric lines (prev, active, optional translation, next).
#[must_use]
pub fn layout_stacked_lyrics(
    lyrics: &Lyrics,
    active_index: Option<usize>,
    show_translation: bool,
    max_width: usize,
    max_rows: usize,
    ascii: bool,
) -> Vec<StackedLyricRow> {
    if lyrics.is_empty() || max_width < 4 || max_rows == 0 {
        return Vec::new();
    }
    let ellipsis = if ascii { "..." } else { "…" };
    let center = active_index.unwrap_or(0);
    let has_active = active_index.is_some();
    let mut rows = Vec::new();

    if max_rows >= 3
        && let Some(prev_idx) = center.checked_sub(1)
        && let Some(prev) = lyrics.lines.get(prev_idx)
    {
        rows.push(StackedLyricRow {
            text: truncate_cells(&prev.text, max_width, ellipsis),
            is_active: false,
            is_translation: false,
        });
    }

    if let Some(curr) = lyrics.lines.get(center) {
        rows.push(StackedLyricRow {
            text: truncate_cells(&curr.text, max_width, ellipsis),
            is_active: has_active,
            is_translation: false,
        });
        if has_active
            && show_translation
            && rows.len() < max_rows
            && let Some(trans) = &curr.translation
        {
            let text = truncate_cells(trans, max_width, ellipsis);
            if !text.is_empty() {
                rows.push(StackedLyricRow {
                    text,
                    is_active: false,
                    is_translation: true,
                });
            }
        }
    }

    if rows.len() < max_rows
        && let Some(next) = lyrics.lines.get(center + 1)
    {
        rows.push(StackedLyricRow {
            text: truncate_cells(&next.text, max_width, ellipsis),
            is_active: false,
            is_translation: false,
        });
    }

    rows
}

/// Truncates `text` to fit within `max_width` display cells, preferring word boundaries.
#[must_use]
pub fn truncate_cells(text: &str, max_width: usize, ellipsis: &str) -> String {
    if max_width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(text) <= max_width {
        return text.to_owned();
    }
    let ellipsis_w = UnicodeWidthStr::width(ellipsis);
    if max_width <= ellipsis_w {
        return take_cells(text, max_width);
    }
    let budget = max_width - ellipsis_w;
    let raw = take_cells(text, budget);
    // Avoid breaking an ASCII word mid-token when a clean space exists nearby.
    let trimmed = if let Some(space) = raw.rfind(' ') {
        if space > raw.len() / 2 {
            raw[..space].trim_end()
        } else {
            raw.trim_end()
        }
    } else {
        raw.trim_end()
    };
    format!("{trimmed}{ellipsis}")
}

/// Wraps `text` into at most `max_lines` lines, each strictly within `max_width` cells.
#[must_use]
pub fn wrap_cells(text: &str, max_width: usize, max_lines: usize, ellipsis: &str) -> Vec<String> {
    if max_width == 0 || max_lines == 0 {
        return Vec::new();
    }
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    if max_lines == 1 || UnicodeWidthStr::width(text) <= max_width {
        return vec![truncate_cells(text, max_width, ellipsis)];
    }

    let mut lines = Vec::with_capacity(max_lines);
    let mut rest = text;

    while !rest.is_empty() && lines.len() + 1 < max_lines {
        if UnicodeWidthStr::width(rest) <= max_width {
            lines.push(rest.to_owned());
            return lines;
        }
        let split_byte = split_point_cells(rest, max_width);
        let (head, tail) = rest.split_at(split_byte);
        let head = head.trim_end();
        if head.is_empty() {
            break;
        }
        lines.push(head.to_owned());
        rest = tail.trim_start();
    }

    if !rest.is_empty() {
        lines.push(truncate_cells(rest, max_width, ellipsis));
    }
    lines
}

fn take_cells(text: &str, max_width: usize) -> String {
    let mut width = 0;
    let mut end = 0;
    for (idx, ch) in text.char_indices() {
        let ch_w = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + ch_w > max_width {
            break;
        }
        width += ch_w;
        end = idx + ch.len_utf8();
    }
    text[..end].to_owned()
}

fn split_point_cells(text: &str, max_width: usize) -> usize {
    let mut width = 0;
    let mut end = 0;
    let mut last_space = None;
    for (idx, ch) in text.char_indices() {
        let ch_w = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + ch_w > max_width {
            break;
        }
        width += ch_w;
        end = idx + ch.len_utf8();
        if ch.is_whitespace() {
            last_space = Some(idx);
        }
    }
    if let Some(space) = last_space
        && space > 0
        && space >= end / 2
    {
        return space;
    }
    end
}

#[cfg(test)]
mod tests {
    use lekima_domain::{PlaybackStatus, parse_lrc_with_translation};
    use unicode_width::UnicodeWidthStr;

    use super::{
        ArcLyricsLayout, EnergyEnvelope, PULSE_DURATION_FRAMES, ToneRole, VisualiserInput,
        ZenBreakpoint, ZenCanvas, ZenState, ZenStyle, arc_anchor_x, classify_breakpoint,
        emission_bridge, layout_arc_lyrics, layout_stacked_lyrics, rasterize_visualiser,
        sample_polar_bands, wrap_cells,
    };

    #[test]
    fn zen_style_cycles_and_parses_aliases() {
        assert_eq!(ZenStyle::default(), ZenStyle::Disc);
        assert_eq!(ZenStyle::Disc.next(), ZenStyle::Ring);
        assert_eq!(ZenStyle::Ring.next(), ZenStyle::Orbit);
        assert_eq!(ZenStyle::Orbit.next(), ZenStyle::Disc);
        assert_eq!(ZenStyle::canonical_name("vinyl"), Some("disc"));
        assert_eq!(ZenStyle::canonical_name("spectrum"), Some("ring"));
        assert_eq!(ZenStyle::canonical_name("halo"), Some("orbit"));
        assert_eq!(ZenStyle::canonical_name("unknown"), None);
    }

    #[test]
    fn braille_canvas_packs_all_eight_dots_and_keeps_highest_role() {
        let mut canvas = ZenCanvas::new(1, 1, false);
        for dy in 0..4 {
            for dx in 0..2 {
                canvas.set_pixel(dx, dy, ToneRole::Dim);
            }
        }
        canvas.set_pixel(1, 3, ToneRole::Hot);
        let (ch, role) = canvas.cell_at(0, 0);
        assert_eq!(ch, '⣿');
        assert_eq!(role, ToneRole::Hot);
    }

    #[test]
    fn ascii_canvas_never_emits_non_ascii_characters() {
        let wave = vec![0.9; 20];
        for style in [ZenStyle::Disc, ZenStyle::Ring, ZenStyle::Orbit] {
            let canvas = rasterize_visualiser(VisualiserInput {
                width: 32,
                height: 16,
                style,
                wave: &wave,
                status: PlaybackStatus::Playing,
                phase_rad: 1.2,
                reduced_motion: false,
                pulse_frames: 4,
                ascii: true,
            });
            for y in 0..canvas.height() {
                for x in 0..canvas.width() {
                    let (ch, _) = canvas.cell_at(x, y);
                    assert!(
                        ch.is_ascii(),
                        "style {style:?} emitted non-ASCII {ch:?} at ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn polar_bands_are_symmetric_and_bounded() {
        let wave: Vec<f32> = (0..20).map(|idx| idx as f32 / 19.0).collect();
        let polar = sample_polar_bands(&wave, 72);
        assert_eq!(polar.len(), 72);
        assert!(polar.iter().all(|v| (0.0..=1.0).contains(v)));
        // Mirror symmetry: spoke k equals spoke (N - k).
        for k in 1..36 {
            assert!(
                (polar[k] - polar[72 - k]).abs() < 1e-4,
                "asymmetric at spoke {k}: {} vs {}",
                polar[k],
                polar[72 - k]
            );
        }
    }

    #[test]
    fn disc_visualiser_flags_hot_peaks_and_respects_paused_and_reduced_motion() {
        let loud = vec![0.95; 20];
        let playing = rasterize_visualiser(VisualiserInput {
            width: 36,
            height: 18,
            style: ZenStyle::Disc,
            wave: &loud,
            status: PlaybackStatus::Playing,
            phase_rad: 0.8,
            reduced_motion: false,
            pulse_frames: 0,
            ascii: false,
        });
        let has_hot = (0..playing.height())
            .any(|y| (0..playing.width()).any(|x| playing.cell_at(x, y).1 == ToneRole::Hot));
        assert!(has_hot, "loud peaks should trigger hot highlights");

        let paused = rasterize_visualiser(VisualiserInput {
            width: 36,
            height: 18,
            style: ZenStyle::Disc,
            wave: &loud,
            status: PlaybackStatus::Paused,
            phase_rad: 0.8,
            reduced_motion: false,
            pulse_frames: 0,
            ascii: false,
        });
        let has_warn = (0..paused.height())
            .any(|y| (0..paused.width()).any(|x| paused.cell_at(x, y).1 == ToneRole::Warn));
        assert!(has_warn, "paused platter should carry warn rim");

        let reduced_a = rasterize_visualiser(VisualiserInput {
            width: 36,
            height: 18,
            style: ZenStyle::Disc,
            wave: &loud,
            status: PlaybackStatus::Playing,
            phase_rad: 0.1,
            reduced_motion: true,
            pulse_frames: 5,
            ascii: false,
        });
        let reduced_b = rasterize_visualiser(VisualiserInput {
            width: 36,
            height: 18,
            style: ZenStyle::Disc,
            wave: &[0.0; 20],
            status: PlaybackStatus::Playing,
            phase_rad: 2.9,
            reduced_motion: true,
            pulse_frames: 0,
            ascii: false,
        });
        for y in 0..reduced_a.height() {
            for x in 0..reduced_a.width() {
                assert_eq!(reduced_a.cell_at(x, y), reduced_b.cell_at(x, y));
            }
        }
    }

    #[test]
    fn zen_state_triggers_and_decays_emission_pulse() {
        let mut state = ZenState::default();
        let initial_phase = state.phase_rad;
        state.advance_tick(PlaybackStatus::Playing, false, Some(0));
        assert_eq!(state.pulse_frames, PULSE_DURATION_FRAMES);
        assert!(state.phase_rad > initial_phase);

        for _ in 0..PULSE_DURATION_FRAMES {
            state.advance_tick(PlaybackStatus::Playing, false, Some(0));
        }
        assert_eq!(state.pulse_frames, 0);

        // Paused freezes phase.
        let frozen_phase = state.phase_rad;
        state.advance_tick(PlaybackStatus::Paused, false, Some(0));
        assert_eq!(state.phase_rad, frozen_phase);
    }

    #[test]
    fn arc_anchor_curves_inward_above_and_below_equator() {
        let equator = arc_anchor_x(30.0, 14.0, 0.0, 2);
        let one_row = arc_anchor_x(30.0, 14.0, 1.0, 2);
        let three_rows = arc_anchor_x(30.0, 14.0, 3.0, 2);
        assert!(equator >= one_row);
        assert!(one_row > three_rows);
    }

    #[test]
    fn radiating_lyrics_respect_cjk_widths_and_translation() {
        let lyrics = parse_lrc_with_translation(
            "[00:01.00]First line\n[00:05.00]在寂静的深夜听见宇宙回响的声音飘向远方\n[00:10.00]Next line",
            Some("[00:05.00]Hearing cosmic echoes drift far away in the quiet night"),
        );
        let rows = layout_arc_lyrics(ArcLyricsLayout {
            lyrics: &lyrics,
            active_index: Some(1),
            show_translation: true,
            stage_x: 0,
            stage_y: 2,
            stage_width: 100,
            stage_height: 20,
            cx_cells: 28.0,
            cy_rows: 12.0,
            r_outer_cells: 16.0,
            rms: 0.6,
            pulse_frames: 5,
            ascii: false,
        });
        assert!(rows.iter().any(|row| row.is_active));
        assert!(rows.iter().any(|row| row.is_translation));
        for row in &rows {
            let end_col = usize::from(row.text_x) + UnicodeWidthStr::width(row.text.as_str());
            assert!(
                end_col <= 100,
                "row overflowed stage width: {row:?} (end_col={end_col})"
            );
        }
    }

    #[test]
    fn wrap_cells_keeps_every_line_within_budget() {
        let wrapped = wrap_cells(
            "Scaramouche, Scaramouche, will you do the Fandango tonight",
            24,
            2,
            "…",
        );
        assert_eq!(wrapped.len(), 2);
        for line in wrapped {
            assert!(UnicodeWidthStr::width(line.as_str()) <= 24, "{line:?}");
        }
    }

    #[test]
    fn stacked_lyrics_and_breakpoints_behave_as_specified() {
        assert_eq!(classify_breakpoint(20, 10), ZenBreakpoint::Micro);
        assert_eq!(classify_breakpoint(30, 8), ZenBreakpoint::Tiny);
        assert_eq!(classify_breakpoint(48, 12), ZenBreakpoint::Narrow);
        assert_eq!(classify_breakpoint(80, 24), ZenBreakpoint::Stacked);
        assert_eq!(classify_breakpoint(120, 30), ZenBreakpoint::Arc);

        let lyrics = parse_lrc_with_translation("[00:01.00]A\n[00:02.00]B\n[00:03.00]C", None);
        let stacked = layout_stacked_lyrics(&lyrics, Some(1), false, 40, 3, true);
        assert_eq!(stacked.len(), 3);
        assert!(stacked[1].is_active);
        assert!(emission_bridge(0, 0.7, 5, true).is_ascii());
        assert_eq!(EnergyEnvelope::from_wave(&[]).rms, 0.0);
    }
}
