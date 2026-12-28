//! Settings, in two tabs. Client: library, playback and chapter-skip preferences stored on the
//! account, the account itself, its sessions and linked SSO accounts, and this app's theme, in one
//! page. Admin: the server's administration pages, for accounts that may open them.

use crate::account::{self, AuthInfo, PREFER_ORIGINAL, SKIP_BEHAVIORS, SKIP_CHAPTERS, Session};
use crate::config::{Config, PlaybackMode, VideoOutput};
use crate::state::{AdminTab, Ctx, Load, Route, SettingsTab, fetch_then, use_ctx};
#[allow(unused_imports)]
use crate::ui::admin::{AdminSections, AdminSectionsProps};
use crate::ui::icons::*;
use crate::ui::parts::*;
use crate::ui::widgets::*;
use serde_json::{Value, json};
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, StoredValue, blocking, spawn_local};
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;
use zgui_ui_icons::set::mark::CROSS;

use crate::lang::LANGUAGES;

fn options(first: &[(&str, &str)], current: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = first
        .iter()
        .chain(LANGUAGES.iter())
        .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
        .collect();
    // A code set elsewhere (the web app uses other lists) stays selectable.
    if !current.is_empty() && !out.iter().any(|(v, _)| v == current) {
        out.insert(first.len(), (current.to_owned(), current.to_owned()));
    }
    out
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Username,
    Email,
    Password,
    Delete,
    Device,
}

/// A group of settings with a heading in the page and a link in the side rail.
#[derive(Clone, Copy)]
struct Group {
    title: &'static str,
    /// Whether the group needs a signed-in account.
    account: bool,
}

const GROUPS: [Group; 4] = [
    Group { title: "Library", account: true },
    Group { title: "Playback", account: true },
    Group { title: "Account", account: true },
    Group { title: "This app", account: false },
];

thread_local! {
    /// The section a newly opened settings tab scrolls to, set by a rail link of the other tab.
    static PENDING_JUMP: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[component]
pub fn Settings(tab: SettingsTab) -> impl IntoView {
    let ctx = use_ctx();
    use_window().set_title(match tab {
        SettingsTab::Client => "Settings — Vyoo",
        SettingsTab::Admin => "Administration — Vyoo",
    });
    let dialog = RwSignal::new_local(None::<Dialog>);
    let has_session = ctx.api().token().is_some();
    let saving = RwSignal::new_local(false);
    let error = RwSignal::new_local(None::<String>);
    let account_ready = Memo::new(move |_| ctx.account.with(Option::is_some));
    let can_admin = Memo::new(move |_| !ctx.admin_tabs().is_empty());
    let group_refs: [NodeRef; 4] = std::array::from_fn(|_| NodeRef::new());
    let admin_refs: [NodeRef; 4] = std::array::from_fn(|_| NodeRef::new());
    let jump = move |node: NodeRef| node.scroll_to(ScrollTarget::IntoViewStart, ScrollBehavior::Smooth);

    // A rail link of the other tab opens that tab, and the new page scrolls to the section.
    let open = move |which: SettingsTab, index: usize| {
        if which == tab {
            let refs = if tab == SettingsTab::Client { group_refs } else { admin_refs };
            jump(refs[index]);
        } else {
            PENDING_JUMP.set(Some(index));
            ctx.replace(Route::Settings { tab: which });
        }
    };
    let pending = zgui::reactive::RenderEffect::new(move |_| {
        let Some(index) = PENDING_JUMP.get() else { return };
        let refs = if tab == SettingsTab::Client { group_refs } else { admin_refs };
        if refs[index].get().is_some() {
            PENDING_JUMP.set(None);
            refs[index].scroll_to(ScrollTarget::IntoViewStart, ScrollBehavior::Instant);
        }
    });
    on_cleanup_local(move || drop(pending));
    let rail_link = move |which: SettingsTab, index: usize, label: &'static str| {
        view! {
            control(
                class = "rail-link",
                tabindex = Focus::Sequential,
                a11y:role = Role::Link,
                a11y:label = label,
                on:click = move |_| open(which, index)
            ) {
                text {{label}}
            }
        }
    };

    let group_body = move |index: usize| -> AnyView {
        let needs_account = GROUPS[index].account;
        if needs_account && !account_ready.get() {
            return account_loading(ctx);
        }
        match index {
            0 => preference_sections(ctx, true, saving, error),
            1 => preference_sections(ctx, false, saving, error),
            2 => AnyView::new(view! {
                {account_section(ctx, dialog)}
                OidcSection()
                SessionsSection(dialog = dialog)
            }),
            _ => AnyView::new(view! { ClientSettings() }),
        }
    };
    let groups: Vec<usize> = (0..GROUPS.len())
        .filter(|&i| has_session || !GROUPS[i].account)
        .collect();
    let rail_groups = groups.clone();

    view! {
        column(class = "screen") {
            Header()
            row(class = "settings-layout") {
                column(class = "settings-rail") {
                    BackLink()
                    text(class = "page-title settings-rail__title", a11y:role = Role::Heading, a11y:level = 1usize) {"Settings"}
                    column(class = "settings-rail__links", a11y:role = Role::Navigation, a11y:label = "Settings sections") {
                        column(class = "rail-group", class:rail-group-current = tab == SettingsTab::Client) {
                            text(class = "rail-group__label", a11y:role = Role::Heading, a11y:level = 2usize) {"Client"}
                            for i in move || rail_groups.clone(), key = |i: &usize| *i {
                                {rail_link(SettingsTab::Client, i, GROUPS[i].title)}
                            }
                        }
                        if move || can_admin.get() {
                            column(class = "rail-group", class:rail-group-current = tab == SettingsTab::Admin) {
                                text(class = "rail-group__label", a11y:role = Role::Heading, a11y:level = 2usize) {"Admin"}
                                for item in move || ctx.admin_tabs(), key = |t: &AdminTab| t.slug() {
                                    {rail_link(SettingsTab::Admin, admin_index(item), item.label())}
                                }
                            }
                        }
                    }
                }
                column(class = "scroll settings-scroll", node_ref = ctx.page_scroll) {
                    {if tab == SettingsTab::Client {
                        AnyView::new(view! {
                            column(class = "settings-sections") {
                                for i in move || groups.clone(), key = |i: &usize| *i {
                                    column(class = "settings-section", node_ref = group_refs[i]) {
                                        row(class = "settings-section__head") {
                                            text(class = "settings-section__title", a11y:role = Role::Heading, a11y:level = 2usize) {{GROUPS[i].title}}
                                        }
                                        {move || group_body(i)}
                                    }
                                }
                            }
                        })
                    } else {
                        AnyView::new(view! { AdminSections(refs = admin_refs) })
                    }}
                }
            }
            {move || match dialog.get() {
                None => AnyView::new(()),
                Some(which) => dialog_view(ctx, dialog, which),
            }}
        }
    }
}

/// Where `tab` sits in [`AdminTab::ALL`], for its rail link.
pub fn admin_index(tab: AdminTab) -> usize {
    AdminTab::ALL.iter().position(|t| *t == tab).unwrap_or(0)
}

fn account_loading(ctx: Ctx) -> AnyView {
    loading_or_error(
        (!ctx.account_pending()).then(|| "Could not load your account.".to_string()),
        move || ctx.refresh_account(),
    )
}

/// A titled card of preference rows.
/// A card of rows under its title. A section of one card passes no title: the section's says it.
fn prefs(title: &'static str, rows: impl IntoView + 'static) -> AnyView {
    let titled = !title.is_empty();
    AnyView::new(view! {
        column(class = "prefs") {
            if move || titled {
                text(class = "prefs__title", a11y:role = Role::Heading, a11y:level = 3usize) {{title}}
            }
            column(class = "prefs__card") {{rows}}
        }
    })
}

/// One preference row: label, description and controls on the right.
fn pref(
    label: impl Into<String>,
    detail: impl Fn() -> String + 'static,
    controls: impl IntoView + 'static,
) -> AnyView {
    let label = label.into();
    AnyView::new(view! {
        row(class = "pref", a11y:role = Role::Group, a11y:label = label.clone()) {
            column(class = "pref__text") {
                text(class = "pref__label", a11y:hidden = true) {{label}}
                text(class = "pref__detail", a11y:role = Role::Label) {{detail}}
            }
            row(class = "pref__controls") {{controls}}
        }
    })
}

/// A setting stored in the account's claims, read from the shared account.
fn setting<T: Default + 'static>(
    ctx: Ctx,
    read: impl Fn(&account::Settings) -> T + 'static,
) -> impl Fn() -> T + Copy + 'static {
    let read = StoredValue::new_local(std::rc::Rc::new(read));
    move || {
        ctx.account
            .with(|a| a.as_ref().map(|a| read.with_value(|r| r(&a.settings()))))
            .unwrap_or_default()
    }
}

fn preference_sections(
    ctx: Ctx,
    library: bool,
    saving: RwSignal<bool, LocalStorage>,
    error: RwSignal<Option<String>, LocalStorage>,
) -> AnyView {
    let save = move |key: &'static str, value: Value| {
        if saving.get_untracked() {
            return;
        }
        let Some(current) = ctx.account.get_untracked() else {
            return;
        };
        saving.set(true);
        error.set(None);
        fetch_then(
            ctx,
            move |api| account::set_setting(api, &current, key, value),
            move |result| {
                let _ = saving.try_set(false);
                match result {
                    Load::Ready(account) => ctx.set_account(account),
                    Load::Failed(e) => {
                        let _ = error.try_set(Some(e));
                    }
                    Load::Loading => {}
                }
            },
        );
    };
    let current = |f: fn(&account::Settings) -> String| -> Signal<String, LocalStorage> {
        let read = setting(ctx, f);
        Signal::derive_local(read)
    };

    let collections = Signal::derive_local(setting(ctx, |s| s.show_collection_items));
    let original = current(|s| s.prefer_original.clone());
    let audio = current(|s| s.audio_language.clone());
    let subtitle = current(|s| s.subtitle_language.clone().unwrap_or_else(|| "none".into()));
    let audio_options = options(
        &[("default", "Default track"), ("original", "Original")],
        &audio.get_untracked(),
    );
    let subtitle_options = options(
        &[("none", "None"), ("default", "Default track")],
        &subtitle.get_untracked(),
    );

    let skip_rows: Vec<AnyView> = SKIP_CHAPTERS
        .iter()
        .map(|&(kind, label, first_too)| {
            let value = Signal::derive_local(setting(ctx, move |s| {
                s.chapter_skip.get(kind).cloned().unwrap_or_default()
            }));
            let choices: Vec<(String, String)> = SKIP_BEHAVIORS
                .iter()
                .filter(|(b, _)| first_too || *b != "autoSkipExceptFirstAppearance")
                .map(|(b, l)| ((*b).to_owned(), (*l).to_owned()))
                .collect();
            let description = format!(
                "What happens when {} {} chapter starts",
                if kind == "intro" { "an" } else { "a" },
                label.to_lowercase()
            );
            pref(
                label,
                move || description.clone(),
                picker(label, choices, value, move |picked: String| {
                    let mut skip = ctx
                        .account
                        .with_untracked(|a| a.as_ref().map(|a| a.settings().chapter_skip))
                        .unwrap_or_default();
                    skip.insert(kind.to_owned(), picked);
                    save("chapterSkip", json!(skip));
                }),
            )
        })
        .collect();

    let content = if library {
        AnyView::new(view! { {prefs("", view! {
            {pref("Show items in collections",
                || "Also list movies and series that belong to a collection when browsing".into(),
                view! {
                    Switch(
                        a11y:label = "Show items in collections",
                        checked = Binding::controlled(collections, move |checked| save("showCollectionItems", json!(checked))),
                        disabled = Signal::derive_local(move || saving.get())
                    )
                },
            )}
            {pref("Prefer original images",
                || "Use original-language artwork when available".into(),
                picker(
                    "Prefer original images",
                    pairs(&PREFER_ORIGINAL),
                    original,
                    move |v: String| save("preferOriginal", json!(v)),
                ),
            )}
        })} })
    } else {
        AnyView::new(view! { {prefs("Languages", view! {
            {pref("Audio language",
                || "The audio track picked first when a video has several".into(),
                picker("Audio language", audio_options, audio, move |v: String| {
                    save("audioLanguage", json!(v))
                }),
            )}
            {pref("Subtitle language",
                || "The subtitles turned on when a video starts".into(),
                picker("Subtitle language", subtitle_options, subtitle, move |v: String| {
                    save("subtitleLanguage", if v == "none" { Value::Null } else { json!(v) })
                }),
            )}
        })}
        {prefs("Chapter skipping", skip_rows)}
        {subtitle_style_section()} })
    };
    AnyView::new(view! {
        column(class = "prefs", class:pref-saving = move || saving.get()) {
            if move || error.get().is_some() {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
            {content}
        }
    })
}

fn account_section(ctx: Ctx, dialog: RwSignal<Option<Dialog>, LocalStorage>) -> AnyView {
    let field = move |f: fn(&account::Account) -> String| {
        move || ctx.account.with(|a| a.as_ref().map(f).unwrap_or_default())
    };
    let logo_error = RwSignal::new_local(None::<String>);
    let edit = move |which: Dialog| {
        view! {
            control(
                class = "btn btn--small",
                tabindex = Focus::Sequential,
                a11y:role = Role::Button,
                on:click = move |_| dialog.set(Some(which)),
                a11y:label = "Edit"
            ) {
                Icon(icon = EDIT, size = IconSize::Sm)
                    text {"Edit"}
            }
        }
    };
    let remove_logo = move || {
        logo_error.set(None);
        fetch_then(ctx, account::delete_logo, move |result| {
            if let Load::Failed(e) = result {
                let _ = logo_error.try_set(Some(e));
            }
        });
    };
    let avatar = move || {
        let name = ctx.username.get().unwrap_or_default();
        let path = ctx.account.with(|a| a.as_ref().map(|a| a.logo_path()));
        view! { UserAvatar(name = name, path = path) }
    };

    AnyView::new(view! {
        column(class = "prefs") {
            text(class = "prefs__title", a11y:role = Role::Heading, a11y:level = 3usize) {"Profile"}
            column(class = "prefs__card") {
                {pref("Username", field(|a| a.username.clone()), edit(Dialog::Username))}
                row(class = "pref", a11y:role = Role::Group, a11y:label = "Avatar") {
                    {avatar}
                    column(class = "pref__text") {
                        text(class = "pref__label", a11y:hidden = true) {"Avatar"}
                        text(class = "pref__detail", a11y:role = Role::Label) {
                            {move || logo_error.get().unwrap_or_else(|| "Upload a new picture from the web app".into())}
                        }
                    }
                    row(class = "pref__controls") {
                        control(
                            class = "btn btn--small",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            on:click = move |_| remove_logo(),
                            a11y:label = "Remove avatar"
                        ) {
                            Icon(icon = DELETE, size = IconSize::Sm)
                    text {"Remove"}
                        }
                    }
                }
                {pref("Email", field(|a| a.email.clone()), edit(Dialog::Email))}
                {pref("Password",
                    move || if ctx.account.with(|a| a.as_ref().is_some_and(|a| a.has_password)) {
                        "Change your password".into()
                    } else {
                        "This account signs in through SSO. Set a password to also sign in with it.".into()
                    },
                    edit(Dialog::Password),
                )}
            }
            row(class = "prefs__extra") {
                control(
                    class = "btn",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| ctx.sign_out(),
                    a11y:label = "Sign out"
                ) {
                    vector(class = "icon icon--sm", prop:svg = ICON_LOGOUT)
                    text {"Sign out"}
                }
                control(
                    class = "btn btn--danger",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| dialog.set(Some(Dialog::Delete)),
                    a11y:label = "Delete your account"
                ) {
                    Icon(icon = DELETE, size = IconSize::Sm)
                    text {"Delete your account"}
                }
            }
        }
    })
}

#[component]
fn SessionsSection(dialog: RwSignal<Option<Dialog>, LocalStorage>) -> impl IntoView {
    let ctx = use_ctx();
    let sessions = RwSignal::new(Load::<Vec<Session>>::Loading);
    let error = RwSignal::new_local(None::<String>);
    let busy = RwSignal::new_local(false);
    let load = move || crate::state::fetch_into(ctx, sessions, account::sessions);
    load();
    let revoke = move |session: Session| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let id = session.id.clone();
        fetch_then(
            ctx,
            move |api| account::revoke_session(api, &id),
            move |result| {
                let _ = busy.try_set(false);
                match result {
                    // Revoking the current session signs this client out.
                    Load::Ready(()) if session.current => ctx.sign_out(),
                    Load::Ready(()) => load(),
                    Load::Failed(e) => {
                        let _ = error.try_set(Some(e));
                    }
                    Load::Loading => {}
                }
            },
        );
    };

    view! {
        column(class = "prefs") {
            text(class = "prefs__title", a11y:role = Role::Heading, a11y:level = 3usize) {"Sessions"}
            if move || error.get().is_some() {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
            column(class = "prefs__card") {
                {move || match sessions.get() {
                    Load::Ready(list) => AnyView::new(view! {
                        for session in move || list.clone(), key = |s: &Session| s.id.clone() {
                            {session_row(session, revoke, busy)}
                        }
                    }),
                    Load::Failed(e) => loading_or_error(Some(e), load),
                    Load::Loading => loading_or_error(None, load),
                }}
            }
            row(class = "prefs__extra") {
                control(
                    class = "btn",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| dialog.set(Some(Dialog::Device)),
                    a11y:label = "Login a TV"
                ) {
                    Icon(icon = SCREEN, size = IconSize::Sm)
                    text {"Login a TV"}
                }
            }
        }
    }
}

fn session_row(
    session: Session,
    revoke: impl Fn(Session) + Clone + 'static,
    busy: RwSignal<bool, LocalStorage>,
) -> AnyView {
    let device = session
        .device
        .clone()
        .unwrap_or_else(|| "Unknown device".into());
    let detail = if session.current {
        "Current session".to_owned()
    } else {
        format!(
            "Created {} · Last used {}",
            session
                .created_date
                .as_deref()
                .map(account::short_date)
                .unwrap_or_default(),
            session
                .last_used
                .as_deref()
                .map(account::short_date)
                .unwrap_or_default()
        )
    };
    AnyView::new(view! {
        row(class = "pref", a11y:role = Role::Group, a11y:label = device.clone()) {
            column(class = "pref__text") {
                text(class = "pref__label", a11y:hidden = true) {{device.clone()}}
                text(class = "pref__detail", a11y:role = Role::Label) {{detail}}
            }
            row(class = "pref__controls") {
                control(
                    class = "btn btn--small",
                    class:btn-disabled = move || busy.get(),
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| revoke(session.clone()),
                    a11y:label = format!("Revoke {device}"),
                    a11y:disabled = busy
                ) {
                    Icon(icon = CROSS, size = IconSize::Sm)
                    text {"Revoke"}
                }
            }
        }
    })
}

#[component]
fn OidcSection() -> impl IntoView {
    let ctx = use_ctx();
    let info = RwSignal::new(Load::<AuthInfo>::Loading);
    crate::state::fetch_into(ctx, info, account::auth_info);
    let error = RwSignal::new_local(None::<String>);
    let unlink = move |provider: String| {
        error.set(None);
        fetch_then(
            ctx,
            move |api| account::unlink_oidc(api, &provider),
            move |result| match result {
                Load::Ready(()) => ctx.refresh_account(),
                Load::Failed(e) => {
                    let _ = error.try_set(Some(e));
                }
                Load::Loading => {}
            },
        );
    };

    view! {
        {move || {
            let Load::Ready(info) = info.get() else { return AnyView::new(()) };
            if info.oidc.is_empty() {
                return AnyView::new(());
            }
            let rows: Vec<AnyView> = info
                .oidc
                .iter()
                .map(|(id, provider)| {
                    let id = StoredValue::new(id.clone());
                    let name = if provider.name.is_empty() { id.get_value() } else { provider.name.clone() };
                    let link = ctx.account.with_untracked(|a| {
                        a.as_ref().and_then(|a| a.oidc.get(&id.get_value()).cloned())
                    });
                    let detail = match &link {
                        Some(l) => format!("Connected as {}.", l.username.clone().unwrap_or_default()),
                        None => "Not connected. Link it from the web app.".into(),
                    };
                    let profile = StoredValue::new(link.as_ref().and_then(|l| l.profile_url.clone()));
                    let has_profile = profile.with_value(Option::is_some);
                    let connected = link.is_some();
                    let web = StoredValue::new(ctx.api().url("/settings"));
                    pref(name, move || detail.clone(), view! {
                        if move || has_profile {
                            control(
                                class = "btn btn--small",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Link,
                                on:click = move |_| profile.with_value(|p| open_url(p.as_deref().unwrap_or_default())),
                                a11y:label = "Open profile"
                            ) {
                                Icon(icon = OPEN_IN_NEW, size = IconSize::Sm)
                    text {"Open profile"}
                            }
                        }
                        if move || connected {
                            control(
                                class = "btn btn--small",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                on:click = move |_| unlink(id.get_value()),
                                a11y:label = "Unlink"
                            ) {
                                Icon(icon = LINK, size = IconSize::Sm)
                    text {"Unlink"}
                            }
                        } else {
                            control(
                                class = "btn btn--small",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Link,
                                on:click = move |_| web.with_value(|w| open_url(w)),
                                a11y:label = "Link in browser"
                            ) {
                                Icon(icon = OPEN_IN_NEW, size = IconSize::Sm)
                    text {"Link in browser"}
                            }
                        }
                    })
                })
                .collect();
            AnyView::new(view! {
                column(class = "prefs") {
                    text(class = "prefs__title", a11y:role = Role::Heading, a11y:level = 3usize) {"Linked accounts"}
                    if move || error.get().is_some() {
                        text(class = "error-text") {{move || error.get().unwrap_or_default()}}
                    }
                    column(class = "prefs__card") {{rows}}
                }
            })
        }}
    }
}

#[component]
fn ClientSettings() -> impl IntoView {
    let ctx = use_ctx();
    let path = super::theme::path();
    let detail = match &path {
        Some(path) => format!(
            "Colors reload automatically when you save {}.",
            path.display()
        ),
        None => "The configuration folder is unavailable.".into(),
    };
    let error = RwSignal::new_local(None::<String>);
    let typeface = RwSignal::new_local(super::fonts::saved().slug().to_owned());
    let typefaces = super::fonts::Typeface::ALL
        .map(|face| (face.slug().to_owned(), face.label().to_owned()))
        .to_vec();
    view! {
        column(class = "prefs") {
            {prefs("Appearance", view! {
                {pref("Typeface", || "The font of every screen. Changes apply at once".into(),
                    picker("Typeface", typefaces, typeface.into(), move |slug: String| {
                        if let Some(face) = super::fonts::Typeface::from_slug(&slug) {
                            super::fonts::choose(face);
                        }
                        typeface.set(slug);
                    }),
                )}
                {pref("Theme file", move || detail.clone(), path.map(|path| {
                    let folder = path.parent().expect("theme file has a parent directory").to_owned();
                    view! {
                        control(
                            class = "btn btn--small",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            on:click = move |_| {
                                let path = path.clone();
                                spawn_local(async move {
                                    let result = blocking(move || super::theme::create_if_missing(&path)
                                        .and_then(|()| open_with_system(&path))).await;
                                    error.set(result.err().map(|error| format!("Could not open theme file. {error}")));
                                });
                            },
                            a11y:label = "Open theme file"
                        ) {
                            Icon(icon = FILE, size = IconSize::Sm)
                            text {"Open theme file"}
                        }
                        control(
                            class = "btn btn--small",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            on:click = move |_| {
                                let folder = folder.clone();
                                spawn_local(async move {
                                    let result = blocking(move || std::fs::create_dir_all(&folder)
                                        .and_then(|()| open_with_system(&folder))).await;
                                    error.set(result.err().map(|error| format!("Could not open configuration folder. {error}")));
                                });
                            },
                            a11y:label = "Open folder"
                        ) {
                            Icon(icon = FOLDER_OPEN, size = IconSize::Sm)
                            text {"Open folder"}
                        }
                    }
                }))}
            })}
            if move || error.get().is_some() {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
            {local_playback_section()}
            {shortcuts_section(ctx)}
            {general_section()}
        }
    }
}

/// How text subtitles look on this device, with a line drawn in that style that drags to set
/// the position. The player's Style panel changes the same setting.
fn subtitle_style_section() -> AnyView {
    use crate::ui::subtitle_editor::{Debounce, editor, preview};
    let look = RwSignal::new_local(Config::load().subtitles);
    let error = RwSignal::new_local(None::<String>);
    let settle = Debounce::new();
    let set = move |next: crate::subtitle_style::SubtitleLook| {
        look.set(next);
        settle.run(300, move || {
            let saved = Config::update(|config| config.subtitles = look.get_untracked());
            let _ = error.try_set(saved.err().map(|e| format!("Could not save the subtitle style. {e}")));
        });
    };
    let shown = Signal::derive_local(move || look.get());
    prefs(
        "Subtitle style",
        view! {
            {preview(shown, set)}
            column(class = "pref-editor") {
                {editor(shown, set, RwSignal::new(false))}
            }
            row(class = "pref-editor__foot") {
                text(class = "prefs__note") {"Applies to plain text subtitles such as SRT. ASS subtitles and picture subtitles keep their own style."}
                spacer()
                control(
                    class = "panel__reset",
                    class:panel__reset-hidden = move || look.with(|l| *l == crate::subtitle_style::SubtitleLook::default()),
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = "Reset subtitle style",
                    on:click = move |_| set(crate::subtitle_style::SubtitleLook::default())
                ) {
                    text {"Reset"}
                }
            }
            if move || error.with(Option::is_some) {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
        },
    )
}

fn local_playback_section() -> AnyView {
    let config = Config::load();
    let playback = RwSignal::new_local(
        match config.playback_mode {
            PlaybackMode::Auto => "auto",
            PlaybackMode::Hls => "hls",
        }
        .to_owned(),
    );
    let output = RwSignal::new_local(
        match config.video_output {
            VideoOutput::Auto => "auto",
            VideoOutput::Rgba => "rgba",
        }
        .to_owned(),
    );
    let error = RwSignal::new_local(None::<String>);
    // Saves a choice, then shows it picked.
    let save = move |shown: RwSignal<String, LocalStorage>, choice: String, change: &dyn Fn(&mut Config)| {
        match Config::update(change) {
            Ok(()) => {
                error.set(None);
                shown.set(choice);
            }
            Err(e) => error.set(Some(format!("Could not save playback settings. {e}"))),
        }
    };

    prefs(
        "Playback on this device",
        view! {
            {pref("Playback mode",
                || "Automatic tries direct play before HLS".into(),
                picker("Playback mode", pairs(&[("auto", "Automatic"), ("hls", "Always use HLS")]),
                    playback.into(), move |choice: String| {
                        let mode = match choice.as_str() {
                            "auto" => PlaybackMode::Auto,
                            "hls" => PlaybackMode::Hls,
                            _ => return,
                        };
                        save(playback, choice, &|config| config.playback_mode = mode);
                    },
                ),
            )}
            {pref("Video output",
                || "Use RGBA upload if GPU sharing causes playback problems".into(),
                picker("Video output", pairs(&[("auto", "Automatic"), ("rgba", "RGBA upload")]),
                    output.into(), move |choice: String| {
                        let mode = match choice.as_str() {
                            "auto" => VideoOutput::Auto,
                            "rgba" => VideoOutput::Rgba,
                            _ => return,
                        };
                        save(output, choice, &|config| config.video_output = mode);
                    },
                ),
            )}
            if move || error.with(Option::is_some) {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
            text(class = "prefs__note") {"Restart Vyoo to apply playback changes."}
        },
    )
}

fn shortcuts_section(ctx: Ctx) -> AnyView {
    use crate::shortcuts::{Action, KeyChord, Scope, Shortcuts};
    use zgui::reactive::RenderEffect;

    let recording = RwSignal::new_local(None::<(Action, Option<usize>)>);
    let notice = RwSignal::new_local(None::<(Scope, String)>);
    let error = RwSignal::new_local(None::<String>);
    let anchor = NodeRef::new();

    let persist = move |next: Shortcuts| {
        ctx.shortcuts.set(next.clone());
        let saved = Config::update(|config| config.shortcuts = next);
        error.set(saved.err().map(|e| format!("Could not save shortcuts. {e}")));
    };

    let capture = RenderEffect::new(
        move |previous: Option<Option<(ListenerGuard, ListenerGuard)>>| {
            drop(previous);
            let active = recording.get();
            ctx.capturing_shortcut.set(active.is_some());
            let (action, slot) = active?;
            let root = anchor.window_root()?;
            let on_key = root.listen(events::KEY_DOWN, ListenerOptions::CAPTURE, move |ev| {
                ev.prevent_default();
                ev.stop_propagation();
                if ev.key == Key::Named(NamedKey::Escape) && ev.modifiers.held().is_empty() {
                    recording.set(None);
                    return;
                }
                let Some(chord) = KeyChord::from_event(&ev.key, ev.modifiers) else {
                    return;
                };
                let mut next = ctx.shortcuts.get_untracked();
                let displaced = next.set_binding(action, slot, chord.clone());
                notice.set(displaced.map(|other| {
                    (
                        action.scope(),
                        format!("Moved {} from {}.", chord.display_label(), other.label()),
                    )
                }));
                persist(next);
                recording.set(None);
            })?;
            let on_pointer = root.listen(
                events::POINTER_DOWN,
                ListenerOptions::CAPTURE,
                move |ev| {
                    if !anchor.contains(ev.target) {
                        recording.set(None);
                    }
                },
            )?;
            Some((on_key, on_pointer))
        },
    );
    on_cleanup_local(move || {
        drop(capture);
        ctx.capturing_shortcut.set(false);
    });

    let shortcut_row = move |action: Action| -> AnyView {
        let is_adding = move || recording.get() == Some((action, None));
        let changed = move || !ctx.shortcuts.with(|s| s.is_action_default(action));
        AnyView::new(view! {
            row(class = "shortcut") {
                text(class = "shortcut__what") {{action.label()}}
                row(class = "shortcut__bindings") {
                    for entry in move || ctx.shortcuts.with(|s| {
                        s.bindings(action).iter().cloned().enumerate().collect::<Vec<_>>()
                    }), key = |(i, c): &(usize, KeyChord)| (*i, c.to_config_string()) {
                        {{
                            let idx = entry.0;
                            let label = entry.1.display_label();
                            let is_recording = move || recording.get() == Some((action, Some(idx)));
                            let key_text = {
                                let label = label.clone();
                                move || if is_recording() { "Press a key…".to_owned() } else { label.clone() }
                            };
                            let rebind_a11y = format!("Rebind {} ({label})", action.label());
                            let remove_a11y = format!("Remove {label} from {}", action.label());
                            view! {
                                row(class = "keycap", class:keycap-recording = is_recording) {
                                    control(
                                        class = "keycap__key",
                                        tabindex = Focus::Sequential,
                                        a11y:role = Role::Button,
                                        a11y:label = rebind_a11y,
                                        on:click = move |_| {
                                            notice.set(None);
                                            if recording.get_untracked() == Some((action, Some(idx))) {
                                                recording.set(None);
                                            } else {
                                                recording.set(Some((action, Some(idx))));
                                            }
                                        }
                                    ) {
                                        text {{key_text}}
                                    }
                                    control(
                                        class = "keycap__del",
                                        tabindex = Focus::Sequential,
                                        a11y:role = Role::Button,
                                        a11y:label = remove_a11y,
                                        on:click = move |_| {
                                            recording.set(None);
                                            notice.set(None);
                                            let mut next = ctx.shortcuts.get_untracked();
                                            next.remove_binding(action, idx);
                                            persist(next);
                                        }
                                    ) {
                                        text {"×"}
                                    }
                                }
                            }
                        }}
                    }
                    control(
                        class = "keycap-add",
                        class:keycap-recording = is_adding,
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = format!("Add shortcut for {}", action.label()),
                        on:click = move |_| {
                            notice.set(None);
                            if recording.get_untracked() == Some((action, None)) {
                                recording.set(None);
                            } else {
                                recording.set(Some((action, None)));
                            }
                        }
                    ) {
                        text {{move || {
                            if is_adding() {
                                "Press a key…"
                            } else if ctx.shortcuts.with(|s| s.bindings(action).is_empty()) {
                                "+ Bind"
                            } else {
                                "+"
                            }
                        }}}
                    }
                    Show(when = changed) {
                        control(
                            class = "shortcut__reset",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            a11y:label = format!("Reset {} to default", action.label()),
                            on:click = move |_| {
                                recording.set(None);
                                notice.set(None);
                                let mut next = ctx.shortcuts.get_untracked();
                                next.reset_action(action);
                                persist(next);
                            }
                        ) {
                            text {"Reset"}
                        }
                    }
                }
            }
        })
    };

    AnyView::new(view! {
        column(class = "shortcut__group", node_ref = anchor) {
            {prefs(
                "Player shortcuts",
                view! {
                    for action in move || Action::PLAYER.to_vec(), key = |a: &Action| *a {
                        {shortcut_row(action)}
                    }
                    if move || notice.with(|n| matches!(n, Some((Scope::Player, _)))) {
                        text(class = "shortcut__notice") {{move || notice.with(|n| match n {
                            Some((Scope::Player, msg)) => msg.clone(),
                            _ => String::new(),
                        })}}
                    }
                },
            )}
            {prefs(
                "Navigation shortcuts",
                view! {
                    for action in move || Action::BROWSING.to_vec(), key = |a: &Action| *a {
                        {shortcut_row(action)}
                    }
                    for item in move || crate::ui::keys::BUILTIN_SHORTCUTS.to_vec(), key = |s: &(&str, &str)| s.0 {
                        row(class = "shortcut") {
                            text(class = "shortcut__what") {{item.1}}
                            text(class = "menu-item__meta") {{item.0}}
                        }
                    }
                    if move || notice.with(|n| matches!(n, Some((Scope::Browsing, _)))) {
                        text(class = "shortcut__notice") {{move || notice.with(|n| match n {
                            Some((Scope::Browsing, msg)) => msg.clone(),
                            _ => String::new(),
                        })}}
                    }
                    if move || error.with(Option::is_some) {
                        text(class = "error-text") {{move || error.get().unwrap_or_default()}}
                    }
                    row(class = "shortcut__foot") {
                        text(class = "prefs__note") {"Click a key to rebind, + to add another, or Esc to cancel. Saved under [shortcuts] in config.toml."}
                        spacer()
                        if move || !ctx.shortcuts.with(Shortcuts::is_default) {
                            control(
                                class = "shortcut__reset",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                a11y:label = "Reset all shortcuts to defaults",
                                on:click = move |_| {
                                    recording.set(None);
                                    notice.set(None);
                                    let mut next = ctx.shortcuts.get_untracked();
                                    next.reset_all();
                                    persist(next);
                                }
                            ) {
                                text {"Reset all"}
                            }
                        }
                    }
                },
            )}
        }
    })
}

fn general_section() -> AnyView {
    prefs(
        "About",
        view! {
            {pref("GitHub",
                || "Browse the code of Vyoo".into(),
                view! {
                    control(
                        class = "btn btn--small",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Link,
                        on:click = move |_| open_url("https://github.com/valonsodev/vyoo-desktop"),
                        a11y:label = "Open"
                    ) {
                        Icon(icon = OPEN_IN_NEW, size = IconSize::Sm)
                        text {"Open"}
                    }
                },
            )}
        },
    )
}

// --- dialogs ----------------------------------------------------------------------------------

fn dialog_view(ctx: Ctx, dialog: RwSignal<Option<Dialog>, LocalStorage>, which: Dialog) -> AnyView {
    let close = move || dialog.set(None);
    let busy = RwSignal::new_local(false);
    let error = RwSignal::new_local(None::<String>);
    let first = RwSignal::new_local(
        match which {
            Dialog::Username => ctx
                .account
                .with_untracked(|a| a.as_ref().map(|a| a.username.clone())),
            Dialog::Email => ctx
                .account
                .with_untracked(|a| a.as_ref().map(|a| a.email.clone())),
            _ => None,
        }
        .unwrap_or_default(),
    );
    let second = RwSignal::new_local(String::new());
    let has_password = ctx
        .account
        .with_untracked(|a| a.as_ref().is_some_and(|a| a.has_password));

    let submit = move || {
        if busy.get_untracked() {
            return;
        }
        let a = first.get_untracked();
        let b = second.get_untracked();
        if which == Dialog::Device && a.len() != 9 {
            error.set(Some("Enter the 8 letters shown on the other device".into()));
            return;
        }
        busy.set(true);
        error.set(None);
        let done = move |result: Load<Option<account::Account>>| {
            let _ = busy.try_set(false);
            match result {
                Load::Ready(account) => {
                    if let Some(account) = account {
                        ctx.set_account(account);
                    }
                    if which == Dialog::Delete {
                        ctx.sign_out();
                    } else {
                        dialog.set(None);
                    }
                }
                Load::Failed(e) => {
                    let _ = error.try_set(Some(e));
                }
                Load::Loading => {}
            }
        };
        match which {
            Dialog::Username => fetch_then(
                ctx,
                move |api| account::edit_me(api, json!({ "username": a.trim() })).map(Some),
                done,
            ),
            Dialog::Email => fetch_then(
                ctx,
                move |api| account::edit_me(api, json!({ "email": a.trim() })).map(Some),
                done,
            ),
            Dialog::Password => fetch_then(
                ctx,
                move |api| {
                    let old = has_password.then_some(a);
                    account::change_password(api, old, b)?;
                    account::me(api).map(Some)
                },
                done,
            ),
            Dialog::Delete => {
                fetch_then(ctx, move |api| account::delete_me(api).map(|()| None), done)
            }
            Dialog::Device => fetch_then(
                ctx,
                move |api| match account::approve_device(api, &a) {
                    Ok(_) => Ok(None),
                    Err(e)
                        if e.downcast_ref::<crate::api::ApiError>()
                            .is_some_and(|e| e.status == 404) =>
                    {
                        Err(anyhow::anyhow!("Invalid or expired code."))
                    }
                    Err(e) => Err(e),
                },
                done,
            ),
        }
    };

    let (title, action) = match which {
        Dialog::Username => ("Username", "Save"),
        Dialog::Email => ("Email", "Save"),
        Dialog::Password => ("Password", "Save"),
        Dialog::Delete => ("Delete your account", "Delete"),
        Dialog::Device => ("Login a TV", "Login"),
    };
    let first_ref = NodeRef::new();

    let fields = match which {
        Dialog::Username | Dialog::Email => AnyView::new(view! {
            Input(node_ref = first_ref, class = "field-input", value = first, label = title)
        }),
        Dialog::Password => AnyView::new(view! {
            column(class = "login__field") {
                if move || has_password {
                    Input(class = "field-input", value = first, label = "Old password", placeholder = "Old password", secure = true)
                }
                Input(class = "field-input", value = second, label = "New password", placeholder = "New password", secure = true)
            }
        }),
        Dialog::Delete => AnyView::new(view! {
            text(class = "muted") {"This deletes your account, your watch history and your sessions. It can't be undone."}
        }),
        Dialog::Device => AnyView::new(view! {
            column(class = "login__field") {
                text(class = "muted") {"Enter the code shown on your TV or other device to sign it into your account."}
                Input(
                    node_ref = first_ref,
                    class = "field-input code-input",
                    value = Binding::controlled(
                        Signal::derive_local(move || first.get()),
                        move |text: String| first.set(account::format_device_code(&text))
                    ),
                    label = "Device code",
                    placeholder = "XXXX-XXXX"
                )
            }
        }),
    };
    first_ref.focus();
    crate::ui::widgets::caret_at_end(first_ref);

    modal(
        title,
        false,
        close,
        view! {
            column(
                class = "login__step",
                on:key_down = move |ev| {
                    if ev.key == Key::Named(NamedKey::Enter) && which != Dialog::Delete {
                        ev.prevent_default();
                        submit();
                    }
                }
            ) {
                {fields}
                if move || error.get().is_some() {
                    text(class = "error-text") {{move || error.get().unwrap_or_default()}}
                }
                row(class = "modal__actions") {
                    control(
                        class = "btn",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| close(),
                        a11y:label = "Cancel"
                    ) {
                        text {"Cancel"}
                    }
                    control(
                        class = if which == Dialog::Delete { "btn btn--danger" } else { "btn btn--primary" },
                        class:btn-busy = move || busy.get(),
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| submit(),
                        a11y:label = action
                    ) {
                        text {{action}}
                    }
                }
            }
        },
    )
}
