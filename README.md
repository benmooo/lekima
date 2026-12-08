# lekima

> NetEase Cloud Music in your terminal. Vim-first, agent-native.

`lekima` is a rewrite of the archived [benmooo/lekima](https://github.com/benmooo/lekima)
Go player as a layered Rust workspace. A small daemon owns playback; the TUI and
every CLI command are clients of the same local protocol, so music keeps playing
when you close the UI — and a code agent can drive it with one command.

```bash
brew install benmooo/tap/lekima      # or: cargo install lekima
lekima login --qr                    # opens the web player, then saves the session
lekima tui
```

```console
$ lekima play "bohemian rhapsody"
▶ Bohemian Rhapsody · Queen · A Night at the Opera   0:00 / 5:55

$ lekima status --json
{"ok":true,"data":{"status":"playing","track":{…},"volume":0.7}}
```

## Design documents

- [`docs/product-design.md`](docs/product-design.md) — users, principles, feature
  scope, keymap, agent contract, success criteria, milestones, risks.
- [`docs/system-design.md`](docs/system-design.md) — crate graph, playback state
  machine, daemon lifecycle, IPC protocol, provider adapter, security, testing,
  ADRs.
- [`docs/contracts.md`](docs/contracts.md) — what is frozen (CLI, JSON, IPC,
  MCP, HTTP), how it is tested, the change policy and the 1.0 readiness audit.
- [`docs/sprint-2/`](docs/sprint-2/) — **Provider depth** (shipped in 0.2.0):
  daily/FM/likes/toplists/lyrics pane, push events, `lekima watch` and MCP.
- [`docs/sprint-2/tui-visual-design.md`](docs/sprint-2/tui-visual-design.md) —
  the console/HUD visual language (`cyber`, `amber`, `mono`, `light` and eight
  more palettes).
- [`docs/terminal-setup.md`](docs/terminal-setup.md) — font families, sizes and
  profiles for iTerm2, Ghostty, kitty, Alacritty and WezTerm.
- [`docs/sprint-3/`](docs/sprint-3/) — **Ship 0.1**: distribution, CI,
  integration harness, queue editing, lyric translation.
- [`docs/sprint-4/`](docs/sprint-4/) — **Playback depth**: streaming spool,
  buffering, large files, sleep timer, quality switching.
- [`docs/sprint-5/`](docs/sprint-5/) — **Platform integration**: MPRIS/Now
  Playing, device picker, range seeks, gapless.
- [`docs/tui-backlog.md`](docs/tui-backlog.md) — TUI rendering, interaction and
  accessibility gaps against the visual design, ordered by priority.
- [`docs/sprint-6/`](docs/sprint-6/) — **TUI correctness** (shipped in 0.4.0):
  responsiveness, accessibility, queue confirmation, sanitization.
- [`docs/sprint-7/`](docs/sprint-7/) — **Playback hardening** (complete):
  preview duration, queue-end recovery, persistence and restart UX.
- [`docs/sprint-8/`](docs/sprint-8/) — **Offline cache and comments** (0.5.0):
  256 MiB stream cache, `lekima cache`, comments CLI/MCP/TUI.
- [`docs/sprint-9/`](docs/sprint-9/) — **Catalogue depth** (0.9.0): album and
  artist search, artist and album pages, album play/queue.
- [`docs/sprint-10/`](docs/sprint-10/) — **Daily-driver loop** (0.10.0):
  desktop notifications and durable listening history.
- [`docs/sprint-11/`](docs/sprint-11/) — **Extensions** (0.11.0): out-of-process
  plugin hooks with capability-checked commands.
- [`docs/releasing.md`](docs/releasing.md) — release flow, including
  `--registry crates-io` on this rsproxy-mirrored machine.
- [`docs/sessions/`](docs/sessions/) — archived OpenCode sessions (this rewrite,
  in full) and the exporter script.

## Status

`0.17.0` adds the `system` TUI theme and makes it the default: text and
background defer to the terminal, accents use ANSI palette slots, and selection
is reverse video, so lekima follows the terminal and OS colour scheme without
configuration. `cyber` remains available as the signature fixed palette; an
explicit `[ui] theme` is unchanged. See
[`docs/terminal-setup.md`](docs/terminal-setup.md#themes).

`0.16.0` is the contract-and-confidence slice: it freezes the
public surfaces — CLI command tree, `--json` envelope, exit codes, IPC
commands/replies, error codes, MCP tools, HTTP routes and hook capabilities —
with reviewed golden tests, adds property tests over provider mapping, and
documents the 1.0 readiness audit in [`docs/contracts.md`](docs/contracts.md).

`0.15.0` introduces TUI **Zen Mode** (`Z`, `:zen`, or `lekima tui --zen`) with
a Braille spinning disc and reactive circular FFT spectrum (`disc`, `ring`,
`orbit`), arc-contour radiating lyrics, five new light themes
(`solarized-light`, `catppuccin-latte`, `gruvbox-light`, `tokyonight-day`,
`rose-pine-dawn`), and automatic audio output fallback when the OS default
device fails to open. See
[`docs/proposals/2026-11-29-zen-mode.md`](docs/proposals/2026-11-29-zen-mode.md).

`0.14.0` adds live audio output device switching and automatic hot-swap
recovery: `lekima audio-device <name|default>` switches the running daemon in
place without restarting, MCP (`list_devices`, `set_audio_device`), HTTP
(`GET /v1/devices`, `POST /v1/command`), `HOOK_CAPABILITIES`, and the TUI
(`:device` and the Settings `OUTPUT` row) all follow the live sink, and
disconnecting headphones or changing the system default recovers without losing
track position. See [`docs/sprint-13/`](docs/sprint-13/).

`0.13.0` adds playlist editing end to end: `lekima playlist create|rename|describe|add|remove|delete`,
MCP and HTTP tools, a TUI playlist pane (`P`) with y/n delete, and the first
provider write endpoints in `ncmapi 1.10`. See [`docs/sprint-12/`](docs/sprint-12/).

`0.12.0` is the TUI design-system release: `lekima ui` reports and writes theme,
glyphs, density, motion and lyric offset without a daemon; every palette meets
the documented contrast floors; the HUD keeps its single-row order while the
state, list, empty-state and alert surfaces share one visual language;
`LEKIMA_COLOR` downgrades to 256/16/mono; reduced motion stops idle repainting;
and `docs/screenshots/` holds 36 reviewable text fixtures.

`0.11.1` makes buffered-range shading honest on variable-bitrate streams: the
rail now follows the decoder's own byte-to-time curve instead of a constant
bitrate, so the shaded region matches the bytes that are really on disk.

`0.11.0` adds plugin hooks: `[hooks.<name>]` starts an external process, streams
sequenced events to its stdin, and accepts only the action commands it declares
in `capabilities`. Nothing runs inside the daemon, and `lekima doctor` reports
every hook. See [`docs/sprint-11/`](docs/sprint-11/).

`0.10.1` moves the search category onto the prompt line as icons (`♪ ▣ ☺ ≡`),
names it in the results header, and re-runs the query when `Ctrl-1..5` changes
it. The same glyphs now label the sidebar and the queue, history and lyrics
panes, with ASCII twins for `--glyphs ascii`.

`0.10.0` starts the daily-driver loop: desktop notifications on track change
(opt in with `[notifications] on_track_change = true`) and a durable listening
history — `lekima history`, MCP `history`, `GET /v1/history` and an `H` pane in
the TUI. See [`docs/sprint-10/`](docs/sprint-10/).

`0.9.2` adds the MCP `queue_album` tool and catalogue preview modes.

`0.9.1` hardens catalogue depth: provider 404s are `not_found`, search
filters/loading/stale replies stay coherent, interrupted artist/album/search
pages refetch from history, and album results carry the artist. See
[`docs/sprint-9/`](docs/sprint-9/).

`0.8.0` redesigns the console surfaces: the comments pane becomes a wrapped
feed with likes, dates and replies; notices and errors become bordered alert
panels; and an empty library shows the `LEKIMA` wordmark with key hints.

`0.9.0` adds catalogue depth: merged search across tracks, albums, artists and
playlists, artist pages with paginated albums, album pages with their track
list, and album play/queue from the TUI, CLI, MCP and HTTP. See
[`docs/sprint-9/`](docs/sprint-9/).

`0.7.0` adds token-guarded HTTP control: `lekima serve --http` exposes status,
queue and the allowlisted command surface, plus a built-in neon web remote at
`/` for phones.

`0.6.0` adds the assisted web login: `lekima login --qr` opens the web player
in a dedicated Chrome profile, opens the login dialog, captures the session and
closes the browser; `--no-browser` keeps the terminal QR. Provider requests
reuse one device id and send browser-like headers through `ncmapi` 1.8.

`0.5.2` fixes the first-run `lekima login --qr` failure on a fresh install by
creating the state directories before the provider writes `session.cookies`.

`0.5.1` moves track comments onto `ncmapi` 1.7's public comments endpoint and
drops the adapter's direct HTTP dependency.

`0.5.0` adds a 256 MiB offline stream cache (`lekima cache`) with `CACHE`
playback status and offline fallback, plus public track comments in the CLI, MCP
and a scrollable TUI pane (`C`).

`0.4.1` fixes gapless previews and track transitions: boundary sources fire
once, a new track starts at zero, and stale status polls can no longer flip the
track, progress or lyrics back to the previous song.

`0.4.0` is a TUI and playback-reliability release: a width-aware HUD with
buffered-range shading, a light palette and `LEKIMA_THEME`, count and pane keys,
a searchable/editable prompt with history, queue transport controls and a
live-updating queue with remaining time. Gapless preloads now carry track ids,
and FM prefetch publishes queue events. Earlier releases added platform
integration, streaming, the agent surface and the first public packages.
`0.1.1` was the first public release: crates.io, GitHub release binaries and a
Homebrew tap. See [install](docs/install.md) and [first run](docs/first-run.md).

Working: search, playlists, timed lyrics, browser-assisted login, daily mix,
personal FM, likes, charts, the music cloud, playback through a background
daemon, a vim-driven TUI (responsive HUD, real spectrum, buffered shading,
lyrics pane, history, UI settings, eighteen themes including a `system` theme
that inherits the terminal palette), device selection, gapless playback,
MPRIS/Now Playing, push events (`lekima watch`), an MCP stdio server
(`lekima mcp`) and token-guarded HTTP control with a built-in phone remote
(`lekima serve --http`, see [docs/http.md](docs/http.md)). `ncmapi` 1.10 is
published on crates.io.

```console
$ lekima login --qr          # opens the web player in Chrome
$ lekima playlist list
$ lekima playlist show 3778678 | head
$ lekima playlist create "Late night" --private
$ lekima playlist add <PLAYLIST-ID> --ids 424474737
$ lekima tui
```

The design documents mark what is **now**, **next** and **later** — treat them
as the plan of record.

## Workspace

| Crate | Purpose |
| --- | --- |
| `lekima-domain` | Entities, queue rules, playback state, ports. No I/O. |
| `lekima-core` | `Player`: orchestration and transitions. |
| `lekima-config` | Paths, `config.toml`, `0600` session storage. |
| `lekima-ipc` | JSON-lines protocol over a Unix socket. |
| `lekima-ncm` | `MusicService` adapter over [`ncmapi`](https://crates.io/crates/ncmapi). |
| `lekima-audio` | `AudioEngine` adapter over rodio. |
| `lekima-platform` | OS media integration: MPRIS (Linux), Now Playing (macOS). |
| `lekima-tui` | ratatui frontend. |
| `lekima` | `lekima` binary and daemon. |

## Development

```bash
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

Hermetic runs (no writes to your real config):

```bash
LEKIMA_CONFIG_DIR=$(mktemp -d) cargo run -p lekima -- status --json
```

## License

MIT. `lekima` is an unofficial client and is not affiliated with NetEase.
