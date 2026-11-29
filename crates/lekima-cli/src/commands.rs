//! Command dispatch: the composition root that wires adapters to the CLI.

use std::{
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

use clap::CommandFactory;
use lekima_config::{Config, FileCredentials, HistoryStore, Paths};
use lekima_domain::{CredentialsStore, MusicService, PlaybackState};
use lekima_ipc::{
    Command, ErrorCode, EventKind, FmAction, PlayTarget, Reply, call, is_running, watch,
};
use lekima_ncm::{NcmMusicService, NcmOptions};

use crate::{
    browser_login,
    cli::{
        AlbumCommand, ArtistCommand, CacheCommand, Cli, DaemonCommand, FmCommand, PlaylistCommand,
        QueueCommand, TopCommand, ToplistCommand,
    },
    daemon,
    output::{self, Failure},
};

pub async fn execute(cli: Cli, paths: Paths, config: Config) -> Result<(), Failure> {
    let socket = cli.socket.clone().unwrap_or_else(|| paths.socket());
    let json = cli.json;

    match cli.command {
        TopCommand::Tui { zen } => {
            ensure_daemon(&socket, &paths, &config).await?;
            let preferences = lekima_tui::UiPreferences {
                theme: config.ui.theme.clone(),
                glyphs: config.ui.glyphs.clone(),
                density: config.ui.density.clone(),
                motion: config.ui.motion.clone(),
                lyrics_offset_ms: config.ui.lyrics_offset_ms,
                lyrics_translation: config.ui.lyrics_translation,
                zen_style: config.ui.zen_style.clone(),
            };
            let devices = lekima_audio::devices()
                .unwrap_or_default()
                .into_iter()
                .map(|device| device.name)
                .collect();
            let changed = lekima_tui::run(socket, preferences, devices, zen)
                .await
                .map_err(|error| Failure::internal(error.to_string()))?;
            if let Some(preferences) = changed
                && let Err(error) = lekima_config::save_ui(
                    &paths.config_file(),
                    &preferences.theme,
                    &preferences.glyphs,
                    &preferences.density,
                    &preferences.motion,
                    preferences.lyrics_offset_ms,
                    preferences.lyrics_translation,
                    &preferences.zen_style,
                )
            {
                tracing::warn!(%error, "failed to persist UI settings");
            }
            Ok(())
        }

        TopCommand::Serve { http, bind } => {
            if !http {
                return Err(Failure::usage(
                    "run `lekima serve --http` to start the HTTP control API",
                ));
            }
            crate::serve::http(&paths, socket, bind, json).await
        }

        TopCommand::Play {
            query,
            ids,
            playlist,
        } => {
            let target = if !ids.is_empty() {
                PlayTarget::Tracks {
                    ids: ids.into_iter().map(Into::into).collect(),
                }
            } else if let Some(id) = playlist {
                PlayTarget::Playlist { id: id.into() }
            } else {
                let query = query.join(" ");
                if query.trim().is_empty() {
                    return Err(Failure::usage(
                        "nothing to play: pass a query, --id or --playlist",
                    ));
                }
                PlayTarget::Query { query }
            };
            let reply = daemon_call(&socket, &paths, &config, Command::Play { target }).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Pause => simple(&socket, &paths, &config, Command::Pause, json).await,
        TopCommand::Resume => simple(&socket, &paths, &config, Command::Resume, json).await,
        TopCommand::Toggle => simple(&socket, &paths, &config, Command::Toggle, json).await,
        TopCommand::Stop => simple(&socket, &paths, &config, Command::Stop, json).await,
        TopCommand::Next => simple(&socket, &paths, &config, Command::Next, json).await,
        TopCommand::Prev => simple(&socket, &paths, &config, Command::Prev, json).await,

        TopCommand::Seek { position } => {
            let offset = parse_position(&position)?;
            let target = if offset < 0 || position.trim_start().starts_with('+') {
                let reply = daemon_call(&socket, &paths, &config, Command::Status).await?;
                let state = state_of(&reply)?;
                let base = i64::try_from(state.position_ms).unwrap_or(i64::MAX);
                u64::try_from((base + offset).max(0)).unwrap_or(0)
            } else {
                u64::try_from(offset).unwrap_or(0)
            };
            let reply = daemon_call(
                &socket,
                &paths,
                &config,
                Command::Seek {
                    position_ms: target,
                },
            )
            .await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Volume {
            level,
            mute,
            unmute,
        } => {
            let command = if mute || unmute {
                let reply = daemon_call(&socket, &paths, &config, Command::Status).await?;
                let state = state_of(&reply)?;
                let desired = mute;
                if state.muted == desired {
                    Command::Status
                } else {
                    Command::ToggleMute
                }
            } else {
                let level = level
                    .ok_or_else(|| Failure::usage("pass a level (0-100), --mute or --unmute"))?;
                Command::SetVolume {
                    level: parse_volume(&level)?,
                }
            };
            let reply = daemon_call(&socket, &paths, &config, command).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Daily { play } => {
            let reply = daemon_call(&socket, &paths, &config, Command::Daily { play }).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Fm { action } => {
            let action = match action {
                FmCommand::Start => FmAction::Start,
                FmCommand::Next { trash } => FmAction::Next { trash },
                FmCommand::Stop => FmAction::Stop,
            };
            let reply = daemon_call(&socket, &paths, &config, Command::Fm { action }).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Toplist { action } => match action {
            ToplistCommand::List => {
                let service = service(&paths, &config)?;
                let toplists = bounded(service.toplists()).await?;
                output::print_reply(&Reply::Toplists { toplists }, json);
                Ok(())
            }
            ToplistCommand::Show { id, play } => {
                if play {
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::Play {
                            target: PlayTarget::Playlist { id: id.into() },
                        },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                } else {
                    let service = service(&paths, &config)?;
                    let tracks = bounded(service.playlist_tracks(id.into())).await?;
                    output::print_reply(&Reply::Tracks { tracks }, json);
                }
                Ok(())
            }
        },

        TopCommand::Cloud {
            limit,
            offset,
            play,
        } => {
            let reply = daemon_call(
                &socket,
                &paths,
                &config,
                Command::Cloud {
                    limit,
                    offset,
                    play,
                },
            )
            .await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Like { id, unlike } => {
            let reply = daemon_call(
                &socket,
                &paths,
                &config,
                Command::Like {
                    id: id.map(Into::into),
                    liked: !unlike,
                },
            )
            .await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Liked { play } => {
            let reply = daemon_call(&socket, &paths, &config, Command::Liked { play }).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Queue { action } => match action.unwrap_or(QueueCommand::List) {
            QueueCommand::List => {
                let reply = daemon_call(&socket, &paths, &config, Command::Queue).await?;
                output::print_reply(&reply, json);
                Ok(())
            }
            QueueCommand::Add { query, ids, next } => {
                let ids = if ids.is_empty() {
                    let query = query.join(" ");
                    if query.trim().is_empty() {
                        return Err(Failure::usage("pass a query or --id"));
                    }
                    let service = service(&paths, &config)?;
                    let results =
                        bounded(service.search(&query, lekima_domain::SearchKind::Track, 25, 0))
                            .await?;
                    if results.tracks.is_empty() {
                        return Err(Failure::new(
                            ErrorCode::NotFound,
                            format!("no tracks matched `{query}`"),
                        ));
                    }
                    results.tracks.into_iter().map(|track| track.id).collect()
                } else {
                    ids.into_iter().map(Into::into).collect()
                };
                let reply = daemon_call(
                    &socket,
                    &paths,
                    &config,
                    Command::Enqueue { tracks: ids, next },
                )
                .await?;
                output::print_reply(&reply, json);
                Ok(())
            }
            QueueCommand::Remove { index } => {
                let reply =
                    daemon_call(&socket, &paths, &config, Command::QueueRemove { index }).await?;
                output::print_reply(&reply, json);
                Ok(())
            }
            QueueCommand::Move { from, to } => {
                let reply =
                    daemon_call(&socket, &paths, &config, Command::QueueMove { from, to }).await?;
                output::print_reply(&reply, json);
                Ok(())
            }
            QueueCommand::Clear => {
                simple(&socket, &paths, &config, Command::ClearQueue, json).await
            }
        },

        TopCommand::Search {
            query,
            kind,
            limit,
            offset,
        } => {
            let query = query.join(" ");
            let service = service(&paths, &config)?;
            let results = bounded(service.search(&query, kind.into(), limit, offset)).await?;
            output::print_reply(
                &Reply::Search {
                    query,
                    kind: kind.into(),
                    results,
                },
                json,
            );
            Ok(())
        }

        TopCommand::Artist { action } => {
            let service = service(&paths, &config)?;
            match action {
                ArtistCommand::Show { id } => {
                    let artist = bounded(service.artist(id.into())).await?;
                    output::print_reply(&Reply::Artist { artist }, json);
                }
                ArtistCommand::Albums { id, limit, offset } => {
                    let page = bounded(service.artist_albums(id.into(), limit, offset)).await?;
                    output::print_reply(&Reply::ArtistAlbums { page }, json);
                }
            }
            Ok(())
        }

        TopCommand::Album { action } => match action {
            AlbumCommand::Show { id } => {
                let service = service(&paths, &config)?;
                let detail = bounded(service.album(id.into())).await?;
                output::print_reply(&Reply::Album { detail }, json);
                Ok(())
            }
            AlbumCommand::Play { id } => {
                let reply = daemon_call(
                    &socket,
                    &paths,
                    &config,
                    Command::Play {
                        target: PlayTarget::Album { id: id.into() },
                    },
                )
                .await?;
                output::print_reply(&reply, json);
                Ok(())
            }
            AlbumCommand::Queue { id, next } => {
                daemon_call(
                    &socket,
                    &paths,
                    &config,
                    Command::QueueAlbum {
                        id: id.into(),
                        next,
                    },
                )
                .await?;
                if json {
                    output::emit_json(
                        true,
                        Some(serde_json::json!({"queued": id, "next": next})),
                        None,
                    );
                    Ok(())
                } else {
                    crate::say!("queued album {id}{}", if next { " next" } else { "" });
                    Ok(())
                }
            }
        },

        TopCommand::Playlist { action } => {
            let service = service(&paths, &config)?;
            match action {
                PlaylistCommand::List => {
                    let playlists = bounded(service.playlists(None)).await?;
                    output::print_reply(&Reply::Playlists { playlists }, json);
                }
                PlaylistCommand::Show { id } => {
                    let tracks = bounded(service.playlist_tracks(id.into())).await?;
                    output::print_reply(&Reply::Tracks { tracks }, json);
                }
                PlaylistCommand::Create {
                    name,
                    description,
                    private,
                } => {
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::PlaylistCreate {
                            name,
                            description: description.unwrap_or_default(),
                            private,
                        },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                }
                PlaylistCommand::Rename { id, name } => {
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::PlaylistUpdate {
                            id: id.into(),
                            name: Some(name),
                            description: None,
                        },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                }
                PlaylistCommand::Describe { id, description } => {
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::PlaylistUpdate {
                            id: id.into(),
                            name: None,
                            description: Some(description),
                        },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                }
                PlaylistCommand::Add { id, ids } => {
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::PlaylistAdd {
                            id: id.into(),
                            tracks: ids.iter().copied().map(Into::into).collect(),
                        },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                }
                PlaylistCommand::Remove { id, ids } => {
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::PlaylistRemove {
                            id: id.into(),
                            tracks: ids.iter().copied().map(Into::into).collect(),
                        },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                }
                PlaylistCommand::Delete { id, yes } => {
                    if !yes {
                        return Err(Failure::new(
                            ErrorCode::BadRequest,
                            "pass --yes to delete a playlist".to_owned(),
                        ));
                    }
                    let reply = daemon_call(
                        &socket,
                        &paths,
                        &config,
                        Command::PlaylistDelete { id: id.into() },
                    )
                    .await?;
                    output::print_reply(&reply, json);
                }
            }
            Ok(())
        }

        TopCommand::Lyrics { id, translate } => {
            let reply = daemon_call(
                &socket,
                &paths,
                &config,
                Command::Lyrics {
                    id: id.map(Into::into),
                },
            )
            .await?;
            if json {
                output::print_reply(&reply, true);
            } else if let Reply::Lyrics { lyrics, .. } = &reply {
                let text = if translate {
                    lyrics.plain_translated()
                } else {
                    lyrics.plain()
                };
                crate::say!("{text}");
            } else {
                output::print_reply(&reply, false);
            }
            Ok(())
        }

        TopCommand::Comments { id, limit, offset } => {
            if limit == 0 || limit > 100 {
                return Err(Failure::new(
                    ErrorCode::BadRequest,
                    "comment limit must be between 1 and 100",
                ));
            }
            let reply = daemon_call(
                &socket,
                &paths,
                &config,
                Command::Comments {
                    id: id.map(Into::into),
                    limit,
                    offset,
                },
            )
            .await?;
            if json {
                output::print_reply(&reply, true);
            } else if let Reply::Comments { comments, .. } = &reply {
                output::print_comments(comments);
            } else {
                output::print_reply(&reply, false);
            }
            Ok(())
        }

        TopCommand::Sleep { spec } => {
            let minutes = parse_sleep(&spec)?;
            let reply = daemon_call(&socket, &paths, &config, Command::Sleep { minutes }).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Quality { quality } => {
            let Some(quality) = quality else {
                let reply = daemon_call(&socket, &paths, &config, Command::Status).await?;
                output::print_reply(&reply, json);
                return Ok(());
            };
            let quality: lekima_domain::Quality = quality.into();
            if let Err(error) = lekima_config::save_quality(&paths.config_file(), quality.as_str())
            {
                tracing::warn!(%error, "failed to persist quality");
            }
            let reply =
                daemon_call(&socket, &paths, &config, Command::SetQuality { quality }).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Status => {
            let reply = daemon_call(&socket, &paths, &config, Command::Status).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Hooks => {
            let reply = daemon_call(&socket, &paths, &config, Command::Hooks).await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::History { limit } => {
            let reply = daemon_call(
                &socket,
                &paths,
                &config,
                Command::History { limit: Some(limit) },
            )
            .await?;
            output::print_reply(&reply, json);
            Ok(())
        }

        TopCommand::Login {
            cookie_file,
            qr,
            no_browser,
        } => login(&paths, &socket, &config, cookie_file, qr, no_browser, json).await,

        TopCommand::Logout => logout(&paths, &socket, json).await,

        TopCommand::Whoami => {
            let service = service(&paths, &config)?;
            let user = bounded(service.current_user()).await?;
            output::print_reply(&Reply::User { user }, json);
            Ok(())
        }

        TopCommand::Devices => {
            let devices = lekima_audio::devices()?;
            let live_active = if is_running(&socket).await {
                match call(&socket, Command::Status).await {
                    Ok(Reply::Status { state }) => state.output_device,
                    _ => None,
                }
            } else {
                None
            };
            let active_name = live_active.as_deref().or(config.audio.device.as_deref());
            if json {
                let list: Vec<_> = devices
                    .iter()
                    .map(|device| {
                        serde_json::json!({
                            "name": device.name,
                            "default": device.is_default,
                            "active": active_name == Some(device.name.as_str()),
                        })
                    })
                    .collect();
                output::emit_json(
                    true,
                    Some(serde_json::json!({
                        "devices": list,
                        "configured": config.audio.device,
                        "active": active_name,
                    })),
                    None,
                );
            } else if devices.is_empty() {
                crate::say!("no output devices found");
            } else {
                for device in devices {
                    let default = if device.is_default { "*" } else { " " };
                    let active = if active_name == Some(device.name.as_str()) {
                        ">"
                    } else {
                        " "
                    };
                    crate::say!(
                        "{default}{active} {}",
                        lekima_domain::sanitize_line(&device.name)
                    );
                }
            }
            Ok(())
        }

        TopCommand::AudioDevice { device } => {
            let selection = if device == "default" {
                None
            } else {
                let devices = lekima_audio::devices()?;
                if !devices.iter().any(|candidate| candidate.name == device) {
                    return Err(Failure::new(
                        ErrorCode::NotFound,
                        format!("no output device named `{device}`"),
                    ));
                }
                Some(device)
            };
            let live = if is_running(&socket).await {
                match call(
                    &socket,
                    Command::SetAudioDevice {
                        device: selection.clone(),
                    },
                )
                .await?
                {
                    Reply::Status { state } => state.output_device,
                    _ => None,
                }
            } else {
                None
            };
            lekima_config::save_audio_device(&paths.config_file(), selection.as_deref())?;
            if json {
                output::emit_json(
                    true,
                    Some(serde_json::json!({
                        "device": selection,
                        "active": live,
                        "live": live.is_some(),
                    })),
                    None,
                );
            } else if let Some(active) = live {
                crate::say!(
                    "audio device switched to `{}`",
                    lekima_domain::sanitize_line(&active)
                );
            } else if let Some(device) = selection {
                crate::say!(
                    "audio device set to `{}`; the next daemon start uses it",
                    lekima_domain::sanitize_line(&device)
                );
            } else {
                crate::say!("audio device reset to the system default");
            }
            Ok(())
        }

        TopCommand::MediaHost => {
            #[cfg(target_os = "macos")]
            {
                lekima_platform::run_host()
                    .map_err(|error| Failure::new(ErrorCode::Internal, error.to_string()))?;
                Ok(())
            }
            #[cfg(not(target_os = "macos"))]
            {
                Err(Failure::new(
                    ErrorCode::Unsupported,
                    "media-host is only available on macOS",
                ))
            }
        }

        TopCommand::Cache { action } => {
            let root = paths.cache_dir().join("streams");
            match action {
                CacheCommand::Status => {
                    let cache = lekima_audio::StreamCache::new(
                        root,
                        config.cache.limit_mb,
                        config.cache.enabled,
                    );
                    let stats = cache.stats();
                    if json {
                        let value = serde_json::to_value(&stats).map_err(|error| {
                            Failure::new(ErrorCode::Internal, error.to_string())
                        })?;
                        output::emit_json(true, Some(value), None);
                    } else {
                        crate::say!(
                            "cache: {} files, {:.1} MiB / {:.1} MiB ({}) at {}",
                            stats.files,
                            stats.bytes as f64 / 1_048_576.0,
                            stats.limit_bytes as f64 / 1_048_576.0,
                            if stats.enabled { "enabled" } else { "disabled" },
                            stats.path.display()
                        );
                    }
                }
                CacheCommand::Clear => {
                    let cache = lekima_audio::StreamCache::new(
                        root,
                        config.cache.limit_mb,
                        config.cache.enabled,
                    );
                    let removed = cache.clear().map_err(|error| {
                        Failure::new(ErrorCode::Internal, format!("clear cache: {error}"))
                    })?;
                    if json {
                        output::emit_json(
                            true,
                            Some(serde_json::json!({ "removed": removed })),
                            None,
                        );
                    } else {
                        crate::say!("removed {removed} cached stream(s)");
                    }
                }
                CacheCommand::Limit { mb } => {
                    if mb == 0 {
                        return Err(Failure::new(
                            ErrorCode::BadRequest,
                            "cache limit must be at least 1 MiB",
                        ));
                    }
                    lekima_config::save_cache(&paths.config_file(), config.cache.enabled, mb)?;
                    restart_daemon(&socket).await;
                    if json {
                        output::emit_json(true, Some(serde_json::json!({ "limit_mb": mb })), None);
                    } else {
                        crate::say!("cache limit set to {mb} MiB");
                    }
                }
                CacheCommand::On | CacheCommand::Off => {
                    let enabled = matches!(action, CacheCommand::On);
                    lekima_config::save_cache(
                        &paths.config_file(),
                        enabled,
                        config.cache.limit_mb,
                    )?;
                    restart_daemon(&socket).await;
                    if json {
                        output::emit_json(
                            true,
                            Some(serde_json::json!({ "enabled": enabled })),
                            None,
                        );
                    } else {
                        crate::say!("cache {}", if enabled { "enabled" } else { "disabled" });
                    }
                }
            }
            Ok(())
        }
        TopCommand::Themes => {
            let themes: Vec<&str> = lekima_tui::THEMES.to_vec();
            if json {
                output::emit_json(
                    true,
                    Some(serde_json::json!({
                        "themes": themes,
                        "current": config.ui.theme,
                    })),
                    None,
                );
            } else {
                for theme in themes {
                    let marker = if theme == config.ui.theme { "*" } else { " " };
                    crate::say!("{marker} {theme}");
                }
            }
            Ok(())
        }

        TopCommand::Ui {
            theme,
            glyphs,
            density,
            motion,
            lyrics_offset,
            translation,
            zen_style,
        } => {
            let mut ui = config.ui.clone();
            let changed = theme.is_some()
                || glyphs.is_some()
                || density.is_some()
                || motion.is_some()
                || lyrics_offset.is_some()
                || translation.is_some()
                || zen_style.is_some();
            if let Some(value) = theme {
                ui.theme = lekima_tui::Theme::canonical_name(&value)
                    .filter(|name| *name == "auto" || lekima_tui::THEMES.contains(name))
                    .ok_or_else(|| {
                        Failure::usage(format!(
                            "unknown theme `{}`; choose one of {}, auto",
                            value.trim(),
                            lekima_tui::THEMES.join(", ")
                        ))
                    })?
                    .to_owned();
            }
            if let Some(value) = glyphs {
                ui.glyphs = ui_choice("glyph set", &value, &["unicode", "ascii"])?;
            }
            if let Some(value) = density {
                ui.density = ui_choice("density", &value, &["compact", "comfortable"])?;
            }
            if let Some(value) = motion {
                ui.motion = ui_choice("motion", &value, &["auto", "full", "reduced"])?;
            }
            if let Some(value) = lyrics_offset {
                if value.unsigned_abs() > 10_000 {
                    return Err(Failure::usage(
                        "lyrics offset must stay within ±10 seconds (10000 ms)",
                    ));
                }
                ui.lyrics_offset_ms = value;
            }
            if let Some(value) = translation {
                ui.lyrics_translation = matches!(
                    ui_choice("translation", &value, &["on", "off"])?.as_str(),
                    "on"
                );
            }
            if let Some(value) = zen_style {
                ui.zen_style = lekima_tui::ZenStyle::canonical_name(&value)
                    .ok_or_else(|| {
                        Failure::usage(format!(
                            "unknown zen style `{}`; choose one of {}",
                            value.trim(),
                            lekima_tui::ZEN_STYLES.join(", ")
                        ))
                    })?
                    .to_owned();
            }
            if changed {
                lekima_config::save_ui(
                    &paths.config_file(),
                    &ui.theme,
                    &ui.glyphs,
                    &ui.density,
                    &ui.motion,
                    ui.lyrics_offset_ms,
                    ui.lyrics_translation,
                    &ui.zen_style,
                )?;
            }
            if json {
                output::emit_json(
                    true,
                    Some(serde_json::json!({
                        "theme": ui.theme,
                        "glyphs": ui.glyphs,
                        "density": ui.density,
                        "motion": ui.motion,
                        "resolved_theme": lekima_tui::Theme::resolved_name(&ui.theme),
                        "lyrics_offset_ms": ui.lyrics_offset_ms,
                        "lyrics_translation": ui.lyrics_translation,
                        "zen_style": ui.zen_style,
                    })),
                    None,
                );
            } else {
                crate::say!(
                    "theme {} · glyphs {} · density {} · motion {} · translation {} · zen {}",
                    ui.theme,
                    ui.glyphs,
                    ui.density,
                    ui.motion,
                    if ui.lyrics_translation { "on" } else { "off" },
                    ui.zen_style
                );
            }
            Ok(())
        }

        TopCommand::Mcp => crate::mcp::serve(socket, &paths, &config).await,

        TopCommand::Watch { events, since } => {
            if !is_running(&socket).await {
                return Err(Failure::new(
                    ErrorCode::Daemon,
                    format!(
                        "no daemon at {}; start it with `lekima daemon start`",
                        socket.display()
                    ),
                ));
            }
            let kinds = parse_event_kinds(events.as_deref())?;
            let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
            let watch_socket = socket.clone();
            tokio::spawn(async move {
                loop {
                    if watch(&watch_socket, kinds.clone(), since, sender.clone())
                        .await
                        .is_err()
                    {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    } else {
                        break;
                    }
                }
            });

            loop {
                tokio::select! {
                    Some(frame) = receiver.recv() => {
                        if let Ok(encoded) = serde_json::to_string(&frame) {
                            crate::say!("{encoded}");
                        }
                    }
                    _ = tokio::signal::ctrl_c() => break,
                }
            }
            Ok(())
        }

        TopCommand::Daemon { action } => {
            daemon_command(action, &socket, &paths, &config, json).await
        }

        TopCommand::Doctor => doctor(&socket, &paths, &config, json).await,

        TopCommand::Capabilities => {
            let tree = command_tree(&Cli::command());
            if json {
                output::emit_json(true, Some(tree), None);
            } else {
                let encoded = serde_json::to_string_pretty(&tree)
                    .map_err(|error| Failure::internal(error.to_string()))?;
                crate::say!("{encoded}");
            }
            Ok(())
        }

        TopCommand::Completions { shell } => {
            let mut command = Cli::command();
            clap_complete::generate(shell, &mut command, "lekima", &mut std::io::stdout());
            Ok(())
        }
    }
}

async fn simple(
    socket: &Path,
    paths: &Paths,
    config: &Config,
    command: Command,
    json: bool,
) -> Result<(), Failure> {
    let reply = daemon_call(socket, paths, config, command).await?;
    output::print_reply(&reply, json);
    Ok(())
}

/// Provider calls are bounded so an agent invocation never hangs.
const PROVIDER_TIMEOUT: Duration = Duration::from_secs(30);

async fn bounded<F, T>(future: F) -> Result<T, Failure>
where
    F: std::future::Future<Output = Result<T, lekima_domain::DomainError>>,
{
    match tokio::time::timeout(PROVIDER_TIMEOUT, future).await {
        Ok(result) => result.map_err(Into::into),
        Err(_) => Err(Failure::new(
            ErrorCode::Backend,
            "the music provider did not answer within 30 seconds",
        )),
    }
}

fn service(paths: &Paths, config: &Config) -> Result<NcmMusicService, Failure> {
    NcmMusicService::new(NcmOptions {
        device_id_path: paths.device_file(),
        cache: config.provider.cache,
        cache_ttl: Duration::from_secs(config.provider.cache_ttl_secs),
        ..NcmOptions::new(paths.session_file())
    })
    .map_err(Into::into)
}

pub(crate) async fn daemon_call(
    socket: &Path,
    paths: &Paths,
    config: &Config,
    command: Command,
) -> Result<Reply, Failure> {
    match call(socket, command.clone()).await {
        Ok(reply) => Ok(reply),
        Err(error) if error.is_not_running() && config.daemon.autostart => {
            daemon::spawn_detached(socket, &paths.log_file())
                .map_err(|error| Failure::new(ErrorCode::Daemon, error.to_string()))?;
            daemon::wait_until_running(socket, Duration::from_secs(10)).await?;
            call(socket, command).await.map_err(Into::into)
        }
        Err(error) => Err(error.into()),
    }
}

async fn ensure_daemon(socket: &Path, paths: &Paths, config: &Config) -> Result<(), Failure> {
    if is_running(socket).await {
        return Ok(());
    }
    if !config.daemon.autostart {
        return Err(Failure::new(
            ErrorCode::Daemon,
            format!(
                "no daemon at {} and autostart is disabled",
                socket.display()
            ),
        ));
    }
    daemon::spawn_detached(socket, &paths.log_file())
        .map_err(|error| Failure::new(ErrorCode::Daemon, error.to_string()))?;
    daemon::wait_until_running(socket, Duration::from_secs(10)).await
}

fn state_of(reply: &Reply) -> Result<PlaybackState, Failure> {
    match reply {
        Reply::Status { state } => Ok(state.clone()),
        _ => Err(Failure::internal("daemon returned an unexpected reply")),
    }
}

async fn login(
    paths: &Paths,
    socket: &Path,
    config: &Config,
    cookie_file: Option<PathBuf>,
    qr: bool,
    no_browser: bool,
    json: bool,
) -> Result<(), Failure> {
    if qr {
        return login_with_qr(paths, socket, config, no_browser, json).await;
    }

    let cookie = match cookie_file {
        Some(path) if path == Path::new("-") => read_stdin()?,
        Some(path) => std::fs::read_to_string(&path).map_err(|error| {
            Failure::usage(format!("failed to read {}: {error}", path.display()))
        })?,
        None => read_stdin()?,
    };
    let cookie = cookie.trim().to_owned();
    if !cookie.contains('=') || !cookie.to_ascii_uppercase().contains("MUSIC_U") {
        return Err(Failure::usage(
            "that does not look like a music.163.com cookie header (expected `MUSIC_U=…`)",
        ));
    }

    FileCredentials::new(paths.session_file()).save(&cookie)?;
    restart_daemon(socket).await;

    if json {
        output::emit_json(
            true,
            Some(serde_json::json!({ "saved": true, "session_file": paths.session_file() })),
            None,
        );
    } else {
        crate::say!(
            "session saved to {}; the next command starts a fresh daemon",
            paths.session_file().display()
        );
    }
    Ok(())
}

async fn login_with_qr(
    paths: &Paths,
    socket: &Path,
    config: &Config,
    no_browser: bool,
    json: bool,
) -> Result<(), Failure> {
    use lekima_domain::QrStatus;

    if !no_browser && let Some(browser) = browser_login::discover_browser() {
        let label = browser
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("the browser");
        if json {
            eprintln!(
                "opening {label}: sign in in the window; it closes when the session is saved"
            );
        } else {
            crate::say!(
                "opening {label}: sign in in the window; it closes when the session is saved"
            );
        }
        match browser_login::sign_in(&browser, &paths.session_file(), &paths.web_login_dir()).await
        {
            Ok(()) => {
                let nickname = match service(paths, config) {
                    Ok(service) => bounded(service.current_user())
                        .await
                        .ok()
                        .flatten()
                        .map(|user| user.nickname),
                    Err(_) => None,
                };
                restart_daemon(socket).await;
                if json {
                    output::emit_json(
                        true,
                        Some(serde_json::json!({
                            "signed_in": true,
                            "via": "browser",
                            "nickname": nickname,
                        })),
                        None,
                    );
                } else {
                    let label = nickname.map_or_else(String::new, |name| format!(" as {name}"));
                    crate::say!("signed in{label} via the web player");
                }
                return Ok(());
            }
            Err(error) => {
                if json {
                    eprintln!(
                        "browser sign-in did not finish ({error}); falling back to the terminal QR"
                    );
                } else {
                    crate::say!("browser sign-in did not finish ({error}); using the terminal QR");
                }
            }
        }
    }

    let service = service(paths, config)?;
    let started = bounded(service.qr_start()).await?;
    if json {
        output::emit_json(
            true,
            Some(serde_json::json!({ "key": started.key, "url": started.url })),
            None,
        );
    } else {
        crate::say!("Scan with the NetEase Cloud Music mobile app:\n");
        crate::say!("{}", render_qr(&started.url)?);
        crate::say!("or open {}\n", started.url);
    }

    let mut announced_scanned = false;
    // Five minutes: enough for a phone unlock, 2FA or a slow camera.
    for _ in 0..150 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        match bounded(service.qr_poll(&started.key)).await {
            Ok(QrStatus::Waiting) => {}
            Ok(QrStatus::Scanned) => {
                if !announced_scanned {
                    announced_scanned = true;
                    if !json {
                        crate::say!("scanned — confirm on your phone");
                    }
                }
            }
            Ok(QrStatus::Confirmed { nickname }) => {
                restart_daemon(socket).await;
                if json {
                    output::emit_json(
                        true,
                        Some(serde_json::json!({ "signed_in": true, "nickname": nickname })),
                        None,
                    );
                } else {
                    let label = nickname.map_or_else(String::new, |name| format!(" as {name}"));
                    crate::say!("signed in{label}");
                }
                return Ok(());
            }
            Ok(QrStatus::Expired) => {
                return Err(Failure::new(
                    ErrorCode::Unauthorized,
                    "the QR code expired; run `lekima login --qr` again",
                ));
            }
            Err(failure) => return Err(failure),
        }
    }

    Err(Failure::new(
        ErrorCode::Backend,
        "timed out waiting for QR confirmation (scan, then tap confirm in the app)",
    ))
}

fn render_qr(url: &str) -> Result<String, Failure> {
    use qrcode::render::unicode;
    let code = qrcode::QrCode::new(url.as_bytes())
        .map_err(|error| Failure::internal(format!("failed to encode the QR code: {error}")))?;
    Ok(code.render::<unicode::Dense1x2>().quiet_zone(true).build())
}

async fn logout(paths: &Paths, socket: &Path, json: bool) -> Result<(), Failure> {
    FileCredentials::new(paths.session_file()).clear()?;
    // The assisted login keeps a browser session; signing out must drop it too.
    let _ = std::fs::remove_dir_all(paths.web_login_dir());
    restart_daemon(socket).await;
    if json {
        output::emit_json(true, Some(serde_json::json!({ "saved": false })), None);
    } else {
        crate::say!("session removed");
    }
    Ok(())
}

async fn restart_daemon(socket: &Path) {
    if is_running(socket).await {
        let _ = call(socket, Command::Shutdown).await;
        for _ in 0..30 {
            if !is_running(socket).await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

async fn daemon_command(
    action: DaemonCommand,
    socket: &Path,
    paths: &Paths,
    config: &Config,
    json: bool,
) -> Result<(), Failure> {
    match action {
        DaemonCommand::Start => {
            if is_running(socket).await {
                return report_running(socket, false, json);
            }
            daemon::spawn_detached(socket, &paths.log_file())
                .map_err(|error| Failure::new(ErrorCode::Daemon, error.to_string()))?;
            daemon::wait_until_running(socket, Duration::from_secs(10)).await?;
            report_running(socket, true, json)
        }
        DaemonCommand::Stop => {
            if !is_running(socket).await {
                if json {
                    output::emit_json(true, Some(serde_json::json!({ "running": false })), None);
                } else {
                    crate::say!("daemon is not running");
                }
                return Ok(());
            }
            let _ = call(socket, Command::Shutdown).await;
            for _ in 0..30 {
                if !is_running(socket).await {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if json {
                output::emit_json(true, Some(serde_json::json!({ "running": false })), None);
            } else {
                crate::say!("daemon stopped");
            }
            Ok(())
        }
        DaemonCommand::Status => report_running(socket, false, json),
        DaemonCommand::Run { detached } => daemon::run(paths, config, socket, detached)
            .await
            .map_err(|error| Failure::internal(error.to_string())),
        DaemonCommand::Logs { lines } => {
            // Lossy and sanitized: a hook's stderr ends up in this file, and it
            // must never paint a terminal or make the whole view unreadable.
            let raw = std::fs::read(paths.log_file()).unwrap_or_default();
            let text = String::from_utf8_lossy(&raw);
            let tail: Vec<String> = text
                .lines()
                .rev()
                .take(lines)
                .map(lekima_domain::sanitize_line)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            crate::say!("{}", tail.join("\n"));
            Ok(())
        }
    }
}

fn report_running(socket: &Path, started: bool, json: bool) -> Result<(), Failure> {
    let running = std::os::unix::net::UnixStream::connect(socket).is_ok();
    if json {
        output::emit_json(
            true,
            Some(serde_json::json!({
                "running": running,
                "started": started,
                "socket": socket,
            })),
            None,
        );
    } else if running {
        crate::say!("daemon running at {}", socket.display());
    } else {
        crate::say!("daemon is not running");
    }
    Ok(())
}

async fn doctor(socket: &Path, paths: &Paths, config: &Config, json: bool) -> Result<(), Failure> {
    let session_present = FileCredentials::new(paths.session_file()).load()?.is_some();
    let daemon_running = is_running(socket).await;

    let audio = match lekima_audio::RodioAudioEngine::open(
        0.0,
        config.audio.device.as_deref(),
        lekima_audio::StreamCache::disabled(),
    ) {
        Ok(engine) => {
            drop(engine);
            serde_json::json!({ "ok": true })
        }
        Err(error) => serde_json::json!({ "ok": false, "error": error.to_string() }),
    };

    let provider = match service(paths, config) {
        Ok(service) => {
            match tokio::time::timeout(Duration::from_secs(8), service.current_user()).await {
                Ok(Ok(user)) => serde_json::json!({
                    "ok": true,
                    "signed_in": user.is_some(),
                }),
                Ok(Err(error)) => serde_json::json!({ "ok": false, "error": error.to_string() }),
                Err(_) => serde_json::json!({ "ok": false, "error": "timed out" }),
            }
        }
        Err(error) => serde_json::json!({ "ok": false, "error": error.message }),
    };

    let media = serde_json::json!({
        "backend": lekima_platform::backend_name(),
    });
    let notifications = serde_json::json!({
        "backend": lekima_platform::notifier_backend(),
        "on_track_change": config.notifications.on_track_change,
    });
    let cache = lekima_audio::StreamCache::new(
        paths.cache_dir().join("streams"),
        config.cache.limit_mb,
        config.cache.enabled,
    )
    .stats();

    let history_file = paths.history_file();
    let (history_entries, history_error) =
        match HistoryStore::new(&history_file).load(config.history.capacity) {
            Ok(log) => (log.len(), None),
            Err(error) => (0, Some(error.to_string())),
        };
    let hooks: Vec<serde_json::Value> = config
        .hooks
        .iter()
        .map(
            |(name, config)| match crate::hooks::HookSpec::from_config(name, config) {
                Ok(spec) => serde_json::json!({
                    "name": name,
                    "command": spec.command,
                    "events": spec.event_names(),
                    "capabilities": spec.capability_names(),
                    "found": crate::hooks::is_executable(&spec),
                    "ok": true,
                }),
                Err(error) => serde_json::json!({ "name": name, "ok": false, "error": error }),
            },
        )
        .collect();
    let history = serde_json::json!({
        "file": history_file,
        "capacity": config.history.capacity.max(1),
        "entries": history_entries,
        "ok": history_error.is_none(),
        "error": history_error,
    });

    let report = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "socket": { "path": socket, "daemon_running": daemon_running },
        "session": { "present": session_present, "file": paths.session_file() },
        "config": { "file": paths.config_file(), "loaded": true },
        "audio": audio,
        "media": media,
        "notifications": notifications,
        "history": history,
        "hooks": hooks,
        "provider": provider,
        "cache": cache,
        "log": paths.log_file(),
    });

    if json {
        output::emit_json(true, Some(report), None);
        return Ok(());
    }

    crate::say!(
        "lekima {} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    crate::say!(
        "daemon   {} at {}",
        if daemon_running {
            "running"
        } else {
            "not running"
        },
        socket.display()
    );
    crate::say!(
        "session  {} ({})",
        if session_present {
            "present"
        } else {
            "missing"
        },
        paths.session_file().display()
    );
    crate::say!("config   {}", paths.config_file().display());
    crate::say!("audio    {audio}");
    crate::say!("media    {}", lekima_platform::backend_name());
    crate::say!(
        "notify   {} ({})",
        lekima_platform::notifier_backend(),
        if config.notifications.on_track_change {
            "on track change"
        } else {
            "off"
        }
    );
    crate::say!("hooks    {} configured", config.hooks.len());
    for (name, config) in &config.hooks {
        match crate::hooks::HookSpec::from_config(name, config) {
            Ok(spec) => crate::say!(
                "  {name:<16} {} {} {}",
                if crate::hooks::is_executable(&spec) {
                    "ok"
                } else {
                    "not found"
                },
                spec.event_names().join(","),
                spec.capability_names().join(",")
            ),
            Err(error) => crate::say!("  {name:<16} invalid: {error}"),
        }
    }
    crate::say!(
        "history  {} plays / {} ({})",
        history_entries,
        config.history.capacity.max(1),
        match &history_error {
            Some(error) => error.as_str(),
            None => history_file.to_str().unwrap_or("history.json"),
        }
    );
    crate::say!(
        "cache    {} files, {:.1} / {:.1} MiB ({})",
        cache.files,
        cache.bytes as f64 / 1_048_576.0,
        cache.limit_bytes as f64 / 1_048_576.0,
        if cache.enabled { "enabled" } else { "disabled" }
    );
    crate::say!("provider {provider}");
    crate::say!("log      {}", paths.log_file().display());
    Ok(())
}

fn command_tree(command: &clap::Command) -> serde_json::Value {
    let subcommands: Vec<_> = command
        .get_subcommands()
        .map(command_tree)
        .filter(|value| value["name"] != "help")
        .collect();
    serde_json::json!({
        "name": command.get_name(),
        "about": command.get_about().map(ToString::to_string),
        "options": command
            .get_arguments()
            .filter(|argument| argument.get_id() != "help" && argument.get_id() != "version")
            .map(|argument| serde_json::json!({
                "name": argument.get_id().to_string(),
                "short": argument.get_short(),
                "long": argument.get_long(),
                "help": argument.get_help().map(ToString::to_string),
                "takes_value": argument.get_action().takes_values(),
            }))
            .collect::<Vec<_>>(),
        "subcommands": subcommands,
    })
}

/// Parses `off`, `30m`, `1h`, `90s` or a bare number of minutes.
/// Validates a UI preference choice and returns its canonical spelling.
fn ui_choice(name: &str, value: &str, allowed: &[&str]) -> Result<String, Failure> {
    let normalized = value.trim().to_ascii_lowercase();
    if allowed.contains(&normalized.as_str()) {
        return Ok(normalized);
    }
    Err(Failure::usage(format!(
        "unknown {name} `{}`; choose one of {}",
        value.trim(),
        allowed.join(", ")
    )))
}

fn parse_sleep(spec: &str) -> Result<Option<u32>, Failure> {
    let spec = spec.trim().to_ascii_lowercase();
    if spec == "off" || spec == "0" {
        return Ok(None);
    }
    let (value, unit) = if let Some(value) = spec.strip_suffix('h') {
        (value, "h")
    } else if let Some(value) = spec.strip_suffix('m') {
        (value, "m")
    } else if let Some(value) = spec.strip_suffix('s') {
        (value, "s")
    } else {
        (spec.as_str(), "m")
    };
    let value: f64 = value
        .parse()
        .map_err(|_| Failure::usage(format!("`{spec}` is not a duration")))?;
    let minutes = match unit {
        "h" => value * 60.0,
        "s" => value / 60.0,
        _ => value,
    };
    if minutes <= 0.0 {
        return Err(Failure::usage("sleep duration must be positive"));
    }
    Ok(Some(minutes.ceil().clamp(1.0, 24.0 * 60.0) as u32))
}

fn parse_event_kinds(raw: Option<&str>) -> Result<Vec<EventKind>, Failure> {
    let Some(raw) = raw else {
        return Ok(Vec::new());
    };
    raw.split(',')
        .map(|kind| match kind.trim() {
            "" => Ok(None),
            "status" => Ok(Some(EventKind::Status)),
            "queue" => Ok(Some(EventKind::Queue)),
            "like" => Ok(Some(EventKind::Like)),
            other => Err(Failure::usage(format!(
                "unknown event kind `{other}` (status, queue, like)"
            ))),
        })
        .filter_map(|result| match result {
            Ok(Some(kind)) => Some(Ok(kind)),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        })
        .collect()
}

fn parse_volume(raw: &str) -> Result<f32, Failure> {
    let trimmed = raw.trim().trim_end_matches('%');
    let value: f32 = trimmed
        .parse()
        .map_err(|_| Failure::usage(format!("`{raw}` is not a volume level")))?;
    let fraction = if value > 1.0 { value / 100.0 } else { value };
    if !(0.0..=1.0).contains(&fraction) {
        return Err(Failure::usage("volume must be between 0 and 100"));
    }
    Ok(fraction)
}

/// Parses `1:23`, `83`, `83s`, `2m`, `+10s`, `-10s` into milliseconds.
fn parse_position(raw: &str) -> Result<i64, Failure> {
    let raw = raw.trim();
    let (sign, body) = match raw.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, raw.strip_prefix('+').unwrap_or(raw)),
    };
    if body.is_empty() {
        return Err(Failure::usage("empty position"));
    }

    let millis = if body.contains(':') {
        let mut total = 0i64;
        for part in body.split(':') {
            let value: i64 = part
                .parse()
                .map_err(|_| Failure::usage(format!("`{raw}` is not a position")))?;
            total = total * 60 + value;
        }
        total * 1000
    } else if let Some(hours) = body.strip_suffix('h') {
        hours
            .parse::<i64>()
            .map_err(|_| Failure::usage("invalid hours"))?
            * 3_600_000
    } else if let Some(minutes) = body.strip_suffix('m') {
        minutes
            .parse::<i64>()
            .map_err(|_| Failure::usage("invalid minutes"))?
            * 60_000
    } else {
        let seconds = body.strip_suffix('s').unwrap_or(body);
        seconds
            .parse::<f64>()
            .map_err(|_| Failure::usage(format!("`{raw}` is not a position")))?
            .mul_add(1000.0, 0.0) as i64
    };

    Ok(sign * millis)
}

fn read_stdin() -> Result<String, Failure> {
    let mut buffer = String::new();
    std::io::stdin()
        .read_to_string(&mut buffer)
        .map_err(|error| Failure::usage(format!("failed to read stdin: {error}")))?;
    if buffer.trim().is_empty() {
        return Err(Failure::usage(
            "stdin was empty; pipe the cookie header, e.g. `lekima login --cookie-file -`",
        ));
    }
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::{parse_position, parse_volume};

    #[test]
    fn positions_support_colons_and_units() {
        assert_eq!(parse_position("1:23").unwrap(), 83_000);
        assert_eq!(parse_position("83s").unwrap(), 83_000);
        assert_eq!(parse_position("2m").unwrap(), 120_000);
        assert_eq!(parse_position("+10s").unwrap(), 10_000);
        assert_eq!(parse_position("-10s").unwrap(), -10_000);
    }

    #[test]
    fn sleep_durations_parse() {
        assert_eq!(super::parse_sleep("30m").unwrap(), Some(30));
        assert_eq!(super::parse_sleep("1h").unwrap(), Some(60));
        assert_eq!(super::parse_sleep("90s").unwrap(), Some(2));
        assert_eq!(super::parse_sleep("45").unwrap(), Some(45));
        assert_eq!(super::parse_sleep("off").unwrap(), None);
        assert!(super::parse_sleep("soon").is_err());
    }

    #[test]
    fn volume_accepts_percent_and_fraction() {
        assert!((parse_volume("70").unwrap() - 0.7).abs() < f32::EPSILON);
        assert!((parse_volume("70%").unwrap() - 0.7).abs() < f32::EPSILON);
        assert!((parse_volume("0.7").unwrap() - 0.7).abs() < f32::EPSILON);
        assert!(parse_volume("140").is_err());
    }
}
