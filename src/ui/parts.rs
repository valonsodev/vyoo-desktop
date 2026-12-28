//! Pieces shared by the account, profile and admin pages: avatars, dialogs, option pickers and
//! the permission gate.

use crate::state::{Ctx, Section, use_ctx};
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, StoredValue, UnsyncCallback};
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;

/// A round profile picture over the name's first letter, which shows when there is no picture.
#[component]
pub fn UserAvatar(
    #[prop(into)] name: String,
    /// Path of the picture on the server, such as `/auth/users/ID/logo`.
    #[prop(optional)]
    path: Option<String>,
    #[prop(optional)] large: bool,
) -> impl IntoView {
    let ctx = use_ctx();
    let initial = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let src = path.map(|p| ctx.api.with_value(|a| a.url(&p)));
    let has_src = src.is_some();
    view! {
        box(class = if large { "avatar avatar--lg" } else { "avatar" }) {
            text(class = "avatar__initial") {{initial}}
            if move || has_src {
                image(class = "avatar__img", src = src.clone())
            }
        }
    }
}

/// A centered dialog over the page. Clicking outside it or pressing Escape calls `close`.
pub fn modal(
    title: impl Into<String>,
    wide: bool,
    close: impl Fn() + Clone + 'static,
    body: impl IntoView + 'static,
) -> AnyView {
    let title = title.into();
    let card = NodeRef::new();
    let on_layer = close.clone();
    AnyView::new(view! {
        box(
            class = "modal-layer",
            on:click = move |ev| {
                if !card.contains(ev.target) {
                    on_layer();
                }
            },
            on:key_down = move |ev| {
                if ev.key == Key::Named(NamedKey::Escape) {
                    ev.prevent_default();
                    close();
                }
                // The window's shortcuts (Back, arrow focus moves) stay out of an open dialog.
                ev.stop_propagation();
            }
        ) {
            column(
                class = if wide { "modal modal--wide" } else { "modal" },
                node_ref = card,
                a11y:role = Role::Dialog,
                a11y:label = title.clone()
            ) {
                text(class = "modal__title") {{title.clone()}}
                {body}
            }
        }
    })
}

/// A button that shows the current choice and opens a list of `options` (value, label).
pub fn picker(
    label: &'static str,
    options: Vec<(String, String)>,
    current: Signal<String, LocalStorage>,
    pick: impl Fn(String) + Clone + 'static,
) -> AnyView {
    let options = StoredValue::new_local(options);
    AnyView::new(view! {
        Select(value = Binding::controlled(current, pick)) {
            SelectTrigger(class = "pref-picker", label = label) { SelectValue() }
            SelectContent(class = "pref-picker__menu") {
                for option in move || options.get_value(), key = |option: &(String, String)| option.0.clone() {
                    SelectItem(value = option.0) {{option.1}}
                }
            }
        }
    })
}

/// Shows `page` only when the session may see it, as the web app's `NeedPermission` does:
/// with `permission`, the account must hold it; without, any account (not a guest) will do.
pub fn gated(
    ctx: Ctx,
    permission: Option<&'static str>,
    page: impl Fn() -> AnyView + 'static,
) -> AnyView {
    AnyView::new(move || {
        if ctx.account_pending() {
            return AnyView::new(view! { row(class = "empty") { box(class = "spinner") } });
        }
        let allowed = match permission {
            Some(p) => ctx.can(p),
            None => ctx.has_account(),
        };
        if allowed {
            return page();
        }
        let guest = !ctx.has_account();
        let message = if guest {
            "You need to sign in to an account to see this page.".to_owned()
        } else {
            format!(
                "Your account does not have the permission to see this page ({}).",
                permission.unwrap_or("account")
            )
        };
        AnyView::new(view! {
            column(class = "gate") {
                text(class = "gate__text") {{message}}
                if move || guest {
                    control(
                        class = "btn btn--primary",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| ctx.sign_out(),
                        a11y:label = "Sign in"
                    ) {
                        text {"Sign in"}
                    }
                } else {
                    control(
                        class = "btn",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| ctx.open_section(Section::Home),
                        a11y:label = "Go home"
                    ) {
                        text {"Go home"}
                    }
                }
            }
        })
    })
}

/// The spinner, error or nothing a loading list shows in place of its rows.
pub fn loading_or_error(error: Option<String>, retry: impl Fn() + 'static) -> AnyView {
    match error {
        Some(e) => AnyView::new(view! {
            column(class = "empty") {
                text(class = "empty__title") {"Could not load this page"}
                text(class = "empty__detail") {{e.clone()}}
                text(class = "empty__detail") {{error_hint(&e)}}
                control(class = "btn btn--primary", tabindex = Focus::Sequential, on:click = move |_| retry(), a11y:role = Role::Button, a11y:label = "Try again") {
                    text {"Try again"}
                }
            }
        }),
        None => AnyView::new(view! { row(class = "empty") { box(class = "spinner") } }),
    }
}

/// What a page shows when it could not load: what failed, what may help, and the ways on. Back
/// shows when there is somewhere to go back to; Try again when `retry` is given.
pub fn page_error(title: &'static str, error: String, retry: Option<UnsyncCallback<()>>) -> AnyView {
    let ctx = use_ctx();
    let can_back = ctx.can_go_back();
    let hint = error_hint(&error);
    let has_hint = !hint.is_empty();
    // Trying again cannot find what the server says is gone.
    let has_retry = retry.is_some() && !error.ends_with("(404)");
    AnyView::new(view! {
        column(class = "empty", a11y:role = Role::Alert) {
            text(class = "empty__title") {{title}}
            text(class = "empty__detail") {{error}}
            if move || has_hint {
                text(class = "empty__detail") {{hint}}
            }
            row(class = "empty__actions") {
                if move || has_retry {
                    control(
                        class = "btn btn--primary",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = "Try again",
                        on:click = move |_| if let Some(retry) = retry { retry.run(()) }
                    ) {
                        text {"Try again"}
                    }
                }
                if move || can_back {
                    control(
                        class = "btn",
                        class:empty-lead = move || !has_retry,
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = "Go back",
                        on:click = move |_| ctx.back()
                    ) {
                        text {"Go back"}
                    }
                }
            }
        }
    })
}

/// A next step for the errors people can act on.
fn error_hint(error: &str) -> &'static str {
    if error.ends_with("(404)") {
        "It may have been removed or renamed on the server."
    } else if error.ends_with("(401)") || error.ends_with("(403)") {
        "Your account may not be allowed to see this. Sign in again or ask the server's admin."
    } else if error.contains("could not reach the server") {
        "Check that the server is running and that this computer is online."
    } else {
        ""
    }
}

/// Opens `url` in the system browser.
pub fn open_url(url: &str) {
    let url = url.to_owned();
    zgui::reactive::spawn_detached(async move {
        zgui::reactive::blocking(move || {
            if let Err(error) = open_with_system(&url) {
                log::warn!("could not open {url}: {error}");
            }
        })
        .await;
    });
}

pub fn open_with_system(target: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    open::that_detached(target)
}
