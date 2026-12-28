//! A profile: the user, what they watched last, and their watchlist by watch status.

use crate::account::{self, Account, WATCH_STATUSES, perm};
use crate::api::{Entry, Page, Show};
use crate::state::{Load, fetch_again, fetch_then, use_ctx};
use crate::ui::parts::*;
use crate::ui::widgets::*;
use zgui::prelude::*;
use zgui::reactive::StoredValue;
use zgui::view::view::AnyView;

/// `user` is `me`, an id or a username. Another user's profile needs `users.read`.
#[component]
pub fn Profile(user: String) -> impl IntoView {
    let ctx = use_ctx();
    let mine = user == "me";
    let user = StoredValue::new(user);
    view! {
        column(class = "screen") {
            Header()
            column(class = "scroll", node_ref = ctx.page_scroll) {
                {gated(ctx, (!mine).then_some(perm::USERS_READ), move || {
                    AnyView::new(view! { ProfileBody(user = user.get_value()) })
                })}
            }
        }
    }
}

#[component]
fn ProfileBody(user: String) -> impl IntoView {
    let ctx = use_ctx();
    let who = StoredValue::new(user.clone());
    let (account, again) = {
        let user = user.clone();
        fetch_again(ctx, move |api| account::user(api, &user))
    };
    let window = StoredValue::new_local(use_window());

    // History: the first page, then more on demand.
    let history = RwSignal::new(Vec::<Entry>::new());
    let history_next = RwSignal::new(None::<String>);
    let history_state = RwSignal::new(Load::<()>::Loading);
    let load_history = move || {
        history_state.set(Load::Loading);
        fetch_then(
            ctx,
            move |api| account::history(api, &who.get_value()),
            move |result: Load<Page<Entry>>| match result {
                Load::Ready(page) => {
                    history.set(page.items);
                    history_next.set(page.next);
                    history_state.set(Load::Ready(()));
                }
                Load::Failed(e) => history_state.set(Load::Failed(e)),
                Load::Loading => {}
            },
        );
    };
    load_history();
    let more_history = move || {
        let Some(url) = history_next.get_untracked() else {
            return;
        };
        history_next.set(None);
        let requested = url.clone();
        fetch_then(
            ctx,
            move |api| api.page::<Entry>(&requested),
            move |result| match result {
                Load::Ready(page) => {
                    history.update(|h| h.extend(page.items));
                    history_next.set(page.next);
                }
                // The button comes back, to ask for the same page again.
                Load::Failed(_) => {
                    let _ = history_next.try_set(Some(url));
                }
                Load::Loading => {}
            },
        );
    };

    // Watchlist: one status at a time, a page at a time.
    let status = RwSignal::new(0usize);
    let shows = RwSignal::new(Vec::<Show>::new());
    let shows_next = RwSignal::new(None::<String>);
    let shows_state = RwSignal::new(Load::<()>::Loading);
    let generation = StoredValue::new(0u64);
    let load_shows = move || {
        generation.update_value(|g| *g += 1);
        let wanted = generation.get_value();
        let filter = WATCH_STATUSES[status.get_untracked()].0;
        shows_state.set(Load::Loading);
        fetch_then(
            ctx,
            move |api| account::watchlist(api, &who.get_value(), filter),
            move |result: Load<Page<Show>>| {
                if generation.try_get_value() != Some(wanted) {
                    return;
                }
                match result {
                    Load::Ready(page) => {
                        shows.set(page.items);
                        shows_next.set(page.next);
                        shows_state.set(Load::Ready(()));
                    }
                    Load::Failed(e) => shows_state.set(Load::Failed(e)),
                    Load::Loading => {}
                }
            },
        );
    };
    load_shows();
    let more_shows = move || {
        let Some(url) = shows_next.get_untracked() else {
            return;
        };
        shows_next.set(None);
        let wanted = generation.get_value();
        let requested = url.clone();
        fetch_then(
            ctx,
            move |api| api.page::<Show>(&requested),
            move |result| {
                if generation.try_get_value() != Some(wanted) {
                    return;
                }
                match result {
                    Load::Ready(page) => {
                        shows.update(|s| s.extend(page.items));
                        shows_next.set(page.next);
                    }
                    Load::Failed(_) => shows_next.set(Some(url)),
                    Load::Loading => {}
                }
            },
        );
    };

    // The hero shows artwork from what they watched last, once the history is in.
    let backdrop = Memo::new(move |_| {
        history.with(|h| crate::ui::people::best_backdrop(h.iter().take(1).filter_map(|e| e.show.as_deref())))
    });
    view! {
        {move || match account.get() {
            Load::Ready(a) => {
                window.with_value(|w| w.set_title(format!("{} — Vyoo", a.username)));
                head(a, backdrop.get())
            }
            Load::Failed(e) => AnyView::new(view! {
                column(class = "library") {
                    {page_error("Could not load this profile", e, Some(again))}
                }
            }),
            Load::Loading => AnyView::new(view! { box(class = "backdrop backdrop--entity") }),
        }}
        column(class = "page page--wide profile-body") {

            column(class = "shelf") {
                row(class = "section-head") {
                    text(class = "shelf__title") {"History"}
                }
                {move || match history_state.get() {
                    Load::Ready(()) if history.with(Vec::is_empty) => AnyView::new(view! {
                        text(class = "muted") {"Nothing watched yet."}
                    }),
                    Load::Ready(()) => AnyView::new(view! {
                        row(class = "shelf__row") {
                            for item in move || history.get().into_iter().enumerate().collect::<Vec<_>>(),
                                key = |e: &(usize, Entry)| format!("{}-{}", e.0, e.1.id) {
                                EntryCard(entry = item.1)
                            }
                            if move || history_next.get().is_some() {
                                row(class = "more") {
                                    control(
                                        class = "btn",
                                        tabindex = Focus::Sequential,
                                        a11y:role = Role::Button,
                                        on:click = move |_| more_history(),
                                        a11y:label = "More"
                                    ) {
                                        text {"More"}
                                    }
                                }
                            }
                        }
                    }),
                    Load::Failed(e) => loading_or_error(Some(e), load_history),
                    Load::Loading => loading_or_error(None, load_history),
                }}
            }

            column(class = "shelf") {
                row(class = "section-head") {
                    text(class = "section-title") {"Watchlist"}
                    spacer()
                    box(class = "profile-filter") {
                    {picker(
                        "Watchlist status",
                        WATCH_STATUSES.iter().enumerate().map(|(i, (_, label))| (i.to_string(), (*label).into())).collect(),
                        Signal::derive_local(move || status.get().to_string()),
                        move |selected| {
                            if let Ok(i) = selected.parse::<usize>() && i != status.get_untracked() {
                                status.set(i);
                                load_shows();
                            }
                        },
                    )}
                    }
                }
                {move || match shows_state.get() {
                    Load::Failed(e) => loading_or_error(Some(e), load_shows),
                    Load::Loading if shows.with_untracked(Vec::is_empty) => loading_or_error(None, load_shows),
                    _ => AnyView::new(view! {
                        column(class = "grid-wrap") {
                            if move || shows.with(Vec::is_empty) {
                                column(class = "empty") {
                                    text(class = "empty__title") {"Nothing here"}
                                }
                            }
                            row(class = "grid", class:grid-stale = move || shows_state.get() == Load::Loading) {
                                for show in move || shows.get(), key = |s: &Show| s.id.clone() {
                                    PosterCard(show = show)
                                }
                            }
                            if move || shows_next.get().is_some() {
                                row(class = "more") {
                                    control(
                                        class = "btn",
                                        tabindex = Focus::Sequential,
                                        a11y:role = Role::Button,
                                        on:click = move |_| more_shows(),
                                        a11y:label = "Load more"
                                    ) {
                                        text {"Load more"}
                                    }
                                }
                            }
                        }
                    }),
                }}
            }
        }
    }
}

fn head(account: Account, backdrop: Option<String>) -> AnyView {
    let path = account.logo_path();
    let mut facts = Vec::new();
    if account.is_admin() {
        facts.push("Administrator".to_owned());
    }
    if let Some(d) = account
        .created_date
        .as_deref()
        .filter(|d| account::is_real_date(Some(d)))
    {
        facts.push(format!("Joined {}", crate::ui::details::long_date(d)));
    }
    let picture = AnyView::new(view! {
        box(class = "profile-avatar") {
            UserAvatar(name = account.username.clone(), path = path, large = true)
        }
    });
    let facts = AnyView::new(view! {
        row(class = "entity-hero__facts") {
            for fact in move || facts.clone(), key = |f: &String| f.clone() {
                text(class = "entity-hero__fact") {{fact}}
            }
        }
    });
    crate::ui::people::entity_hero(backdrop, picture, account.username.clone(), facts)
}
