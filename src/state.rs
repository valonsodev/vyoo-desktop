//! Navigation, session and background loading shared by every screen.

use crate::account::{self, Account};
use crate::api::{self, Api};
use crate::config::{Config, PlaybackMode};
use crate::headers::CustomHeaders;
use crate::player::Display;
use std::sync::{Arc, Mutex};
use videox_wgpu::wgpu30::Output;
use zgui::prelude::*;
use zgui::reactive::task::Task;
use zgui::reactive::{LocalStorage, Owner, StoredValue, blocking, spawn_detached, spawn_local};

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Login,
    Home,
    /// Every show, sorted and filtered, or search results.
    Library,
    Details {
        kind: String,
        slug: String,
    },
    Watch {
        slug: String,
    },
    Settings {
        tab: SettingsTab,
    },
    /// `user` is `me`, an id or a username.
    Profile {
        user: String,
    },
    /// Someone in a cast or crew, and what they were in.
    Person {
        slug: String,
    },
    /// A studio, and what it made.
    Studio {
        slug: String,
    },
}

/// The two halves of the settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    /// This app and the signed-in account.
    Client,
    /// The server: unmatched files, streams, users and API keys.
    Admin,
}

/// The top-level places the header links to. A sub-page keeps the one it was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Home,
    Library,
}

/// The admin pages, in the order the web app shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdminTab {
    Unmatched,
    Streams,
    Users,
    ApiKeys,
}

impl AdminTab {
    pub const ALL: [AdminTab; 4] = [
        AdminTab::Unmatched,
        AdminTab::Streams,
        AdminTab::Users,
        AdminTab::ApiKeys,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AdminTab::Unmatched => "Unmatched",
            AdminTab::Streams => "Streams",
            AdminTab::Users => "Users",
            AdminTab::ApiKeys => "API keys",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            AdminTab::Unmatched => "unmatched",
            AdminTab::Streams => "streams",
            AdminTab::Users => "users",
            AdminTab::ApiKeys => "apikeys",
        }
    }

    /// What the page needs, as the web app checks it.
    pub fn permission(self) -> &'static str {
        match self {
            AdminTab::Unmatched => account::perm::SCANNER_TRIGGER,
            AdminTab::Streams | AdminTab::Users => account::perm::USERS_READ,
            AdminTab::ApiKeys => account::perm::APIKEYS_READ,
        }
    }
}

impl Route {
    /// Parses the web app's paths for the pages this client has: `settings`, `profile`,
    /// `profiles/NAME`, `admin` and `admin/TAB`.
    pub fn from_path(path: &str) -> Option<Route> {
        let path = path.trim_matches('/');
        let (head, rest) = path.split_once('/').unwrap_or((path, ""));
        match (head, rest) {
            ("settings", "") => Some(Route::Settings {
                tab: SettingsTab::Client,
            }),
            ("profile", "") => Some(Route::Profile { user: "me".into() }),
            ("profiles", user) if !user.is_empty() && !user.contains('/') => Some(Route::Profile {
                user: user.to_owned(),
            }),
            ("admin", "") => Some(Route::Settings {
                tab: SettingsTab::Admin,
            }),
            ("admin", tab) => AdminTab::ALL
                .into_iter()
                .any(|t| t.slug() == tab)
                .then_some(Route::Settings {
                    tab: SettingsTab::Admin,
                }),
            ("library", "") => Some(Route::Library),
            ("staff", slug) if !slug.is_empty() && !slug.contains('/') => Some(Route::Person {
                slug: slug.to_owned(),
            }),
            ("studios", slug) if !slug.is_empty() && !slug.contains('/') => Some(Route::Studio {
                slug: slug.to_owned(),
            }),
            _ => None,
        }
    }
}

/// A screen left by navigating away, with where its page was scrolled and which control had the
/// keyboard, so that Back and Forward return to the same spot.
#[derive(Clone, Debug, PartialEq)]
pub struct Visit {
    pub route: Route,
    pub spot: Spot,
    /// The search text, which decides what the Library shows.
    pub search: String,
    /// The header tab the screen belonged to.
    pub section: Section,
}

/// Where a page was scrolled, and which of its controls was focused: its index among the page's
/// controls and how many there were, so a page still loading is not given the wrong one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub scroll: f32,
    pub focus: Option<(usize, usize)>,
}

/// The most screens Back can return through.
const HISTORY_LIMIT: usize = 100;

#[derive(Clone, Copy)]
pub struct Ctx {
    pub api: StoredValue<Api, LocalStorage>,
    pub output: StoredValue<Output, LocalStorage>,
    pub playback_mode: PlaybackMode,
    pub display: StoredValue<Arc<Mutex<Display>>, LocalStorage>,
    pub route: RwSignal<Route>,
    history: StoredValue<Vec<Visit>, LocalStorage>,
    /// The screens Back left, for Forward. Going anywhere new empties it.
    forward: StoredValue<Vec<Visit>, LocalStorage>,
    pub username: RwSignal<Option<String>>,
    /// The signed-in account with its permissions and settings, once loaded. `None` for guests
    /// and while it loads.
    pub account: RwSignal<Option<Account>>,
    /// Set when loading the account failed, so pages stop waiting for it.
    account_failed: RwSignal<bool>,
    /// The library search text, kept across navigation.
    pub search: RwSignal<String>,
    /// The Library's kind and sort, as indexes of its choices, kept across navigation.
    pub library_kind: RwSignal<usize>,
    pub library_sort: RwSignal<usize>,
    /// The Library's filters panel, kept across navigation.
    pub library_filters: crate::ui::library::Filters,
    /// The season picked on each series page, by series slug, kept while the app runs.
    pub picked_seasons: StoredValue<std::collections::HashMap<String, i64>, LocalStorage>,
    /// The video to play from its beginning rather than where it was left, until it opens.
    pub start_over: StoredValue<Option<String>, LocalStorage>,
    /// What the app last did or failed to do, shown for a moment over any page.
    message: RwSignal<Option<Message>>,
    /// The latest searches, newest first.
    pub recent_searches: RwSignal<Vec<String>>,
    /// The library's genres with a title of each, once the search panel has asked for them.
    pub genres: RwSignal<Load<Vec<crate::ui::search::GenreTile>>>,
    /// Where the screen that is opening from the history was left, until it is put back.
    pub pending_spot: RwSignal<Option<Spot>>,
    /// How many titles the Library had loaded, so returning to it loads as many again.
    pub library_loaded: StoredValue<usize>,
    /// The header tab to mark as current.
    pub section: RwSignal<Section>,
    /// The window's root element, the header and its search field, for the keyboard shortcuts.
    pub app: NodeRef,
    pub header: NodeRef,
    pub search_field: NodeRef,
    /// What the empty search offers, while it is open.
    pub search_panel: NodeRef,
    /// The Library's titles, which Down from the search goes to.
    pub results: NodeRef,
    /// The current page's Back link, which Down from the search passes over.
    pub back_link: NodeRef,
    /// The current screen's vertical scroll area.
    pub page_scroll: NodeRef,
    /// Set when typing in the search opens the Library, so its header takes the keyboard back:
    /// the field that had it, which the new header's field replaces.
    pub keep_search_focus: RwSignal<Option<NodeId>>,
    /// Videos being saved to the Downloads folder, and those saved.
    pub downloads: crate::downloads::Downloads,
    /// Player step sizes and speed presets from `config.toml` (reloaded live on edit).
    pub player_config: RwSignal<crate::config::PlayerConfig>,
    /// Keyboard shortcuts from `config.toml` (reloaded live on edit and updated from Settings).
    pub shortcuts: RwSignal<crate::shortcuts::Shortcuts>,
    /// True while Settings is capturing a new key binding, so browsing shortcuts stand down.
    pub capturing_shortcut: RwSignal<bool>,
}

impl Ctx {
    pub fn new(api: Api, output: Output, display: Arc<Mutex<Display>>, config: &Config) -> Self {
        let start = if config.token.is_some() && config.server.is_some() {
            Route::Home
        } else {
            Route::Login
        };
        Self {
            api: StoredValue::new_local(api),
            output: StoredValue::new_local(output),
            playback_mode: config.playback_mode,
            display: StoredValue::new_local(display),
            route: RwSignal::new(start),
            history: StoredValue::new_local(Vec::new()),
            forward: StoredValue::new_local(Vec::new()),
            username: RwSignal::new(config.username.clone()),
            account: RwSignal::new(None),
            account_failed: RwSignal::new(false),
            search: RwSignal::new(String::new()),
            library_kind: RwSignal::new(0),
            library_sort: RwSignal::new(0),
            library_filters: Default::default(),
            library_loaded: StoredValue::new(0),
            start_over: StoredValue::new_local(None),
            message: RwSignal::new(None),
            recent_searches: RwSignal::new(config.recent_searches.clone()),
            genres: RwSignal::new(Load::Loading),
            pending_spot: RwSignal::new(None),
            picked_seasons: StoredValue::new_local(std::collections::HashMap::new()),
            section: RwSignal::new(Section::Home),
            app: NodeRef::new(),
            header: NodeRef::new(),
            search_field: NodeRef::new(),
            search_panel: NodeRef::new(),
            results: NodeRef::new(),
            back_link: NodeRef::new(),
            page_scroll: NodeRef::new(),
            keep_search_focus: RwSignal::new(None),
            downloads: crate::downloads::Downloads::new(),
            player_config: RwSignal::new(config.player.clone()),
            shortcuts: RwSignal::new(config.shortcuts.clone()),
            capturing_shortcut: RwSignal::new(false),
        }
    }

    pub fn api(self) -> Api {
        self.api.get_value()
    }

    pub fn prefer_original_images(self) -> bool {
        self.account.with(|account| {
            account
                .as_ref()
                .is_none_or(|account| account.settings().prefer_original != "never")
        })
    }

    pub fn go(self, route: Route) {
        let current = self.route.get_untracked();
        if current == route {
            return;
        }
        // A search that led to a title is worth offering again.
        if matches!((&current, &route), (Route::Library, Route::Details { .. })) {
            self.remember_search();
        }
        if !matches!(current, Route::Login) {
            let visit = self.visit(current);
            self.history.update_value(|h| {
                h.push(visit);
                if h.len() > HISTORY_LIMIT {
                    h.remove(0);
                }
            });
        }
        self.forward.set_value(Vec::new());
        self.show(route);
    }

    /// Shows `message` for a few seconds over any page.
    pub fn say(self, message: impl Into<String>) {
        self.show_message(false, message.into());
    }

    /// As [`say`](Self::say), for something that went wrong.
    pub fn say_error(self, message: impl Into<String>) {
        self.show_message(true, message.into());
    }

    fn show_message(self, error: bool, text: String) {
        let id = self.message.with_untracked(|m| m.as_ref().map_or(0, |m| m.id)) + 1;
        self.message.set(Some(Message { id, error, text }));
        spawn_local(async move {
            futures_timer::Delay::new(std::time::Duration::from_secs(if error { 8 } else { 4 })).await;
            if self.message.with_untracked(|m| m.as_ref().is_some_and(|m| m.id == id)) {
                self.message.set(None);
            }
        });
    }

    /// The message to show, if any. Tracks it.
    pub fn message(self) -> Option<Message> {
        self.message.get()
    }

    /// Puts the current search first among the recent ones.
    pub fn remember_search(self) {
        let query = self.search.get_untracked();
        let recent = self.recent_searches.with_untracked(|r| with_search(r, &query));
        if self.recent_searches.with_untracked(|r| *r != recent) {
            self.set_recent_searches(recent);
        }
    }

    pub fn set_recent_searches(self, recent: Vec<String>) {
        self.recent_searches.set(recent.clone());
        Config::update_or_warn(|config| config.recent_searches = recent);
    }

    /// Whether Back leads anywhere but the root of the current tab.
    pub fn can_go_back(self) -> bool {
        self.history.with_value(|h| !h.is_empty())
    }

    /// The current screen as it stands, to come back to.
    fn visit(self, route: Route) -> Visit {
        Visit {
            route,
            spot: crate::ui::keys::spot(self),
            search: self.search.get_untracked(),
            section: self.section.get_untracked(),
        }
    }

    /// Moves to `route` without leaving the current one in the history.
    pub fn replace(self, route: Route) {
        self.show(route);
    }

    fn show(self, route: Route) {
        // A screen still waiting for its spot gives up on it when another one opens.
        self.pending_spot.set(None);
        match route {
            Route::Home => self.section.set(Section::Home),
            Route::Library => self.section.set(Section::Library),
            _ => {}
        }
        self.route.set(route);
    }

    /// Opens a header tab. The history restarts there, so Back never leads across tabs. Home
    /// also drops the search.
    pub fn open_section(self, section: Section) {
        self.history.set_value(Vec::new());
        self.forward.set_value(Vec::new());
        if section == Section::Home {
            self.search.set(String::new());
        }
        self.show(match section {
            Section::Home => Route::Home,
            Section::Library => Route::Library,
        });
    }

    /// Returns to the previous screen, scrolled and focused as it was left. With no history, goes
    /// to the root of the current tab.
    pub fn back(self) {
        let current = self.route.get_untracked();
        let prev = self.history.try_update_value(|h| h.pop()).flatten();
        let prev = prev.unwrap_or_else(|| Visit {
            route: match self.section.get_untracked() {
                Section::Home => Route::Home,
                Section::Library => Route::Library,
            },
            spot: Spot::default(),
            search: String::new(),
            section: self.section.get_untracked(),
        });
        if prev.route == current {
            return;
        }
        let left = self.visit(current);
        self.forward.update_value(|f| f.push(left));
        self.arrive(prev);
    }

    /// Goes again to the screen Back left, if there is one.
    pub fn go_forward(self) {
        let Some(next) = self.forward.try_update_value(|f| f.pop()).flatten() else { return };
        let left = self.visit(self.route.get_untracked());
        self.history.update_value(|h| h.push(left));
        self.arrive(next);
    }

    /// Shows a screen from the history and puts back its scroll position and focus. The Library
    /// gets back the search it showed, and leaving it for another screen ends the search.
    fn arrive(self, visit: Visit) {
        if matches!(visit.route, Route::Library) {
            self.search.set(visit.search);
        } else if matches!(self.route.get_untracked(), Route::Library) {
            self.search.set(String::new());
        }
        self.section.set(visit.section);
        self.show(visit.route);
        if visit.spot != Spot::default() {
            self.pending_spot.set(Some(visit.spot));
        }
    }

    pub fn signed_in(
        self,
        server: String,
        headers: CustomHeaders,
        token: Option<String>,
        username: Option<String>,
    ) {
        let api = self.api();
        api.set_session(&server, token.clone(), headers.clone());
        Config::update_or_warn(|config| {
            config.server = Some(server);
            config.headers = headers;
            config.token = token;
            config.username = username.clone();
        });
        self.username.set(username);
        self.account.set(None);
        self.genres.set(Load::Loading);
        self.history.set_value(Vec::new());
        self.forward.set_value(Vec::new());
        self.route.set(Route::Home);
        self.refresh_account();
    }

    pub fn sign_out(self) {
        let api = self.api();
        let session = api.snapshot();
        spawn_detached(async move {
            blocking(move || session.logout()).await;
        });
        api.set_token(None);
        Config::update_or_warn(|config| {
            config.token = None;
            config.username = None;
            config.recent_searches.clear();
        });
        self.recent_searches.set(Vec::new());
        self.genres.set(Load::Loading);
        self.username.set(None);
        self.account.set(None);
        self.history.set_value(Vec::new());
        self.forward.set_value(Vec::new());
        self.route.set(Route::Login);
    }

    /// Reloads the signed-in account. Does nothing for guests.
    pub fn refresh_account(self) {
        if self.api().token().is_none() {
            return;
        }
        self.account_failed.set(false);
        fetch_then(self, account::me, move |result| match result {
            Load::Ready(account) => self.set_account(account),
            Load::Failed(e) => {
                log::warn!("could not load the account: {e}");
                self.account_failed.set(true);
            }
            Load::Loading => {}
        });
    }

    /// Publishes an account the server returned, such as the answer to a settings change.
    pub fn set_account(self, account: Account) {
        if self.username.get_untracked().as_deref() != Some(account.username.as_str()) {
            Config::update_or_warn(|config| config.username = Some(account.username.clone()));
            self.username.set(Some(account.username.clone()));
        }
        self.account.set(Some(account));
    }

    /// Whether the signed-in account holds `permission`. Tracks the account.
    pub fn can(self, permission: &str) -> bool {
        self.account
            .with(|a| a.as_ref().is_some_and(|a| a.can(permission)))
    }

    /// Whether a real account (not a guest) is signed in. Tracks the session.
    pub fn has_account(self) -> bool {
        self.username.with(Option::is_some)
    }

    /// Whether the session has a token but its account has not loaded yet. Tracks the account.
    pub fn account_pending(self) -> bool {
        self.account.with(Option::is_none)
            && !self.account_failed.get()
            && self.api.with_value(|a| a.token().is_some())
    }

    /// The admin pages the signed-in account may open. Tracks the account.
    pub fn admin_tabs(self) -> Vec<AdminTab> {
        AdminTab::ALL
            .into_iter()
            .filter(|t| self.can(t.permission()))
            .collect()
    }

    /// Reacts to a failed request: an expired session returns to the login screen.
    pub fn handle_error(self, e: &anyhow::Error) -> String {
        if api::is_unauthorized(e) && self.api().token().is_some() {
            self.sign_out();
        }
        format!("{e:#}")
    }
}

/// A short message about something the app did.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    id: u64,
    pub error: bool,
    pub text: String,
}

/// How many recent searches are kept.
const RECENT_SEARCHES: usize = 8;

/// `recent` with `query` first, without an older one that differs only in case.
fn with_search(recent: &[String], query: &str) -> Vec<String> {
    let query = query.trim();
    if query.is_empty() {
        return recent.to_vec();
    }
    let same = |other: &&String| other.to_lowercase() != query.to_lowercase();
    std::iter::once(query.to_owned())
        .chain(recent.iter().filter(same).cloned())
        .take(RECENT_SEARCHES)
        .collect()
}

pub fn use_ctx() -> Ctx {
    use_local_context::<Ctx>().expect("Ctx is provided at the root")
}

#[derive(Clone, PartialEq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(t) => Some(t),
            _ => None,
        }
    }
}

/// Runs `work` on a worker thread and publishes its result in the returned signal.
pub fn fetch<T, F>(ctx: Ctx, work: F) -> RwSignal<Load<T>>
where
    T: Send + Sync + 'static,
    F: FnOnce(&Api) -> anyhow::Result<T> + Send + 'static,
{
    let signal = RwSignal::new(Load::Loading);
    fetch_into(ctx, signal, work);
    signal
}

/// As [`fetch`], into an existing signal.
pub fn fetch_into<T, F>(ctx: Ctx, signal: RwSignal<Load<T>>, work: F)
where
    T: Send + Sync + 'static,
    F: FnOnce(&Api) -> anyhow::Result<T> + Send + 'static,
{
    fetch_then(ctx, work, move |value| {
        let _ = signal.try_set(value);
    });
}

/// Loads `work` into a new signal now, and returns the signal and a callback that loads it again,
/// for a Try again button.
pub fn fetch_again<T, F>(ctx: Ctx, work: F) -> (RwSignal<Load<T>>, zgui::reactive::UnsyncCallback<()>)
where
    T: Send + Sync + 'static,
    F: Fn(&Api) -> anyhow::Result<T> + Clone + Send + 'static,
{
    let signal = RwSignal::new(Load::Loading);
    let again = zgui::reactive::UnsyncCallback::new(move |()| {
        let work = work.clone();
        signal.set(Load::Loading);
        fetch_into(ctx, signal, move |api| work(api));
    });
    again.run(());
    (signal, again)
}

/// Runs `work` on a worker thread, then `done` on the UI thread with its result.
pub fn fetch_then<T, F, D>(ctx: Ctx, work: F, done: D)
where
    T: Send + 'static,
    F: FnOnce(&Api) -> anyhow::Result<T> + Send + 'static,
    D: FnOnce(Load<T>) + Send + 'static,
{
    let session = ctx.api().snapshot();
    spawn_detached(async move {
        if let Some(value) = load(ctx, session, work).await {
            done(value);
        }
    });
}

/// Like [`fetch_then`], but drops the result when cancelled or when the view is disposed.
pub fn fetch_scoped<T, F, D>(ctx: Ctx, work: F, done: D) -> Task
where
    T: Send + 'static,
    F: FnOnce(&Api) -> anyhow::Result<T> + Send + 'static,
    D: FnOnce(Load<T>) + 'static,
{
    let owner = Owner::current().map(|owner| owner.downgrade());
    let session = ctx.api().snapshot();
    spawn_local(async move {
        if let Some(value) = load(ctx, session, work).await
            && let Some(owner) = owner.and_then(|owner| owner.upgrade())
        {
            owner.with(|| done(value));
        }
    })
}

async fn load<T, F>(ctx: Ctx, session: Api, work: F) -> Option<Load<T>>
where
    T: Send + 'static,
    F: FnOnce(&Api) -> anyhow::Result<T> + Send + 'static,
{
    let api = session.clone();
    let result = blocking(move || work(&api)).await;
    if !ctx.api().same_session(&session) {
        return None;
    }
    Some(match result {
        Ok(value) => Load::Ready(value),
        Err(error) => Load::Failed(ctx.handle_error(&error)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_searches_are_newest_first_without_repeats() {
        let recent: Vec<String> = ["sintel", "lain"].map(String::from).to_vec();
        assert_eq!(with_search(&recent, " Lain "), ["Lain", "sintel"]);
        assert_eq!(with_search(&recent, "  "), recent);
        let many = (0..20).fold(Vec::new(), |r, i| with_search(&r, &i.to_string()));
        assert_eq!(many.len(), RECENT_SEARCHES);
        assert_eq!(many[0], "19");
    }

    #[test]
    fn parses_web_paths() {
        assert_eq!(
            Route::from_path("settings"),
            Some(Route::Settings {
                tab: SettingsTab::Client
            })
        );
        assert_eq!(
            Route::from_path("/profiles/zoriya/"),
            Some(Route::Profile {
                user: "zoriya".into()
            })
        );
        assert_eq!(
            Route::from_path("profile"),
            Some(Route::Profile { user: "me".into() })
        );
        let admin = Some(Route::Settings {
            tab: SettingsTab::Admin,
        });
        assert_eq!(Route::from_path("admin/apikeys"), admin);
        assert_eq!(Route::from_path("admin"), admin);
        assert_eq!(Route::from_path("library"), Some(Route::Library));
        assert_eq!(Route::from_path("admin/nope"), None);
        assert_eq!(Route::from_path("profiles/a/b"), None);
    }
}
