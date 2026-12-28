//! API keys: the ones made here, and the ones the server's environment defines.

use crate::account::{self, perm};
use crate::admin::{self, ApiKey};
use crate::state::{Load, fetch, fetch_into, fetch_then, use_ctx};
use crate::ui::icons::{COPY, DELETE, KEY};
use crate::ui::parts::*;
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, StoredValue};
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;
use zgui_ui_icons::set::{
    chevron::CHEVRON_RIGHT,
    mark::{CHECK, PLUS},
};

/// Which key the editor shows: a new one, or one from the list.
#[derive(Clone, PartialEq)]
enum Editing {
    New,
    Key(ApiKey),
}

#[component]
pub fn ApiKeys() -> impl IntoView {
    let ctx = use_ctx();
    let keys = fetch(ctx, admin::api_keys);
    let load = move || fetch_into(ctx, keys, admin::api_keys);
    let editing = RwSignal::new_local(None::<Editing>);
    let can_write = Memo::new(move |_| ctx.can(perm::APIKEYS_WRITE));

    view! {
        column(class = "page page--wide") {
            row(class = "toolbar") {
                text(class = "muted") {"Keys let other services use this server."}
                spacer()
                if move || can_write.get() {
                    control(
                        class = "btn btn--primary",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| editing.set(Some(Editing::New)),
                        a11y:label = "Create API key"
                    ) {
                        Icon(icon = PLUS, size = IconSize::Sm)
                        text {"Create API key"}
                    }
                }
            }
            {move || match keys.get() {
                Load::Loading => loading_or_error(None, load),
                Load::Failed(e) => loading_or_error(Some(e), load),
                Load::Ready(list) if list.is_empty() => AnyView::new(view! {
                    column(class = "empty") { text(class = "empty__title") {"No API key yet."} }
                }),
                Load::Ready(list) => AnyView::new(view! {
                    column(class = "table keys-table") {
                        row(class = "table__head") {
                            box(class = "icon icon--sm")
                            text(class = "table__heading col-main") {"Name"}
                            text(class = "table__heading col-date") {"Created"}
                            text(class = "table__heading col-date") {"Last used"}
                            text(class = "table__heading col-tag") {"Kind"}
                            box(class = "table-action-slot")
                        }
                        for key in move || list.clone(), key = |k: &ApiKey| k.id.clone() {
                            {key_row(key, editing)}
                        }
                    }
                }),
            }}
        }
        {move || match editing.get() {
            None => AnyView::new(()),
            Some(which) => editor(which, can_write.get_untracked(), editing, keys),
        }}
    }
}

fn dates(key: &ApiKey) -> (String, String) {
    if key.is_stored() {
        let d = |v: &Option<String>| v.as_deref().map(account::short_date).unwrap_or_default();
        (d(&key.create_at), d(&key.last_used))
    } else {
        ("-".into(), "-".into())
    }
}

fn key_row(key: ApiKey, editing: RwSignal<Option<Editing>, LocalStorage>) -> AnyView {
    let (created, used) = dates(&key);
    let permissions = key.permissions().join(", ");
    let kind = match key.kind.as_str() {
        "env" => "ENV",
        "lazy" => "LAZY",
        _ => "",
    };
    let name = key.name.clone();
    let stored = StoredValue::new(key);
    AnyView::new(view! {
        control(
            class = "table__row table__row-link",
            tabindex = Focus::Sequential,
            a11y:role = Role::Button,
            a11y:label = name.clone(),
            on:click = move |_| editing.set(Some(Editing::Key(stored.get_value())))
        ) {
            Icon(icon = KEY, size = IconSize::Sm, class = "row-symbol")
            column(class = "col-main") {
                text(class = "row-title") {{name.clone()}}
                text(class = "row-detail") {{if permissions.is_empty() { "-".to_owned() } else { permissions.clone() }}}
            }
            text(class = "col-date") {{created}}
            text(class = "col-date") {{used}}
            row(class = "col-tag") {
                if move || !kind.is_empty() {
                    text(class = "tag") {{kind}}
                }
            }
            row(class = "col-actions table-action-slot") {
                Icon(icon = CHEVRON_RIGHT, size = IconSize::Sm, class = "row-symbol")
            }
        }
    })
}

fn editor(
    which: Editing,
    can_write: bool,
    editing: RwSignal<Option<Editing>, LocalStorage>,
    keys: RwSignal<Load<Vec<ApiKey>>>,
) -> AnyView {
    let ctx = use_ctx();
    let reload = move || fetch_into(ctx, keys, admin::api_keys);
    let key = match &which {
        Editing::Key(k) => Some(k.clone()),
        Editing::New => None,
    };
    let read_only = !can_write || key.as_ref().is_some_and(ApiKey::read_only);
    let name = RwSignal::new_local(key.as_ref().map(|k| k.name.clone()).unwrap_or_default());
    let selected = RwSignal::new_local(
        key.as_ref()
            .map(ApiKey::permissions)
            .unwrap_or_else(|| vec![perm::CORE_READ.to_owned()]),
    );
    let token = RwSignal::new_local(None::<String>);
    let busy = RwSignal::new_local(false);
    let error = RwSignal::new_local(None::<String>);
    let close = move || editing.set(None);
    let stored = StoredValue::new(key.clone());

    let save = move || {
        let n = name.get_untracked();
        if busy.get_untracked() || n.is_empty() {
            if n.is_empty() {
                error.set(Some("Give the key a name".into()));
            }
            return;
        }
        busy.set(true);
        error.set(None);
        let permissions = selected.get_untracked();
        let existing = stored.get_value();
        fetch_then(
            ctx,
            move |api| match &existing {
                Some(k) => admin::edit_key(api, k, &n, &permissions),
                None => admin::create_key(api, &n, &permissions),
            },
            move |result| {
                let _ = busy.try_set(false);
                match result {
                    Load::Ready(k) => {
                        reload();
                        match k.token {
                            Some(t) => token.set(Some(t)),
                            None => editing.set(None),
                        }
                    }
                    Load::Failed(e) => {
                        let _ = error.try_set(Some(e));
                    }
                    Load::Loading => {}
                }
            },
        );
    };
    let delete = move || {
        let Some(k) = stored.get_value() else { return };
        busy.set(true);
        error.set(None);
        fetch_then(
            ctx,
            move |api| admin::delete_key(api, &k.id),
            move |result| {
                let _ = busy.try_set(false);
                match result {
                    Load::Failed(e) => {
                        let _ = error.try_set(Some(e));
                    }
                    _ => {
                        reload();
                        editing.set(None);
                    }
                }
            },
        );
    };

    let title = key
        .as_ref()
        .map(|k| k.name.clone())
        .unwrap_or_else(|| "Create API key".into());
    let origin = key.as_ref().and_then(ApiKey::origin).unwrap_or_default();
    let (created, used) = key.as_ref().map(dates).unwrap_or_default();
    let stamp = format!("Created {created} · Last used {used}");
    let stored_key = key.as_ref().is_some_and(ApiKey::is_stored);
    let can_delete = stored_key && can_write;
    let delete_label = if key.as_ref().is_some_and(ApiKey::read_only) {
        "Revoke"
    } else {
        "Delete"
    };
    let others: Vec<(String, String)> = key
        .as_ref()
        .map(|k| {
            k.claims
                .iter()
                .filter(|(c, _)| *c != "permissions")
                .map(|(c, v)| (c.clone(), v.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let has_others = !others.is_empty();
    let offered: Vec<String> = {
        let mut all: Vec<String> = perm::ALL.iter().map(|p| (*p).to_owned()).collect();
        for p in selected.get_untracked() {
            if !all.contains(&p) {
                all.push(p);
            }
        }
        if read_only {
            selected.get_untracked()
        } else {
            all
        }
    };
    let clipboard = use_clipboard();

    let body = move || {
        if let Some(t) = token.get() {
            let copy = t.clone();
            let clipboard = clipboard.clone();
            return AnyView::new(view! {
                row(class = "section-head") {
                    Icon(icon = COPY, size = IconSize::Sm, class = "row-symbol")
                    text(class = "muted") {"Click the key to copy it. Kyoo displays it only once."}
                }
                text(
                    class = "token-box",
                    on:click = move |_| clipboard.set_text(ClipboardKind::Standard, copy.clone())
                ) {{t}}
                row(class = "modal__actions") {
                    control(class = "btn btn--primary", tabindex = Focus::Sequential, on:click = move |_| close(), a11y:role = Role::Button, a11y:label = "Close") {
                        text {"Close"}
                    }
                }
            });
        }
        let offered = offered.clone();
        let others = others.clone();
        let stamp = stamp.clone();
        AnyView::new(view! {
            if move || read_only {
                text(class = "muted") {{if origin.is_empty() { "You can't edit API keys." } else { origin }}}
            } else {
                Input(
                    class = "field-input",
                    value = Binding::controlled(
                        Signal::derive_local(move || name.get()),
                        move |text: String| name.set(admin::key_name(&text))
                    ),
                    label = "Name",
                    placeholder = "Name (letters only)"
                )
            }
            if move || stored_key {
                text(class = "row-detail") {{stamp.clone()}}
            }
            text(class = "stream__label") {"Permissions"}
            row(class = "perm-chips") {
                for p in move || offered.clone(), key = |p: &String| p.clone() {
                    {perm_chip(p, selected, read_only)}
                }
            }
            if move || has_others {
                text(class = "stream__label") {"Other claims"}
                {others.iter().map(|(k, v)| AnyView::new(view! {
                    text(class = "row-detail") {{format!("{k}: {v}")}}
                })).collect::<Vec<_>>()}
            }
            if move || error.get().is_some() {
                text(class = "error-text") {{move || error.get().unwrap_or_default()}}
            }
            row(class = "modal__actions") {
                if move || can_delete {
                    control(
                        class = "btn btn--danger",
                        class:btn-busy = move || busy.get(),
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| delete(),
                        a11y:label = delete_label
                    ) {
                        Icon(icon = DELETE, size = IconSize::Sm)
                        text {{delete_label}}
                    }
                }
                spacer()
                control(class = "btn", tabindex = Focus::Sequential, on:click = move |_| close(), a11y:role = Role::Button, a11y:label = if read_only { "Close" } else { "Cancel" }) {
                    text {{if read_only { "Close" } else { "Cancel" }}}
                }
                if move || !read_only {
                    control(
                        class = "btn btn--primary",
                        class:btn-busy = move || busy.get(),
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        on:click = move |_| save(),
                        a11y:label = if stored.with_value(Option::is_some) { "Save" } else { "Create" }
                    ) {
                        Icon(icon = CHECK, size = IconSize::Sm)
                        text {{if stored.with_value(Option::is_some) { "Save" } else { "Create" }}}
                    }
                }
            }
        })
    };
    modal(
        title,
        true,
        close,
        view! { column(class = "login__step") {{body}} },
    )
}

fn perm_chip(
    permission: String,
    selected: RwSignal<Vec<String>, LocalStorage>,
    read_only: bool,
) -> AnyView {
    let p = permission.clone();
    let on = {
        let p = p.clone();
        move || selected.with(|s| s.contains(&p))
    };
    AnyView::new(view! {
        control(
            class = "perm-chip",
            class:perm-chip-on = move || !read_only && on(),
            class:perm-chip-static = read_only,
            tabindex = Focus::Sequential,
            a11y:role = Role::Button,
            on:click = move |_| {
                if read_only {
                    return;
                }
                selected.update(|s| {
                    if let Some(i) = s.iter().position(|x| *x == p) {
                        s.remove(i);
                    } else {
                        s.push(p.clone());
                    }
                });
            },
            a11y:label = permission.clone()
        ) {
            text(class = "perm-chip__label") {{permission}}
        }
    })
}
