//! Local client settings and session credentials, kept between runs.

use crate::headers::CustomHeaders;
use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Deserializer, Serialize};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use zgui::prelude::{RwSignal, Set, WithUntracked};
use zgui::reactive::spawn_local;

pub const DEFAULT_SPEED_STEP: f64 = 0.05;
pub const DEFAULT_SPEEDS: &[f64] = &[0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
pub const DEFAULT_SUBTITLE_DELAY_STEP_MS: i64 = 100;
pub const DEFAULT_SEEK_STEP_SECS: f64 = 10.0;
pub const DEFAULT_VOLUME_STEP: f32 = 0.1;
pub const SPEED_MIN: f64 = 0.25;
pub const SPEED_MAX: f64 = 4.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Config {
    /// Base URL of the Kyoo instance, such as `https://kyoo.example.com`.
    pub server: Option<String>,
    /// Session token from the last login.
    pub token: Option<String>,
    /// Name of the user the token belongs to.
    pub username: Option<String>,
    /// The interface typeface, such as `system`. Absent means the bundled Barlow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Disk image cache budget in MiB. Zero disables disk caching.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_disk_cache_mib: Option<u32>,
    /// The latest searches, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_searches: Vec<String>,
    #[serde(default)]
    pub playback_mode: PlaybackMode,
    #[serde(default)]
    pub video_output: VideoOutput,
    /// Player step sizes and speed presets.
    #[serde(
        default,
        deserialize_with = "lenient_player",
        skip_serializing_if = "PlayerConfig::is_default"
    )]
    pub player: PlayerConfig,
    /// Keyboard shortcuts for playback and browsing.
    #[serde(
        default,
        deserialize_with = "crate::shortcuts::lenient",
        skip_serializing_if = "crate::shortcuts::Shortcuts::is_default"
    )]
    pub shortcuts: crate::shortcuts::Shortcuts,
    /// How text subtitles look on this device.
    #[serde(default, deserialize_with = "crate::subtitle_style::lenient")]
    pub subtitles: crate::subtitle_style::SubtitleLook,
    /// Extra headers for every request to the server.
    #[serde(default, skip_serializing_if = "CustomHeaders::is_empty")]
    pub headers: CustomHeaders,
}

/// Configurable player step sizes and speed presets, kept under `[player]` in `config.toml`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PlayerConfig {
    /// Speed increment for the −/+ buttons and speed shortcuts (`0.01..=1.0`, default `0.05`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_step: Option<f64>,
    /// Speed preset buttons shown below the dial (values in `0.25..=4.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speeds: Option<Vec<f64>>,
    /// Subtitle delay step in milliseconds (`1..=10000`, default `100`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle_delay_step_ms: Option<i64>,
    /// Seek step in seconds for keyboard shortcuts (`0.5..=300.0`, default `10.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seek_step_secs: Option<f64>,
    /// Volume step (`0.01..=0.5`, default `0.1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_step: Option<f32>,
}

impl PlayerConfig {
    pub fn is_default(&self) -> bool {
        self.speed_step.is_none()
            && self.speeds.is_none()
            && self.subtitle_delay_step_ms.is_none()
            && self.seek_step_secs.is_none()
            && self.volume_step.is_none()
    }

    pub fn speed_step(&self) -> f64 {
        self.speed_step
            .filter(|v| v.is_finite() && *v > 0.0)
            .map_or(DEFAULT_SPEED_STEP, |v| v.clamp(0.01, 1.0))
    }

    pub fn speeds(&self) -> Vec<f64> {
        let Some(raw) = &self.speeds else {
            return DEFAULT_SPEEDS.to_vec();
        };
        let mut clean: Vec<f64> = raw
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v >= SPEED_MIN && *v <= SPEED_MAX)
            .map(|v| (v * 100.0).round() / 100.0)
            .collect();
        clean.sort_by(f64::total_cmp);
        clean.dedup_by(|a, b| (*a * 100.0).round() as i32 == (*b * 100.0).round() as i32);
        if clean.is_empty() {
            DEFAULT_SPEEDS.to_vec()
        } else {
            clean
        }
    }

    pub fn subtitle_delay_step_ms(&self) -> i64 {
        self.subtitle_delay_step_ms
            .filter(|&v| v > 0)
            .map_or(DEFAULT_SUBTITLE_DELAY_STEP_MS, |v| v.clamp(1, 10_000))
    }

    pub fn seek_step_secs(&self) -> f64 {
        self.seek_step_secs
            .filter(|v| v.is_finite() && *v > 0.0)
            .map_or(DEFAULT_SEEK_STEP_SECS, |v| v.clamp(0.5, 300.0))
    }

    pub fn volume_step(&self) -> f32 {
        self.volume_step
            .filter(|v| v.is_finite() && *v > 0.0)
            .map_or(DEFAULT_VOLUME_STEP, |v| v.clamp(0.01, 0.5))
    }
}

fn toml_number(v: &toml::Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

impl<'de> Deserialize<'de> for PlayerConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let Some(table) = value.as_table() else {
            return Ok(Self::default());
        };
        let mut out = Self::default();
        if let Some(v) = table.get("speed_step") {
            match toml_number(v).filter(|n| n.is_finite() && *n > 0.0) {
                Some(n) => out.speed_step = Some(n),
                None => log::warn!("ignoring invalid player.speed_step in config.toml"),
            }
        }
        if let Some(v) = table.get("speeds") {
            match v.as_array().map(|arr| {
                arr.iter()
                    .filter_map(toml_number)
                    .filter(|n| n.is_finite() && *n >= SPEED_MIN && *n <= SPEED_MAX)
                    .collect::<Vec<_>>()
            }) {
                Some(list) if !list.is_empty() => out.speeds = Some(list),
                _ => log::warn!("ignoring invalid player.speeds in config.toml"),
            }
        }
        if let Some(v) = table.get("subtitle_delay_step_ms") {
            match v.as_integer().filter(|&n| n > 0) {
                Some(n) => out.subtitle_delay_step_ms = Some(n),
                None => log::warn!("ignoring invalid player.subtitle_delay_step_ms in config.toml"),
            }
        }
        if let Some(v) = table.get("seek_step_secs") {
            match toml_number(v).filter(|n| n.is_finite() && *n > 0.0) {
                Some(n) => out.seek_step_secs = Some(n),
                None => log::warn!("ignoring invalid player.seek_step_secs in config.toml"),
            }
        }
        if let Some(v) = table.get("volume_step") {
            match toml_number(v).filter(|n| n.is_finite() && *n > 0.0) {
                Some(n) => out.volume_step = Some(n as f32),
                None => log::warn!("ignoring invalid player.volume_step in config.toml"),
            }
        }
        Ok(out)
    }
}

fn lenient_player<'de, D: Deserializer<'de>>(de: D) -> Result<PlayerConfig, D::Error> {
    let value = toml::Value::deserialize(de)?;
    Ok(PlayerConfig::deserialize(value).unwrap_or_default())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackMode {
    Hls,
    #[default]
    #[serde(other)]
    Auto,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoOutput {
    Rgba,
    #[default]
    #[serde(other)]
    Auto,
}

pub fn directory() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("vyoo"))
}

pub fn path() -> Option<PathBuf> {
    Some(directory()?.join("config.toml"))
}

/// Watches `config.toml` and reloads `[player]` and `[shortcuts]` whenever the file is saved.
/// Syntax errors keep the last working values in memory until fixed.
pub fn watch_live(
    path: Option<PathBuf>,
    player: RwSignal<PlayerConfig>,
    shortcuts: RwSignal<crate::shortcuts::Shortcuts>,
) {
    let Some(path) = path else {
        return;
    };
    let (watcher, changes) = match watch_file(&path) {
        Ok(pair) => pair,
        Err(error) => {
            log::warn!("could not watch {}: {error}", path.display());
            return;
        }
    };
    spawn_local(async move {
        let _watcher = watcher;
        while changes.recv().await.is_ok() {
            let Some(config) = Config::try_load(&path) else {
                continue;
            };
            if player.with_untracked(|cur| *cur != config.player) {
                player.set(config.player);
            }
            if shortcuts.with_untracked(|cur| *cur != config.shortcuts) {
                shortcuts.set(config.shortcuts);
            }
        }
    });
}

fn watch_file(path: &Path) -> notify::Result<(RecommendedWatcher, async_channel::Receiver<()>)> {
    let dir = path.parent().expect("config file has a parent directory");
    std::fs::create_dir_all(dir)?;
    let dir = dir.canonicalize()?;
    let target = dir.join(path.file_name().expect("config file has a name"));
    let (changes, receiver) = async_channel::bounded(1);
    let mut watcher =
        notify::recommended_watcher(move |event: notify::Result<Event>| match event {
            Ok(event)
                if event.need_rescan()
                    || (event.paths.contains(&target)
                        && matches!(
                            event.kind,
                            EventKind::Any
                                | EventKind::Create(_)
                                | EventKind::Modify(_)
                                | EventKind::Remove(_)
                                | EventKind::Access(AccessKind::Close(AccessMode::Write))
                        )) =>
            {
                let _ = changes.try_send(());
            }
            Ok(_) => {}
            Err(error) => log::warn!("error watching {}: {error}", target.display()),
        })?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;
    Ok((watcher, receiver))
}

impl Config {
    pub fn image_disk_cache_bytes(&self) -> u64 {
        u64::from(self.image_disk_cache_mib.unwrap_or(512)) << 20
    }

    pub fn load() -> Self {
        directory().map_or_else(Self::default, |dir| Self::load_from(&dir))
    }

    /// Reads `config.toml` if present and valid TOML; returns `None` on syntax or I/O errors so a
    /// live watcher keeps the last working settings while a user edits the file.
    pub fn try_load(path: &Path) -> Option<Self> {
        match read_toml(path) {
            Ok(Some(config)) => Some(config),
            Ok(None) => Some(Self::default()),
            Err(error) => {
                log::warn!("ignoring unreadable {}: {error}", path.display());
                None
            }
        }
    }

    fn load_from(dir: &Path) -> Self {
        Self::read_from(dir).unwrap_or_else(|error| {
            log::warn!("could not load {}: {error}", dir.join("config.toml").display());
            Self::default()
        })
    }

    /// As [`load_from`](Self::load_from), but fails on a file that is there and cannot be read.
    fn read_from(dir: &Path) -> io::Result<Self> {
        Ok(read_toml(&dir.join("config.toml"))?.unwrap_or_default())
    }

    /// Changes the saved settings. A file that cannot be read, such as one with a typo from
    /// editing it by hand, is left alone: saving over it would lose everything else in it.
    pub fn update(change: impl FnOnce(&mut Self)) -> io::Result<()> {
        let dir = directory()
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "Configuration folder unavailable"))?;
        Self::update_in(&dir, change)
    }

    /// As [`update`](Self::update), for changes with nowhere to show an error.
    pub fn update_or_warn(change: impl FnOnce(&mut Self)) {
        if let Err(error) = Self::update(change) {
            log::warn!("could not save configuration: {error}");
        }
    }

    fn update_in(dir: &Path, change: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut config = Self::read_from(dir)?;
        change(&mut config);
        config.write_to(&dir.join("config.toml"))?;
        Ok(())
    }

    fn write_to(&self, path: &Path) -> io::Result<()> {
        let contents = toml::to_string(self)
            .map_err(|_| io::Error::other("could not serialize configuration"))?;
        write_private(path, contents.as_bytes())
    }
}

fn read_toml(path: &Path) -> io::Result<Option<Config>> {
    match std::fs::read_to_string(path) {
        Ok(contents) => toml::from_str(&contents)
            .map(Some)
            // The parser's own message quotes the line, which may hold the session token.
            .map_err(|error: toml::de::Error| {
                let message = match error.span() {
                    Some(span) => {
                        let before = &contents.as_bytes()[..span.start.min(contents.len())];
                        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
                        format!("config.toml has a mistake on line {line}")
                    }
                    None => "config.toml has a mistake in it".to_owned(),
                };
                io::Error::new(ErrorKind::InvalidData, message)
            }),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .expect("configuration file has a parent directory");
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_options_load_and_survive_saving() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "playback_mode = 'hls'\nvideo_output = 'rgba'").unwrap();
        let mut config = Config::load_from(dir.path());
        assert_eq!(config.playback_mode, PlaybackMode::Hls);
        assert_eq!(config.video_output, VideoOutput::Rgba);
        config.token = Some("session".into());
        config.write_to(&path).unwrap();
        let saved = Config::load_from(dir.path());
        assert_eq!(saved.playback_mode, PlaybackMode::Hls);
        assert_eq!(saved.video_output, VideoOutput::Rgba);

        assert_eq!(Config::default().playback_mode, PlaybackMode::Auto);
        assert_eq!(Config::default().video_output, VideoOutput::Auto);
        for contents in [
            "token = 'session'",
            "token = 'session'\nplayback_mode = 'unknown'\nvideo_output = 'unknown'",
        ] {
            std::fs::write(&path, contents).unwrap();
            let config = Config::load_from(dir.path());
            assert_eq!(config.token.as_deref(), Some("session"));
            assert_eq!(config.playback_mode, PlaybackMode::Auto);
            assert_eq!(config.video_output, VideoOutput::Auto);
        }
    }

    #[test]
    fn custom_headers_load_and_survive_saving() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let mut config = Config {
            token: Some("session".into()),
            ..Config::default()
        };
        config.write_to(&path).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("headers"));

        config.headers = CustomHeaders::parse("CF-Access-Client-Id: a.b\nX-Key: \"q\"").unwrap();
        config.write_to(&path).unwrap();
        assert_eq!(Config::load_from(dir.path()).headers, config.headers);

        for (headers, expected) in [
            ("headers = 3", ""),
            ("[headers]\nX-A = 1\nHost = 'x'\nX-B = 'ok'", "X-B: ok"),
        ] {
            std::fs::write(&path, format!("token = 'session'\n{headers}")).unwrap();
            let config = Config::load_from(dir.path());
            assert_eq!(config.token.as_deref(), Some("session"));
            assert_eq!(config.headers.to_string(), expected);
        }
    }

    #[test]
    fn image_disk_cache_budget_defaults_and_survives_saving() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "font = 'system'").unwrap();
        assert_eq!(
            Config::load_from(dir.path()).image_disk_cache_bytes(),
            512 << 20
        );

        for mib in [128, 0] {
            std::fs::write(&path, format!("image_disk_cache_mib = {mib}")).unwrap();
            let mut config = Config::load_from(dir.path());
            config.token = Some("session".into());
            config.write_to(&path).unwrap();
            assert_eq!(
                Config::load_from(dir.path()).image_disk_cache_bytes(),
                mib << 20
            );
        }
    }

    #[test]
    fn saves_the_session_privately_and_can_clear_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let mut config = Config {
            server: Some("https://kyoo.lan".into()),
            token: Some("session".into()),
            ..Config::default()
        };
        config.write_to(&path).unwrap();
        assert_eq!(Config::load_from(dir.path()).token.as_deref(), Some("session"));

        config.token = None;
        config.write_to(&path).unwrap();

        let saved = Config::load_from(dir.path());
        assert_eq!(saved.server.as_deref(), Some("https://kyoo.lan"));
        assert!(saved.token.is_none());
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
    }

    #[test]
    fn a_change_is_not_saved_over_a_file_with_a_mistake() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let broken = "server = 'https://kyoo.lan'\ntoken = 'secret\n";
        std::fs::write(&path, broken).unwrap();
        let error = Config::update_in(dir.path(), |c| c.font = Some("mono".into())).unwrap_err();
        assert_eq!(error.to_string(), "config.toml has a mistake on line 2");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);

        std::fs::write(&path, "token = 'secret'").unwrap();
        Config::update_in(dir.path(), |c| c.font = Some("mono".into())).unwrap();
        let saved = Config::load_from(dir.path());
        assert_eq!(saved.token.as_deref(), Some("secret"));
        assert_eq!(saved.font.as_deref(), Some("mono"));
    }

    #[test]
    fn player_config_and_shortcuts_load_validate_and_survive_saving() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            r#"
[player]
speed_step = 0.1
speeds = [2, 1, 0.5, 1.0, 9.0, 1.5]
subtitle_delay_step_ms = 50
seek_step_secs = 5
volume_step = 0.05

[shortcuts.player]
play_pause = "P"
speed_up = ["+", "="]

[shortcuts.browsing]
search = "Ctrl+K"
"#,
        )
        .unwrap();

        let mut config = Config::load_from(dir.path());
        assert_eq!(config.player.speed_step(), 0.1);
        assert_eq!(config.player.speeds(), vec![0.5, 1.0, 1.5, 2.0]);
        assert_eq!(config.player.subtitle_delay_step_ms(), 50);
        assert_eq!(config.player.seek_step_secs(), 5.0);
        assert_eq!(config.player.volume_step(), 0.05);
        assert_eq!(
            config.shortcuts.bindings(crate::shortcuts::Action::PlayPause),
            &[crate::shortcuts::KeyChord::parse("P").unwrap()]
        );

        // Saving unrelated config fields preserves `[player]` and `[shortcuts]`.
        config.token = Some("session".into());
        config.write_to(&path).unwrap();
        let saved = Config::load_from(dir.path());
        assert_eq!(saved.player, config.player);
        assert_eq!(saved.shortcuts, config.shortcuts);

        // Invalid individual fields fall back cleanly without discarding valid ones.
        std::fs::write(
            &path,
            "token = 'keep'\n[player]\nspeed_step = 'bad'\nsubtitle_delay_step_ms = 250\n",
        )
        .unwrap();
        let partial = Config::load_from(dir.path());
        assert_eq!(partial.token.as_deref(), Some("keep"));
        assert_eq!(partial.player.speed_step(), DEFAULT_SPEED_STEP);
        assert_eq!(partial.player.subtitle_delay_step_ms(), 250);
    }
}
