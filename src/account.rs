//! Endpoints and payloads for the signed-in account, its settings and sessions, and profiles.
//!
//! The shapes follow the Kyoo auth service (`/auth/...`) and API (`/api/profiles/...`). Every
//! field the client does not need is optional or defaulted so that other server versions parse.

use crate::api::{Api, Entry, Page, Show, encode_segment};
use anyhow::Result;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Permission names the auth service puts in `claims.permissions`.
pub mod perm {
    pub const USERS_READ: &str = "users.read";
    pub const USERS_WRITE: &str = "users.write";
    pub const USERS_DELETE: &str = "users.delete";
    pub const APIKEYS_READ: &str = "apikeys.read";
    pub const APIKEYS_WRITE: &str = "apikeys.write";
    pub const CORE_READ: &str = "core.read";
    pub const CORE_WRITE: &str = "core.write";
    pub const CORE_PLAY: &str = "core.play";
    pub const SCANNER_TRIGGER: &str = "scanner.trigger";
    pub const SCANNER_GUESS: &str = "scanner.guess";
    pub const SCANNER_SEARCH: &str = "scanner.search";
    pub const SCANNER_ADD: &str = "scanner.add";

    /// Every permission, in the order the web app lists them. Granting all of them is what the
    /// web app's "Set permissions" does to make someone an administrator.
    pub const ALL: [&str; 12] = [
        USERS_READ,
        USERS_WRITE,
        USERS_DELETE,
        APIKEYS_READ,
        APIKEYS_WRITE,
        CORE_READ,
        CORE_WRITE,
        CORE_PLAY,
        SCANNER_TRIGGER,
        SCANNER_GUESS,
        SCANNER_SEARCH,
        SCANNER_ADD,
    ];
}

/// A Kyoo user, as `/auth/users/...` answers it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub email: String,
    #[serde(default = "yes")]
    pub has_password: bool,
    pub created_date: Option<String>,
    pub last_seen: Option<String>,
    /// Kept as JSON: settings are written back whole, so unknown keys must survive.
    #[serde(default)]
    pub claims: Map<String, Value>,
    #[serde(default)]
    pub oidc: BTreeMap<String, OidcLink>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OidcLink {
    pub id: Option<String>,
    pub username: Option<String>,
    pub profile_url: Option<String>,
}

impl Account {
    pub fn can(&self, permission: &str) -> bool {
        self.claims
            .get("permissions")
            .and_then(Value::as_array)
            .is_some_and(|p| p.iter().any(|p| p.as_str() == Some(permission)))
    }

    /// The web app's definition of an administrator.
    pub fn is_admin(&self) -> bool {
        self.can(perm::USERS_WRITE)
    }

    /// Accounts are verified unless the claim says otherwise.
    pub fn verified(&self) -> bool {
        self.claims
            .get("verified")
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    pub fn settings(&self) -> Settings {
        Settings::parse(self.claims.get("settings"))
    }

    /// Path of the profile picture. The server answers 404 when there is none.
    pub fn logo_path(&self) -> String {
        format!("/auth/users/{}/logo", self.id)
    }
}

// --- settings ---------------------------------------------------------------------------------

/// What happens when a chapter of one kind starts.
pub const SKIP_BEHAVIORS: [(&str, &str); 4] = [
    ("autoSkip", "Auto skip"),
    ("autoSkipExceptFirstAppearance", "Auto skip except first appearance"),
    ("showSkipButton", "Show skip button"),
    ("disabled", "Do nothing"),
];

/// Chapter kinds with a skip setting, and whether "except first appearance" applies to them.
pub const SKIP_CHAPTERS: [(&str, &str, bool); 4] = [
    ("recap", "Recap", false),
    ("intro", "Intro", true),
    ("credits", "Credits", true),
    ("preview", "Preview", false),
];

pub const PREFER_ORIGINAL: [(&str, &str); 3] = [
    ("always", "Always"),
    ("non-logo", "Except logos"),
    ("never", "Never"),
];

/// `claims.settings`, with the web app's fallbacks for missing or invalid values.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub audio_language: String,
    /// `None` turns subtitles off by default.
    pub subtitle_language: Option<String>,
    pub show_collection_items: bool,
    pub prefer_original: String,
    /// Behaviour per chapter kind, keyed like [`SKIP_CHAPTERS`].
    pub chapter_skip: BTreeMap<String, String>,
}

impl Settings {
    pub fn parse(value: Option<&Value>) -> Self {
        let obj = value.and_then(Value::as_object);
        let get = |k: &str| obj.and_then(|o| o.get(k));
        let skip = get("chapterSkip").and_then(Value::as_object);
        let chapter_skip = SKIP_CHAPTERS
            .iter()
            .map(|(kind, _, first)| {
                let v = skip
                    .and_then(|s| s.get(*kind))
                    .and_then(Value::as_str)
                    .filter(|v| {
                        SKIP_BEHAVIORS.iter().any(|(b, _)| b == v)
                            && (*first || *v != "autoSkipExceptFirstAppearance")
                    })
                    .unwrap_or("showSkipButton");
                ((*kind).to_owned(), v.to_owned())
            })
            .collect();
        Settings {
            audio_language: get("audioLanguage")
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned(),
            subtitle_language: get("subtitleLanguage")
                .and_then(Value::as_str)
                .map(str::to_owned),
            show_collection_items: get("showCollectionItems")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            prefer_original: get("preferOriginal")
                .and_then(Value::as_str)
                .filter(|v| PREFER_ORIGINAL.iter().any(|(k, _)| k == v))
                .unwrap_or("non-logo")
                .to_owned(),
            chapter_skip,
        }
    }
}

/// The body that changes one setting. The server replaces `claims.settings` as a whole, so the
/// current settings go along, as the web app does.
pub fn setting_patch(account: &Account, key: &str, value: Value) -> Value {
    let mut settings = account
        .claims
        .get("settings")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    settings.insert(key.to_owned(), value);
    json!({ "claims": { "settings": settings } })
}

// --- server info ------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AuthInfo {
    #[serde(default)]
    pub public_url: String,
    #[serde(default)]
    pub oidc: BTreeMap<String, OidcProvider>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct OidcProvider {
    #[serde(default)]
    pub name: String,
    pub logo: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub created_date: Option<String>,
    pub last_used: Option<String>,
    pub device: Option<String>,
    #[serde(default)]
    pub current: bool,
}

/// A bare array, or a page of items: some list endpoints answer one, some the other.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum List<T> {
    Bare(Vec<T>),
    Paged { items: Vec<T> },
}

impl<T> List<T> {
    pub fn into_vec(self) -> Vec<T> {
        match self {
            List::Bare(v) | List::Paged { items: v } => v,
        }
    }
}

/// `2025-03-29T18:20:05.267Z` as `2025-03-29 18:20` (UTC, as the server sends it).
pub fn short_date(iso: &str) -> String {
    match (iso.get(..10), iso.get(11..16)) {
        (Some(d), Some(t)) => format!("{d} {t}"),
        _ => iso.to_owned(),
    }
}

/// Whether a server timestamp is a real one. Keys the server does not store carry year 1.
pub fn is_real_date(iso: Option<&str>) -> bool {
    iso.and_then(|d| d.get(..4))
        .and_then(|y| y.parse::<i32>().ok())
        .is_some_and(|y| y > 1)
}

// --- endpoints --------------------------------------------------------------------------------

/// The account behind the session.
pub fn me(api: &Api) -> Result<Account> {
    api.get_json("/auth/users/me")
}

/// Someone's account by id or username; `me` reads your own without `users.read`.
pub fn user(api: &Api, who: &str) -> Result<Account> {
    if who == "me" {
        me(api)
    } else {
        api.get_json(&format!("/auth/users/{}", encode_segment(who)))
    }
}

pub fn edit_me(api: &Api, body: Value) -> Result<Account> {
    api.send_json("PATCH", "/auth/users/me", Some(body))
}

pub fn set_setting(api: &Api, account: &Account, key: &str, value: Value) -> Result<Account> {
    edit_me(api, setting_patch(account, key, value))
}

/// Changes the password. `old` is required when the account already has one.
pub fn change_password(api: &Api, old: Option<String>, new: String) -> Result<()> {
    api.send(
        "PATCH",
        "/auth/users/me/password",
        Some(json!({ "oldPassword": old, "newPassword": new })),
    )
}

pub fn delete_logo(api: &Api) -> Result<()> {
    api.send("DELETE", "/auth/users/me/logo", None)
}

pub fn delete_me(api: &Api) -> Result<()> {
    api.send("DELETE", "/auth/users/me", None)
}

pub fn sessions(api: &Api) -> Result<Vec<Session>> {
    Ok(api
        .get_json::<List<Session>>("/auth/users/me/sessions")?
        .into_vec())
}

pub fn revoke_session(api: &Api, id: &str) -> Result<()> {
    api.send("DELETE", &format!("/auth/sessions/{}", encode_segment(id)), None)
}

/// Approves a device login code shown on another device, and returns that device's name.
pub fn approve_device(api: &Api, code: &str) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Approved {
        device: Option<String>,
    }
    let res: Value = api.send_json("PATCH", "/auth/device", Some(json!({ "code": code })))?;
    Ok(serde_json::from_value::<Approved>(res)
        .ok()
        .and_then(|a| a.device))
}

pub fn auth_info(api: &Api) -> Result<AuthInfo> {
    api.get_json("/auth/info")
}

pub fn unlink_oidc(api: &Api, provider: &str) -> Result<()> {
    api.send(
        "DELETE",
        &format!("/auth/oidc/login/{}", encode_segment(provider)),
        None,
    )
}

/// `XXXXYYYY` typed in any form, as the `XXXX-YYYY` the auth service expects.
pub fn format_device_code(input: &str) -> String {
    let letters: String = input
        .chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .take(8)
        .collect();
    if letters.len() > 4 {
        format!("{}-{}", &letters[..4], &letters[4..])
    } else {
        letters
    }
}

// --- profiles ---------------------------------------------------------------------------------

/// Watchlist tabs: filter value and label. `all` sends no filter.
pub const WATCH_STATUSES: [(&str, &str); 6] = [
    ("all", "All"),
    ("completed", "Completed"),
    ("watching", "Watching"),
    ("rewatching", "Rewatching"),
    ("dropped", "Dropped"),
    ("planned", "Planned"),
];

/// Entries someone watched, most recent first. `who` is `me`, an id or a username.
pub fn history(api: &Api, who: &str) -> Result<Page<Entry>> {
    api.get_json(&format!(
        "/api/profiles/{}/history?limit=20",
        encode_segment(who)
    ))
}

/// Shows in someone's watchlist, optionally with one watch status.
pub fn watchlist(api: &Api, who: &str, status: &str) -> Result<Page<Show>> {
    let path = format!("/api/profiles/{}/watchlist?limit=60", encode_segment(who));
    if status != "all" {
        return api.get_json(&crate::api::with_query(
            &path,
            [("filter", format!("watchStatus eq {status}"))],
        ));
    }
    api.get_json(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(claims: Value) -> Account {
        serde_json::from_value(json!({
            "id": "e05089d6", "username": "zoriya", "email": "k@z.dev",
            "hasPassword": false, "createdDate": "2025-03-29T18:20:05.267Z",
            "lastSeen": "2025-03-30T08:01:00Z", "claims": claims,
            "oidc": {"google": {"id": "1", "username": "z", "profileUrl": null}}
        }))
        .unwrap()
    }

    #[test]
    fn reads_permissions_and_admin_status() {
        let a = account(json!({"permissions": ["users.read", "users.write"], "verified": false}));
        assert!(a.can(perm::USERS_READ));
        assert!(!a.can(perm::APIKEYS_READ));
        assert!(a.is_admin());
        assert!(!a.verified());
        assert!(!a.has_password);
        assert_eq!(a.oidc["google"].username.as_deref(), Some("z"));
        let plain = account(json!({}));
        assert!(!plain.can(perm::CORE_READ) && !plain.is_admin() && plain.verified());
    }

    #[test]
    fn settings_fall_back_like_the_web_app() {
        let a = account(json!({"settings": {
            "audioLanguage": "jpn", "subtitleLanguage": null, "preferOriginal": "bogus",
            "chapterSkip": {"intro": "autoSkipExceptFirstAppearance",
                            "recap": "autoSkipExceptFirstAppearance", "credits": 3}
        }}));
        let s = a.settings();
        assert_eq!(s.audio_language, "jpn");
        assert_eq!(s.subtitle_language, None);
        assert_eq!(s.prefer_original, "non-logo");
        assert_eq!(s.chapter_skip["intro"], "autoSkipExceptFirstAppearance");
        assert_eq!(s.chapter_skip["recap"], "showSkipButton");
        assert_eq!(s.chapter_skip["credits"], "showSkipButton");
        assert_eq!(s.chapter_skip["preview"], "showSkipButton");
        assert_eq!(account(json!({})).settings().audio_language, "default");
    }

    #[test]
    fn setting_patches_keep_the_other_settings() {
        let a = account(json!({"settings": {"audioLanguage": "jpn", "futureKey": 1}}));
        let body = setting_patch(&a, "subtitleLanguage", json!("eng"));
        assert_eq!(
            body,
            json!({"claims": {"settings": {
                "audioLanguage": "jpn", "futureKey": 1, "subtitleLanguage": "eng"
            }}})
        );
    }

    #[test]
    fn parses_bare_and_paged_lists() {
        let bare: List<Session> = serde_json::from_value(json!([
            {"id": "a", "createdDate": "x", "lastUsed": "y", "device": null, "current": true}
        ]))
        .unwrap();
        assert!(bare.into_vec()[0].current);
        let paged: List<Session> =
            serde_json::from_value(json!({"items": [{"id": "b"}], "this": "", "next": null}))
                .unwrap();
        assert_eq!(paged.into_vec()[0].id, "b");
    }

    #[test]
    fn formats_codes_and_dates() {
        assert_eq!(format_device_code("abcd efgh"), "ABCD-EFGH");
        assert_eq!(format_device_code("ab-c"), "ABC");
        assert_eq!(format_device_code("ABCDEFGHIJ"), "ABCD-EFGH");
        assert_eq!(short_date("2025-03-29T18:20:05.267Z"), "2025-03-29 18:20");
        assert!(!is_real_date(Some("0001-01-01T00:00:00Z")));
        assert!(is_real_date(Some("2025-03-29T18:20:05Z")));
        assert!(!is_real_date(None));
    }
}
