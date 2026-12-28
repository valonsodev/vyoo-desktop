//! The bundled Vitesse Dark palette and optional user overrides.

use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use zgui::prelude::{Stylesheet, on_cleanup_local};
use zgui::reactive::spawn_local;

const VITESSE_DARK: &str = include_str!("../../theme.toml");
const SHEET_NAME: &str = "vyoo-palette";
type Colors = BTreeMap<String, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "T: Deserialize<'de>"))]
struct ThemeFile<T> {
    #[serde(default)]
    colors: BTreeMap<String, T>,
}

pub fn path() -> Option<PathBuf> {
    Some(crate::config::directory()?.join("theme.toml"))
}

/// Put the bundled theme in place for editing if the user has no overrides yet.
pub fn create_if_missing(path: &Path) -> io::Result<()> {
    if path.try_exists()? {
        return Ok(());
    }

    let dir = path.parent().expect("theme file has a parent directory");
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(VITESSE_DARK.as_bytes())?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error.error),
    }
}

/// Install the palette for the window's lifetime and reload it on filesystem notifications.
pub fn install(path: Option<PathBuf>) {
    // Start watching before the initial read so a save during startup can't slip through.
    let watch = path.as_deref().and_then(|path| match watch_file(path) {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::warn!("could not watch {}: {error}", path.display());
            None
        }
    });
    let mut previous = Ok(None);
    let colors = path
        .as_deref()
        .and_then(|path| reload(path, &mut previous))
        .unwrap_or_else(defaults);
    let Some(sheet) = Stylesheet::install(SHEET_NAME, &stylesheet(colors)) else {
        return;
    };
    let Some((path, (watcher, changes))) = path.zip(watch) else {
        on_cleanup_local(move || drop(sheet));
        return;
    };

    spawn_local(async move {
        let _watcher = watcher;
        while changes.recv().await.is_ok() {
            if let Some(colors) = reload(&path, &mut previous) {
                sheet.replace(&stylesheet(colors));
            }
        }
    });
}

fn watch_file(path: &Path) -> notify::Result<(RecommendedWatcher, async_channel::Receiver<()>)> {
    // Watch the containing directory so saves that replace the file keep generating events.
    let dir = path.parent().expect("theme file has a parent directory");
    std::fs::create_dir_all(dir)?;
    let dir = dir.canonicalize()?;
    let path = dir.join(path.file_name().expect("theme file has a name"));
    let (changes, receiver) = async_channel::bounded(1);
    let mut watcher =
        notify::recommended_watcher(move |event: notify::Result<Event>| match event {
            Ok(event)
                if event.need_rescan()
                    || (event.paths.contains(&path)
                        && matches!(
                            event.kind,
                            EventKind::Any
                                | EventKind::Create(_)
                                | EventKind::Modify(_)
                                | EventKind::Remove(_)
                                | EventKind::Access(AccessKind::Close(AccessMode::Write))
                        )) =>
            {
                // A pending reload will read the latest contents and covers duplicate events.
                let _ = changes.try_send(());
            }
            Ok(_) => {}
            Err(error) => log::warn!("error watching {}: {error}", path.display()),
        })?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;
    Ok((watcher, receiver))
}

fn defaults() -> Colors {
    toml::from_str::<ThemeFile<String>>(VITESSE_DARK)
        .expect("bundled Vitesse Dark theme is valid TOML")
        .colors
}

fn stylesheet(colors: Colors) -> String {
    let mut sheet = String::from(":root {\n");
    for (name, value) in colors {
        writeln!(sheet, "    --vyoo-{name}: {value};").unwrap();
    }
    sheet.push_str("}\n");
    sheet
}

fn reload(path: &Path, previous: &mut Result<Option<String>, String>) -> Option<Colors> {
    let current = match std::fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    };
    if *previous == current {
        return None;
    }
    *previous = current;

    let contents = match previous {
        Ok(Some(contents)) => contents,
        Ok(None) => return Some(defaults()),
        Err(error) => {
            log::warn!("could not read {}: {error}", path.display());
            return None;
        }
    };
    let overrides = match toml::from_str::<ThemeFile<toml::Value>>(contents) {
        Ok(overrides) => overrides,
        Err(error) => {
            log::warn!("could not parse {}: {error}", path.display());
            return None;
        }
    };
    let mut colors = defaults();
    for (name, value) in overrides.colors {
        let Some(color) = colors.get_mut(&name) else {
            log::warn!("{}: unknown theme color {name}", path.display());
            continue;
        };
        match value.as_str().filter(|value| is_hex_color(value)) {
            Some(value) => *color = value.to_owned(),
            None => log::warn!(
                "{}: color {name} must be a quoted #RRGGBB or #RRGGBBAA value",
                path.display()
            ),
        }
    }
    Some(colors)
}

fn is_hex_color(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 6 | 8) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};
    use zgui::reactive::{FrameWaker, Mounted, flush, set_frame_waker};
    use zgui::view::{HostHandle, provide_host, stub::StubHost};

    #[test]
    fn bundled_theme_defines_every_stylesheet_color() {
        let theme = toml::from_str::<ThemeFile<String>>(VITESSE_DARK).unwrap();
        let referenced: std::collections::BTreeSet<_> = super::super::style::SHEET
            .split("var(--vyoo-")
            .skip(1)
            .map(|reference| reference.split_once(')').unwrap().0)
            .collect();
        assert_eq!(
            referenced,
            theme.colors.keys().map(String::as_str).collect()
        );
        assert!(theme.colors.values().all(|value| is_hex_color(value)));
    }

    /// The account and admin pages reuse the palette and add no colors of their own.
    #[test]
    fn account_pages_use_only_theme_colors() {
        let theme = toml::from_str::<ThemeFile<String>>(VITESSE_DARK).unwrap();
        for reference in super::super::account_style::SHEET
            .split("var(--vyoo-")
            .skip(1)
        {
            let name = reference.split_once(')').unwrap().0;
            assert!(
                theme.colors.contains_key(name),
                "unknown theme color {name}"
            );
        }
        let sheet = super::super::account_style::SHEET.to_lowercase();
        assert!(
            !sheet.contains('#') && !sheet.contains("rgb"),
            "hard-coded color"
        );
    }

    #[test]
    fn applies_valid_overrides_and_keeps_other_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("theme.toml");
        let defaults = defaults();
        let contents = r##"
            [colors]
            accent = "#aabbcc"
            player-panel = "#11223344"
            text = "not a color"
            surface = 42
            unknown = "#ffffff"
        "##;
        std::fs::write(&path, contents).unwrap();
        let mut previous = Ok(None);
        let colors = reload(&path, &mut previous).unwrap();

        let mut expected = defaults;
        expected.insert("accent".into(), "#aabbcc".into());
        expected.insert("player-panel".into(), "#11223344".into());
        assert_eq!(colors, expected);

        std::fs::write(&path, "[colors").unwrap();
        assert!(reload(&path, &mut previous).is_none());
    }

    #[test]
    fn reloads_the_installed_palette_when_the_file_changes() {
        struct WakeFrames(mpsc::SyncSender<()>);
        impl FrameWaker for WakeFrames {
            fn wake(&self) {
                let _ = self.0.try_send(());
            }
        }

        zgui::reactive::install().unwrap();
        let (wake, frames) = mpsc::sync_channel(1);
        set_frame_waker(Arc::new(WakeFrames(wake)));
        let host = Rc::new(StubHost::new());
        let window = Mounted::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vyoo/theme.toml");
        window.with(|| {
            provide_host(HostHandle::from_rc(host.clone()));
            install(Some(path.clone()));
        });
        flush();
        let original = host.stylesheet(SHEET_NAME).unwrap();

        let expect_color = |color: &str| {
            let deadline = Instant::now() + Duration::from_secs(5);
            let expected = format!("--vyoo-accent: {color};");
            while !host.stylesheet(SHEET_NAME).unwrap().contains(&expected) {
                frames
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .expect("filesystem change should wake the UI");
                flush();
            }
        };

        create_if_missing(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), VITESSE_DARK);

        let override_text = "[colors]\naccent = \"#abcdef\"\n";
        std::fs::write(&path, override_text).unwrap();
        create_if_missing(&path).unwrap();
        expect_color("#abcdef");

        let mut replacement = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        replacement
            .write_all(b"[colors]\naccent = \"#123456\"\n")
            .unwrap();
        replacement.persist(&path).unwrap();
        expect_color("#123456");

        std::fs::remove_file(path).unwrap();
        expect_color(&defaults()["accent"]);
        assert_eq!(host.stylesheet(SHEET_NAME).unwrap(), original);

        window.unmount();
        assert!(host.stylesheet(SHEET_NAME).is_none());
    }
}
