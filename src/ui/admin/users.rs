//! Every account on the server, with verification, permissions and deletion.

use crate::account::{self, Account, AuthInfo, perm};
use crate::admin;
use crate::state::{Load, Route, fetch, fetch_then, use_ctx};
use crate::ui::icons::{DELETE, SHIELD};
use crate::ui::parts::*;
use std::collections::HashSet;
use zgui::prelude::*;
use zgui::reactive::LocalStorage;
use zgui::reactive::UnsyncCallback;
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;
use zgui_ui_icons::set::{mark::CHECK, ui::ELLIPSIS};

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Verify,
    Admin,
    Delete,
}

#[component]
pub fn Users() -> impl IntoView {
    let ctx = use_ctx();
    let users = RwSignal::new(Vec::<Account>::new());
    let next = RwSignal::new(None::<String>);
    let status = RwSignal::new(Load::<()>::Loading);
    let error = RwSignal::new_local(None::<String>);
    let confirm = RwSignal::new_local(None::<Account>);
    let info = fetch(ctx, account::auth_info);

    let load = move |url: Option<String>| {
        if url.is_none() {
            status.set(Load::Loading);
        }
        let first = url.is_none();
        fetch_then(
            ctx,
            move |api| admin::users(api, url.as_deref()),
            move |result| match result {
                Load::Ready(page) => {
                    // Some servers answer the first page again for `next`: stop on repeats.
                    let mut fresh = false;
                    users.update(|list| {
                        if first {
                            list.clear();
                        }
                        let seen: HashSet<String> = list.iter().map(|u| u.id.clone()).collect();
                        for user in page.items {
                            if !seen.contains(&user.id) {
                                fresh = true;
                                list.push(user);
                            }
                        }
                    });
                    next.set(page.next.filter(|_| fresh));
                    status.set(Load::Ready(()));
                }
                Load::Failed(e) => status.set(Load::Failed(e)),
                Load::Loading => {}
            },
        );
    };
    load(None);

    let act = move |user: Account, action: Action| {
        error.set(None);
        let id = user.id.clone();
        fetch_then(
            ctx,
            move |api| match action {
                Action::Verify => admin::verify_user(api, &id).map(Some),
                Action::Admin => admin::grant_all_permissions(api, &id).map(Some),
                Action::Delete => admin::delete_user(api, &id).map(|()| None),
            },
            move |result: Load<Option<Account>>| match result {
                Load::Ready(Some(updated)) => users.update(|list| {
                    if let Some(u) = list.iter_mut().find(|u| u.id == updated.id) {
                        *u = updated;
                    }
                }),
                Load::Ready(None) => users.update(|list| list.retain(|u| u.id != user.id)),
                Load::Failed(e) => {
                    let _ = error.try_set(Some(e));
                }
                Load::Loading => {}
            },
        );
    };

    view! {
        column(class = "page page--wide") {
            if move || error.get().is_some() {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
            {move || match status.get() {
                Load::Failed(e) => loading_or_error(Some(e), move || load(None)),
                Load::Loading => loading_or_error(None, move || load(None)),
                Load::Ready(()) => AnyView::new(view! {
                    column(class = "table users-table") {
                        row(class = "table__head") {
                            text(class = "table__heading col-main") {"Username"}
                            text(class = "table__heading col-date") {"Last seen"}
                            text(class = "table__heading col-tag col-sso") {"SSO"}
                            text(class = "table__heading col-tag") {"Role"}
                            box(class = "table-action-slot")
                        }
                        for user in move || users.get(), key = |u: &Account| (u.id.clone(), u.claims.len(), u.verified(), u.is_admin()) {
                            {user_row(user, info, act, confirm)}
                        }
                    }
                    if move || next.get().is_some() {
                        row(class = "more") {
                            control(
                                class = "btn",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                on:click = move |_| load(next.get_untracked()),
                                a11y:label = "Load more"
                            ) {
                                text {"Load more"}
                            }
                        }
                    }
                }),
            }}
        }
        {move || match confirm.get() {
            None => AnyView::new(()),
            Some(user) => {
                let close = move || confirm.set(None);
                let name = user.username.clone();
                modal("Delete user", false, close, view! {
                    text(class = "muted") {{format!("Delete {name}, their history and their sessions? This can't be undone.")}}
                    row(class = "modal__actions") {
                        control(class = "btn", tabindex = Focus::Sequential, on:click = move |_| close(), a11y:role = Role::Button, a11y:label = "Cancel") {
                            text {"Cancel"}
                        }
                        control(
                            class = "btn btn--danger",
                            tabindex = Focus::Sequential,
                            on:click = move |_| {
                                confirm.set(None);
                                act(user.clone(), Action::Delete);
                            },
                            a11y:role = Role::Button,
                            a11y:label = "Delete"
                        ) {
                            Icon(icon = DELETE, size = IconSize::Sm)
                            text {"Delete"}
                        }
                    }
                })
            }
        }}
    }
}

fn user_row(
    user: Account,
    info: RwSignal<Load<AuthInfo>>,
    act: impl Fn(Account, Action) + Copy + 'static,
    confirm: RwSignal<Option<Account>, LocalStorage>,
) -> AnyView {
    let ctx = use_ctx();
    let profile = Route::Profile {
        user: user.username.clone(),
    };
    let last_seen = user
        .last_seen
        .as_deref()
        .map(account::short_date)
        .unwrap_or_default();
    let providers: Vec<String> = user.oidc.keys().cloned().collect();
    let sso = move || {
        if providers.is_empty() {
            return "-".to_owned();
        }
        info.with(|i| {
            providers
                .iter()
                .map(|p| {
                    i.ready()
                        .and_then(|i| i.oidc.get(p))
                        .map(|o| o.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| p.clone())
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
    };
    let (role, role_class) = if user.is_admin() {
        ("Admin", "tag tag--accent")
    } else if user.verified() {
        ("User", "tag tag--success")
    } else {
        ("Unverified", "tag tag--error")
    };
    let is_self = ctx
        .account
        .with_untracked(|a| a.as_ref().is_some_and(|a| a.id == user.id));
    let can_write = Memo::new(move |_| ctx.can(perm::USERS_WRITE));
    let can_delete = Memo::new(move |_| ctx.can(perm::USERS_DELETE) && !is_self);
    let unverified = !user.verified();
    let not_admin = !user.is_admin();
    let path = user.logo_path();
    let name = user.username.clone();
    let stored = zgui::reactive::StoredValue::new(user);

    AnyView::new(view! {
        row(class = "table__row") {
            control(
                class = "table__row-link row-meta col-main",
                tabindex = Focus::Sequential,
                a11y:role = Role::Link,
                a11y:label = name.clone(),
                on:click = move |_| ctx.go(profile.clone())
            ) {
                UserAvatar(name = name.clone(), path = path)
                text(class = "row-title") {{name.clone()}}
            }
            text(class = "col-date") {{last_seen}}
            text(class = "col-tag row-detail col-sso") {{sso}}
            row(class = "col-tag") {
                text(class = role_class) {{role}}
            }
            row(class = "col-actions table-action-slot") {
                if move || (can_write.get() && (unverified || not_admin)) || can_delete.get() {
                    DropdownMenu {
                        DropdownMenuTrigger(
                            variant = ButtonVariant::Ghost, size = ButtonSize::IconSm,
                            a11y:label = format!("Actions for {}", stored.with_value(|user| user.username.clone()))
                        ) {
                            Icon(icon = ELLIPSIS, size = IconSize::Sm)
                        }
                        DropdownMenuContent {
                            if move || can_write.get() && unverified {
                                MenuItem(on_select = UnsyncCallback::new(move |()| act(stored.get_value(), Action::Verify))) {
                                    Icon(icon = CHECK, size = IconSize::Sm)
                                    "Verify"
                                }
                            }
                            if move || can_write.get() && not_admin {
                                MenuItem(on_select = UnsyncCallback::new(move |()| act(stored.get_value(), Action::Admin))) {
                                    Icon(icon = SHIELD, size = IconSize::Sm)
                                    "Make admin"
                                }
                            }
                            if move || can_delete.get() {
                                MenuItem(destructive = true, on_select = UnsyncCallback::new(move |()| confirm.set(Some(stored.get_value())))) {
                                    Icon(icon = DELETE, size = IconSize::Sm)
                                    "Delete user"
                                }
                            }
                        }
                    }
                }
            }
        }
    })
}
