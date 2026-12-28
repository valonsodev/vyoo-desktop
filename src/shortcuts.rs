//! Configurable keyboard shortcuts for browsing and playback.
//!
//! Shortcuts live under `[shortcuts.player]` and `[shortcuts.browsing]` in `config.toml`.
//! Each action accepts a single key chord string (such as `"F"` or `"Ctrl+F"`), a list of chords
//! (`["Space", "K"]`), or an empty list (`[]`) to disable it. Invalid entries fall back to defaults
//! without disturbing the rest of `config.toml`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use zgui::prelude::{Key, Modifiers, NamedKey};

/// A single key combination: held modifiers plus a named key or character.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub modifiers: Modifiers,
    pub key: BindKey,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BindKey {
    Named(NamedKey),
    /// Stored lowercase for ASCII letters, exact for other characters.
    Character(String),
}

impl KeyChord {
    pub fn named(modifiers: Modifiers, key: NamedKey) -> Self {
        Self {
            modifiers: modifiers.held(),
            key: BindKey::Named(key),
        }
    }

    pub fn char(modifiers: Modifiers, ch: impl Into<String>) -> Self {
        let raw = ch.into();
        let norm = if raw.len() == 1 && raw.as_bytes()[0].is_ascii_alphabetic() {
            raw.to_ascii_lowercase()
        } else {
            raw
        };
        Self {
            modifiers: modifiers.held(),
            key: BindKey::Character(norm),
        }
    }

    /// Captures a live keyboard event as a `KeyChord`, ignoring bare modifier presses and
    /// unidentified keys.
    pub fn from_event(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let mut mods = modifiers.held();
        match key {
            Key::Named(n) if n.is_modifier() => None,
            Key::Named(n) => Some(Self::named(mods, *n)),
            Key::Character(s) if !s.is_empty() => {
                // Control characters produced by Ctrl+letter on some platforms should not bind raw
                // ASCII control bytes; only accept printable characters.
                if s.chars().any(char::is_control) {
                    return None;
                }
                if s == " " {
                    return Some(Self::named(mods, NamedKey::Space));
                }
                // For non-alphabetic symbols (such as `?`, `+`, `<`, `{`), Shift is often just
                // how the keyboard layout typed the symbol, so do not record a redundant Shift.
                let is_ascii_letter = s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic();
                if !is_ascii_letter {
                    mods = mods & !Modifiers::SHIFT;
                }
                Some(Self::char(mods, s.as_str()))
            }
            _ => None,
        }
    }

    /// Whether this chord matches an incoming key event.
    pub fn matches(&self, key: &Key, modifiers: Modifiers) -> bool {
        let held = modifiers.held();
        match (&self.key, key) {
            (BindKey::Named(expected), Key::Named(actual)) => {
                expected == actual && held == self.modifiers
            }
            (BindKey::Named(NamedKey::Space), Key::Character(actual)) if actual == " " => {
                held == self.modifiers
            }
            (BindKey::Character(expected), Key::Character(actual)) => {
                let is_ascii_letter =
                    expected.len() == 1 && expected.as_bytes()[0].is_ascii_alphabetic();
                if is_ascii_letter {
                    actual.eq_ignore_ascii_case(expected) && held == self.modifiers
                } else {
                    if actual.as_str() != expected.as_str() {
                        return false;
                    }
                    if self.modifiers.shift() {
                        held == self.modifiers
                    } else {
                        (held & !Modifiers::SHIFT) == self.modifiers
                    }
                }
            }
            _ => false,
        }
    }

    /// Whether this chord can safely fire while focus is inside a text entry (has Ctrl/Alt/Meta,
    /// or is a dedicated browser/function/media key that never edits text).
    pub fn works_while_typing(&self) -> bool {
        if self.modifiers.control() || self.modifiers.alt() || self.modifiers.meta() {
            return true;
        }
        matches!(
            self.key,
            BindKey::Named(
                NamedKey::BrowserBack
                    | NamedKey::BrowserForward
                    | NamedKey::BrowserRefresh
                    | NamedKey::BrowserSearch
                    | NamedKey::BrowserHome
                    | NamedKey::MediaPlayPause
                    | NamedKey::MediaStop
                    | NamedKey::MediaTrackNext
                    | NamedKey::MediaTrackPrevious
                    | NamedKey::AudioVolumeUp
                    | NamedKey::AudioVolumeDown
                    | NamedKey::AudioVolumeMute
                    | NamedKey::F1
                    | NamedKey::F2
                    | NamedKey::F3
                    | NamedKey::F4
                    | NamedKey::F5
                    | NamedKey::F6
                    | NamedKey::F7
                    | NamedKey::F8
                    | NamedKey::F9
                    | NamedKey::F10
                    | NamedKey::F11
                    | NamedKey::F12
                    | NamedKey::F13
                    | NamedKey::F14
                    | NamedKey::F15
                    | NamedKey::F16
                    | NamedKey::F17
                    | NamedKey::F18
                    | NamedKey::F19
                    | NamedKey::F20
                    | NamedKey::F21
                    | NamedKey::F22
                    | NamedKey::F23
                    | NamedKey::F24
            )
        )
    }

    /// Parses a shortcut string such as `"Ctrl+F"`, `"Alt+Left"`, `"Space"`, `"["`, `"+"`, `"Ctrl++"`.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut modifiers = Modifiers::NONE;
        let mut rest = trimmed;
        while let Some(plus) = rest.find('+') {
            // A trailing `+` or bare `+` is the key itself, not a modifier separator.
            if plus == 0 {
                break;
            }
            let head = rest[..plus].trim();
            let Some(bit) = parse_modifier(head) else {
                // Unknown modifier prefix: reject rather than misinterpreting.
                return None;
            };
            modifiers |= bit;
            rest = &rest[plus + 1..];
            if rest.is_empty() {
                return None;
            }
        }

        let key_token = rest.trim();
        if key_token.is_empty() {
            return None;
        }
        if let Some(named) = parse_named_key(key_token) {
            if named.is_modifier() {
                return None;
            }
            return Some(Self::named(modifiers, named));
        }
        if key_token.eq_ignore_ascii_case("plus") {
            return Some(Self::char(modifiers, "+"));
        }
        if key_token.eq_ignore_ascii_case("minus") {
            return Some(Self::char(modifiers, "-"));
        }
        if key_token.eq_ignore_ascii_case("comma") {
            return Some(Self::char(modifiers, ","));
        }
        if key_token.eq_ignore_ascii_case("period") {
            return Some(Self::char(modifiers, "."));
        }
        if key_token.eq_ignore_ascii_case("slash") {
            return Some(Self::char(modifiers, "/"));
        }

        let mut chars = key_token.chars();
        let ch = chars.next()?;
        if chars.next().is_some() || ch.is_control() {
            return None;
        }
        if ch == ' ' {
            return Some(Self::named(modifiers, NamedKey::Space));
        }
        Some(Self::char(modifiers, ch.to_string()))
    }

    /// Canonical text for `config.toml` (round-trips through [`Self::parse`]).
    pub fn to_config_string(&self) -> String {
        self.format_with(false)
    }

    /// Human-friendly label for Settings (uses arrows `← → ↑ ↓`).
    pub fn display_label(&self) -> String {
        self.format_with(true)
    }

    fn format_with(&self, pretty_arrows: bool) -> String {
        let mut out = String::new();
        if self.modifiers.control() {
            out.push_str("Ctrl+");
        }
        if self.modifiers.alt() {
            out.push_str("Alt+");
        }
        if self.modifiers.shift() {
            out.push_str("Shift+");
        }
        if self.modifiers.meta() {
            out.push_str(if cfg!(target_os = "macos") { "Cmd+" } else { "Meta+" });
        }
        match &self.key {
            BindKey::Named(n) => {
                let name = match (n, pretty_arrows) {
                    (NamedKey::Space, _) => "Space",
                    (NamedKey::Escape, _) => "Esc",
                    (NamedKey::ArrowLeft, true) => "←",
                    (NamedKey::ArrowRight, true) => "→",
                    (NamedKey::ArrowUp, true) => "↑",
                    (NamedKey::ArrowDown, true) => "↓",
                    (NamedKey::ArrowLeft, false) => "Left",
                    (NamedKey::ArrowRight, false) => "Right",
                    (NamedKey::ArrowUp, false) => "Up",
                    (NamedKey::ArrowDown, false) => "Down",
                    (other, _) => other.as_str(),
                };
                out.push_str(name);
            }
            BindKey::Character(s) => {
                if s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic() {
                    out.push_str(&s.to_ascii_uppercase());
                } else {
                    out.push_str(s);
                }
            }
        }
        out
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_config_string())
    }
}

fn parse_modifier(token: &str) -> Option<Modifiers> {
    match token.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Some(Modifiers::CONTROL),
        "alt" | "option" | "opt" => Some(Modifiers::ALT),
        "shift" => Some(Modifiers::SHIFT),
        "meta" | "cmd" | "command" | "super" | "win" => Some(Modifiers::META),
        "primary" => Some(Modifiers::PRIMARY),
        _ => None,
    }
}

fn parse_named_key(token: &str) -> Option<NamedKey> {
    let lower = token.to_ascii_lowercase();
    let aliased = match lower.as_str() {
        "space" | "spacebar" => Some(NamedKey::Space),
        "esc" | "escape" => Some(NamedKey::Escape),
        "enter" | "return" => Some(NamedKey::Enter),
        "backspace" | "bksp" => Some(NamedKey::Backspace),
        "del" | "delete" => Some(NamedKey::Delete),
        "tab" => Some(NamedKey::Tab),
        "left" | "arrowleft" | "←" => Some(NamedKey::ArrowLeft),
        "right" | "arrowright" | "→" => Some(NamedKey::ArrowRight),
        "up" | "arrowup" | "↑" => Some(NamedKey::ArrowUp),
        "down" | "arrowdown" | "↓" => Some(NamedKey::ArrowDown),
        "pageup" | "pgup" => Some(NamedKey::PageUp),
        "pagedown" | "pgdn" | "pgdown" => Some(NamedKey::PageDown),
        "home" => Some(NamedKey::Home),
        "end" => Some(NamedKey::End),
        "ins" | "insert" => Some(NamedKey::Insert),
        _ => None,
    };
    if aliased.is_some() {
        return aliased;
    }
    NamedKey::ALL
        .iter()
        .copied()
        .find(|n| n.as_str().eq_ignore_ascii_case(token))
}

/// Which screen owns a shortcut action. Conflicts are checked within the same scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Player,
    Browsing,
}

/// Every configurable shortcut action in the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    // Player
    PlayPause,
    SeekBackward,
    SeekForward,
    SpeedDown,
    SpeedUp,
    VolumeUp,
    VolumeDown,
    Mute,
    Fullscreen,
    Subtitles,
    SubtitleDelayDown,
    SubtitleDelayUp,
    NextEpisode,
    SkipChapter,
    PlayerBack,
    // Browsing
    Search,
    Home,
    Library,
    Settings,
    Back,
    Forward,
}

impl Action {
    pub const PLAYER: &'static [Self] = &[
        Self::PlayPause,
        Self::SeekBackward,
        Self::SeekForward,
        Self::SpeedDown,
        Self::SpeedUp,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::Fullscreen,
        Self::Subtitles,
        Self::SubtitleDelayDown,
        Self::SubtitleDelayUp,
        Self::NextEpisode,
        Self::SkipChapter,
        Self::PlayerBack,
    ];

    pub const BROWSING: &'static [Self] = &[
        Self::Search,
        Self::Home,
        Self::Library,
        Self::Settings,
        Self::Back,
        Self::Forward,
    ];

    pub const fn scope(self) -> Scope {
        match self {
            Self::PlayPause
            | Self::SeekBackward
            | Self::SeekForward
            | Self::SpeedDown
            | Self::SpeedUp
            | Self::VolumeUp
            | Self::VolumeDown
            | Self::Mute
            | Self::Fullscreen
            | Self::Subtitles
            | Self::SubtitleDelayDown
            | Self::SubtitleDelayUp
            | Self::NextEpisode
            | Self::SkipChapter
            | Self::PlayerBack => Scope::Player,
            Self::Search
            | Self::Home
            | Self::Library
            | Self::Settings
            | Self::Back
            | Self::Forward => Scope::Browsing,
        }
    }

    pub const fn key_name(self) -> &'static str {
        match self {
            Self::PlayPause => "play_pause",
            Self::SeekBackward => "seek_backward",
            Self::SeekForward => "seek_forward",
            Self::SpeedDown => "speed_down",
            Self::SpeedUp => "speed_up",
            Self::VolumeUp => "volume_up",
            Self::VolumeDown => "volume_down",
            Self::Mute => "mute",
            Self::Fullscreen => "fullscreen",
            Self::Subtitles => "subtitles",
            Self::SubtitleDelayDown => "subtitle_delay_down",
            Self::SubtitleDelayUp => "subtitle_delay_up",
            Self::NextEpisode => "next_episode",
            Self::SkipChapter => "skip_chapter",
            Self::PlayerBack => "back",
            Self::Search => "search",
            Self::Home => "home",
            Self::Library => "library",
            Self::Settings => "settings",
            Self::Back => "back",
            Self::Forward => "forward",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PlayPause => "Play or pause",
            Self::SeekBackward => "Seek backward",
            Self::SeekForward => "Seek forward",
            Self::SpeedDown => "Slower playback",
            Self::SpeedUp => "Faster playback",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::Mute => "Mute or unmute",
            Self::Fullscreen => "Toggle fullscreen",
            Self::Subtitles => "Toggle subtitles",
            Self::SubtitleDelayDown => "Subtitles earlier",
            Self::SubtitleDelayUp => "Subtitles later",
            Self::NextEpisode => "Next episode",
            Self::SkipChapter => "Skip intro, recap or credits",
            Self::PlayerBack => "Leave player",
            Self::Search => "Search the library",
            Self::Home => "Home",
            Self::Library => "Library",
            Self::Settings => "Settings",
            Self::Back => "Back",
            Self::Forward => "Forward",
        }
    }

    pub fn defaults(self) -> Vec<KeyChord> {
        let specs: &[&str] = match self {
            Self::PlayPause => &["Space", "K"],
            Self::SeekBackward => &["Left", "J"],
            Self::SeekForward => &["Right", "L"],
            Self::SpeedDown => &["["],
            Self::SpeedUp => &["]"],
            Self::VolumeUp => &["Up"],
            Self::VolumeDown => &["Down"],
            Self::Mute => &["M"],
            Self::Fullscreen => &["F"],
            Self::Subtitles => &["C"],
            Self::SubtitleDelayDown => &["Z"],
            Self::SubtitleDelayUp => &["X"],
            Self::NextEpisode => &["N"],
            Self::SkipChapter => &["S"],
            Self::PlayerBack => &["Backspace"],
            Self::Search => &["Primary+F", "/"],
            Self::Home => &["Primary+1"],
            Self::Library => &["Primary+2"],
            Self::Settings => &["Primary+,"],
            Self::Back => &["Alt+Left", "BrowserBack", "Backspace", "Esc"],
            Self::Forward => &["Alt+Right", "BrowserForward"],
        };
        specs
            .iter()
            .map(|s| KeyChord::parse(s).expect("built-in shortcut parses"))
            .collect()
    }
}

/// Complete keyboard shortcut map for both the player and browsing screens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcuts {
    bindings: BTreeMap<Action, Vec<KeyChord>>,
}

impl Default for Shortcuts {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        for &action in Action::PLAYER.iter().chain(Action::BROWSING) {
            bindings.insert(action, action.defaults());
        }
        Self { bindings }
    }
}

impl Shortcuts {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_action_default(&self, action: Action) -> bool {
        self.bindings(action) == action.defaults().as_slice()
    }

    pub fn bindings(&self, action: Action) -> &[KeyChord] {
        self.bindings.get(&action).map_or(&[], Vec::as_slice)
    }

    pub fn matches(&self, action: Action, key: &Key, modifiers: Modifiers) -> bool {
        self.bindings(action)
            .iter()
            .any(|chord| chord.matches(key, modifiers))
    }

    /// Matches a browsing shortcut, respecting whether a text field currently has focus.
    pub fn matches_browsing(
        &self,
        action: Action,
        key: &Key,
        modifiers: Modifiers,
        typing: bool,
    ) -> bool {
        self.bindings(action)
            .iter()
            .any(|chord| (!typing || chord.works_while_typing()) && chord.matches(key, modifiers))
    }

    /// Finds the first matching action in `scope` for a key event.
    pub fn match_player(&self, key: &Key, modifiers: Modifiers) -> Option<Action> {
        Action::PLAYER
            .iter()
            .copied()
            .find(|&action| self.matches(action, key, modifiers))
    }

    /// Replaces the binding at `slot` (or appends when `slot` is `None`), removing the same chord
    /// from any other action in the same scope to avoid silent collisions. Returns the action the
    /// chord was moved from, if any.
    pub fn set_binding(
        &mut self,
        action: Action,
        slot: Option<usize>,
        chord: KeyChord,
    ) -> Option<Action> {
        let mut displaced = None;
        let siblings = match action.scope() {
            Scope::Player => Action::PLAYER,
            Scope::Browsing => Action::BROWSING,
        };
        for &other in siblings {
            if other == action {
                continue;
            }
            if let Some(list) = self.bindings.get_mut(&other) {
                let before = list.len();
                list.retain(|c| c != &chord);
                if list.len() != before && displaced.is_none() {
                    displaced = Some(other);
                }
            }
        }

        let list = self.bindings.entry(action).or_default();
        if let Some(idx) = slot.filter(|&i| i < list.len()) {
            list[idx] = chord;
        } else {
            list.push(chord);
        }
        dedup_keep_order(list);
        displaced
    }

    pub fn remove_binding(&mut self, action: Action, slot: usize) {
        if let Some(list) = self.bindings.get_mut(&action)
            && slot < list.len()
        {
            list.remove(slot);
        }
    }

    pub fn reset_action(&mut self, action: Action) {
        self.bindings.insert(action, action.defaults());
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    fn apply_table(&mut self, actions: &[Action], table: &toml::Table) {
        for &action in actions {
            let Some(val) = table.get(action.key_name()) else {
                continue;
            };
            match parse_binding_value(val) {
                Some(chords) => {
                    self.bindings.insert(action, chords);
                }
                None => {
                    log::warn!(
                        "ignoring invalid shortcut entry for `{}` in config.toml",
                        action.key_name()
                    );
                }
            }
        }
    }
}

fn dedup_keep_order(list: &mut Vec<KeyChord>) {
    let mut seen = Vec::with_capacity(list.len());
    list.retain(|c| {
        if seen.contains(c) {
            false
        } else {
            seen.push(c.clone());
            true
        }
    });
}

fn parse_binding_value(val: &toml::Value) -> Option<Vec<KeyChord>> {
    match val {
        toml::Value::String(s) => {
            if s.trim().is_empty() {
                Some(Vec::new())
            } else {
                KeyChord::parse(s).map(|c| vec![c])
            }
        }
        toml::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let s = item.as_str()?;
                if s.trim().is_empty() {
                    continue;
                }
                match KeyChord::parse(s) {
                    Some(c) => out.push(c),
                    None => log::warn!("ignoring unrecognized shortcut key `{s}` in config.toml"),
                }
            }
            dedup_keep_order(&mut out);
            Some(out)
        }
        _ => None,
    }
}

/// Only non-default bindings are written to `config.toml`, keeping the file tidy while preserving
/// every user customization.
impl Serialize for Shortcuts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire {
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            player: BTreeMap<&'static str, Vec<String>>,
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            browsing: BTreeMap<&'static str, Vec<String>>,
        }

        let collect = |actions: &[Action]| -> BTreeMap<&'static str, Vec<String>> {
            let mut map = BTreeMap::new();
            for &action in actions {
                if !self.is_action_default(action) {
                    let list = self
                        .bindings(action)
                        .iter()
                        .map(KeyChord::to_config_string)
                        .collect();
                    map.insert(action.key_name(), list);
                }
            }
            map
        };

        Wire {
            player: collect(Action::PLAYER),
            browsing: collect(Action::BROWSING),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Shortcuts {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let mut shortcuts = Self::default();
        if let Some(root) = value.as_table() {
            if let Some(player) = root.get("player").and_then(toml::Value::as_table) {
                shortcuts.apply_table(Action::PLAYER, player);
            }
            if let Some(browsing) = root.get("browsing").and_then(toml::Value::as_table) {
                shortcuts.apply_table(Action::BROWSING, browsing);
            }
        }
        Ok(shortcuts)
    }
}

/// Lenient deserializer so a bad `[shortcuts]` block never costs the rest of `config.toml`.
pub fn lenient<'de, D: Deserializer<'de>>(de: D) -> Result<Shortcuts, D::Error> {
    let value = toml::Value::deserialize(de)?;
    Ok(Shortcuts::deserialize(value).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_key_chords() {
        let cases = [
            ("Space", "Space", "Space"),
            ("ctrl+f", "Ctrl+F", "Ctrl+F"),
            ("Alt+ArrowLeft", "Alt+Left", "Alt+←"),
            ("Shift+a", "Shift+A", "Shift+A"),
            ("[", "[", "["),
            ("+", "+", "+"),
            ("Ctrl++", "Ctrl++", "Ctrl++"),
            ("Ctrl+,", "Ctrl+,", "Ctrl+,"),
            ("Escape", "Esc", "Esc"),
            ("BrowserBack", "BrowserBack", "BrowserBack"),
            ("f11", "F11", "F11"),
        ];
        for (input, config, display) in cases {
            let chord = KeyChord::parse(input).unwrap_or_else(|| panic!("failed to parse {input}"));
            assert_eq!(chord.to_config_string(), config);
            assert_eq!(chord.display_label(), display);
            assert_eq!(KeyChord::parse(&chord.to_config_string()), Some(chord));
        }
        assert_eq!(KeyChord::parse(""), None);
        assert_eq!(KeyChord::parse("Ctrl"), None);
        assert_eq!(KeyChord::parse("Bogus+F"), None);
    }

    #[test]
    fn shift_and_caps_lock_matching() {
        let k = KeyChord::parse("K").unwrap();
        assert!(k.matches(&Key::Character("k".into()), Modifiers::NONE));
        // Caps Lock produces uppercase letter with CAPS_LOCK, not SHIFT.
        assert!(k.matches(&Key::Character("K".into()), Modifiers::CAPS_LOCK));
        assert!(!k.matches(&Key::Character("K".into()), Modifiers::SHIFT));

        let shift_k = KeyChord::parse("Shift+K").unwrap();
        assert!(shift_k.matches(&Key::Character("K".into()), Modifiers::SHIFT));
        assert!(!shift_k.matches(&Key::Character("k".into()), Modifiers::NONE));

        // Layout-shifted punctuation (like `?` or `+`) matches whether or not Shift was needed.
        let q = KeyChord::parse("?").unwrap();
        assert!(q.matches(&Key::Character("?".into()), Modifiers::SHIFT));
        assert!(q.matches(&Key::Character("?".into()), Modifiers::NONE));
        assert!(!q.matches(&Key::Character("?".into()), Modifiers::CONTROL));
    }

    #[test]
    fn from_event_strips_implicit_shift_on_symbols() {
        let q = KeyChord::from_event(&Key::Character("?".into()), Modifiers::SHIFT).unwrap();
        assert_eq!(q.to_config_string(), "?");

        let shift_a = KeyChord::from_event(&Key::Character("A".into()), Modifiers::SHIFT).unwrap();
        assert_eq!(shift_a.to_config_string(), "Shift+A");

        assert!(KeyChord::from_event(&Key::Named(NamedKey::Control), Modifiers::CONTROL).is_none());
    }

    #[test]
    fn toml_round_trip_and_lenience() {
        #[derive(Serialize, Deserialize)]
        struct Wrap {
            #[serde(default, deserialize_with = "lenient", skip_serializing_if = "Shortcuts::is_default")]
            shortcuts: Shortcuts,
        }

        // Single string, array, empty array (unbind), and invalid entry coexist cleanly.
        let parsed: Wrap = toml::from_str(
            r#"
            [shortcuts.player]
            play_pause = "P"
            fullscreen = ["F", "F11"]
            next_episode = []
            mute = 42

            [shortcuts.browsing]
            search = "/"
            "#,
        )
        .unwrap();

        assert_eq!(
            parsed.shortcuts.bindings(Action::PlayPause),
            &[KeyChord::parse("P").unwrap()]
        );
        assert_eq!(
            parsed.shortcuts.bindings(Action::Fullscreen),
            &[KeyChord::parse("F").unwrap(), KeyChord::parse("F11").unwrap()]
        );
        assert!(parsed.shortcuts.bindings(Action::NextEpisode).is_empty());
        // Invalid `mute = 42` falls back to default without dropping other entries.
        assert_eq!(parsed.shortcuts.bindings(Action::Mute), Action::Mute.defaults().as_slice());
        assert_eq!(
            parsed.shortcuts.bindings(Action::Search),
            &[KeyChord::parse("/").unwrap()]
        );

        let serialized = toml::to_string(&parsed).unwrap();
        let reloaded: Wrap = toml::from_str(&serialized).unwrap();
        assert_eq!(reloaded.shortcuts, parsed.shortcuts);
    }

    #[test]
    fn set_binding_displaces_same_scope_conflict_only() {
        let mut s = Shortcuts::default();
        let f = KeyChord::parse("F").unwrap();
        // Moving `F` to PlayPause removes it from Fullscreen (both Player scope).
        assert_eq!(s.set_binding(Action::PlayPause, Some(1), f.clone()), Some(Action::Fullscreen));
        assert!(!s.bindings(Action::Fullscreen).contains(&f));
        assert!(s.bindings(Action::PlayPause).contains(&f));

        // Binding `Backspace` in Browsing does not disturb `PlayerBack`.
        let bs = KeyChord::parse("Backspace").unwrap();
        assert_eq!(s.set_binding(Action::Home, Some(0), bs.clone()), Some(Action::Back));
        assert!(s.bindings(Action::PlayerBack).contains(&bs));
    }
}
