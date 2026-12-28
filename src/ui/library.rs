//! Every show in the library, by kind and in the chosen order, or search results.

use crate::api::{Page, Show};
use crate::state::{Load, fetch_then, use_ctx};
use crate::ui::home::genre_label;
use crate::ui::icons::{CLOSE, TUNE};
use crate::ui::widgets::*;
use std::time::Duration;
use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;

pub const SORTS: [(&str, &str); 4] = [
    ("Name", "name"),
    ("Recently added", "-createdAt"),
    ("Release date", "-airDate"),
    ("Rating", "-rating:themoviedatabase"),
];

/// How many titles one request asks for.
const PAGE: usize = 60;

pub const KINDS: [(&str, Option<&str>); 4] = [
    ("Everything", None),
    ("Movies", Some("movie")),
    ("Series", Some("serie")),
    ("Collections", Some("collection")),
];

/// Your watch status. A title you never started has none, which the server cannot filter on.
const WATCHED: [(&str, Option<&str>); 5] = [
    ("Any", None),
    ("Watching", Some("watching")),
    ("Completed", Some("completed")),
    ("Planned", Some("planned")),
    ("Dropped", Some("dropped")),
];

const STATUSES: [(&str, Option<&str>); 4] = [
    ("Any", None),
    ("Airing", Some("airing")),
    ("Finished", Some("finished")),
    ("Planned", Some("planned")),
];

/// The lowest TMDB score, out of 100.
const SCORES: [(&str, Option<u32>); 4] = [("Any", None), ("6+", Some(60)), ("7+", Some(70)), ("8+", Some(80))];

/// The genres Kyoo knows, in its order.
pub const GENRES: [&str; 23] = [
    "action", "adventure", "animation", "comedy", "crime", "documentary", "drama", "family",
    "fantasy", "history", "horror", "music", "mystery", "romance", "science-fiction", "thriller",
    "war", "western", "kids", "reality", "politics", "soap", "talk",
];

/// What the Library's filters panel narrows the titles to, kept for the session.
#[derive(Clone, Copy)]
pub struct Filters {
    watched: RwSignal<usize>,
    status: RwSignal<usize>,
    score: RwSignal<usize>,
    /// Picked genres: a title must have every one.
    genres: RwSignal<Vec<&'static str>>,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            watched: RwSignal::new(0),
            status: RwSignal::new(0),
            score: RwSignal::new(0),
            genres: RwSignal::new(Vec::new()),
        }
    }
}

/// One of the filters in use, to show and take off by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Active {
    Watched(usize),
    Status(usize),
    Score(usize),
    Genre(&'static str),
}

impl Active {
    fn label(self) -> String {
        match self {
            Active::Watched(i) => WATCHED[i].0.into(),
            Active::Status(i) => STATUSES[i].0.into(),
            Active::Score(i) => format!("TMDB {}", SCORES[i].0),
            Active::Genre(genre) => genre_label(genre),
        }
    }
}

impl Filters {
    /// The filters in use, tracked.
    fn active(self, signed_in: bool) -> Vec<Active> {
        let picked = |chosen: RwSignal<usize>, active: fn(usize) -> Active| {
            Some(chosen.get()).filter(|i| *i != 0).map(active)
        };
        let mut all: Vec<_> = [
            picked(self.watched, Active::Watched).filter(|_| signed_in),
            picked(self.status, Active::Status),
            picked(self.score, Active::Score),
        ]
        .into_iter()
        .flatten()
        .collect();
        self.genres.with(|genres| all.extend(genres.iter().map(|g| Active::Genre(g))));
        all
    }

    fn remove(self, filter: Active) {
        match filter {
            Active::Watched(_) => self.watched.set(0),
            Active::Status(_) => self.status.set(0),
            Active::Score(_) => self.score.set(0),
            Active::Genre(genre) => self.genres.update(|g| g.retain(|x| *x != genre)),
        }
    }

    /// Narrows the titles to those of `genre`, whatever was picked before.
    pub fn only_genre(self, genre: &'static str) {
        self.clear();
        self.genres.set(vec![genre]);
    }

    /// The server's odata filter for the choices, tracked; `None` when nothing is picked.
    fn odata(self, signed_in: bool) -> Option<String> {
        let mut parts = Vec::new();
        if signed_in && let Some(w) = WATCHED[self.watched.get()].1 {
            parts.push(format!("watchStatus eq {w}"));
        }
        if let Some(s) = STATUSES[self.status.get()].1 {
            parts.push(format!("status eq {s}"));
        }
        if let Some(min) = SCORES[self.score.get()].1 {
            parts.push(format!("rating:themoviedatabase ge {min}"));
        }
        self.genres.with(|genres| parts.extend(genres.iter().map(|g| format!("genres has {g}"))));
        (!parts.is_empty()).then(|| parts.join(" and "))
    }

    /// How many filters are on, tracked.
    fn count(self, signed_in: bool) -> usize {
        self.active(signed_in).len()
    }

    fn clear(self) {
        self.watched.set(0);
        self.status.set(0);
        self.score.set(0);
        self.genres.set(Vec::new());
    }
}

/// The Filters button and the panel it opens.
fn filters_panel(filters: Filters) -> AnyView {
    let ctx = use_ctx();
    let signed_in = Memo::new(move |_| ctx.has_account());
    let count = Memo::new(move |_| filters.count(signed_in.get()));
    let label = move || match count.get() {
        0 => "Filters".to_string(),
        n => format!("Filters ({n})"),
    };
    AnyView::new(view! {
        Popover {
            PopoverTrigger(
                variant = ButtonVariant::Secondary,
                a11y:label = label()
            ) {
                Icon(icon = TUNE, size = IconSize::Sm)
                text {{label()}}
            }
            PopoverContent(class = "filters-panel") {
                text(class = "filters-panel__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Filters"}
                if move || signed_in.get() {
                    {choice_chips("Watched", &WATCHED.map(|w| w.0), filters.watched)}
                }
                {choice_chips("Status", &STATUSES.map(|s| s.0), filters.status)}
                {choice_chips("TMDB score", &SCORES.map(|s| s.0), filters.score)}
                column(class = "filters-panel__section") {
                    text(class = "filters-panel__label") {"Genres"}
                    row(class = "chips", a11y:role = Role::Group, a11y:label = "Genres") {
                        for genre in move || GENRES.to_vec(), key = |g: &&str| *g {
                            {genre_chip(filters, genre)}
                        }
                    }
                    if move || filters.genres.with(Vec::len) > 1 {
                        text(class = "filters-panel__hint") {
                            {move || format!("Titles need all {} genres", filters.genres.with(Vec::len))}
                        }
                    }
                }
                row(class = "filters-panel__foot") {
                    if move || count.get() > 0 {
                        Button(variant = ButtonVariant::Ghost, on:click = move |_| filters.clear()) {"Clear"}
                    }
                    spacer()
                    PopoverClose(variant = ButtonVariant::Secondary) {"Done"}
                }
            }
        }
    })
}

/// A label over a row of chips, one of which is picked.
fn choice_chips(label: &'static str, options: &[&'static str], chosen: RwSignal<usize>) -> AnyView {
    let options: Vec<(usize, &'static str)> = options.iter().copied().enumerate().collect();
    AnyView::new(view! {
        column(class = "filters-panel__section") {
            text(class = "filters-panel__label") {{label}}
            row(class = "chips", a11y:role = Role::RadioGroup, a11y:label = label) {
                for option in move || options.clone(), key = |o: &(usize, &str)| o.0 {
                    control(
                        class = "chip",
                        class:chip-on = move || chosen.get() == option.0,
                        tabindex = Focus::Sequential,
                        a11y:role = Role::RadioButton,
                        a11y:toggled_on = move || chosen.get() == option.0,
                        a11y:label = option.1,
                        on:click = move |_| chosen.set(option.0)
                    ) {
                        text {{option.1}}
                    }
                }
            }
        }
    })
}

fn genre_chip(filters: Filters, genre: &'static str) -> AnyView {
    let on = Memo::new(move |_| filters.genres.with(|g| g.contains(&genre)));
    let label = genre_label(genre);
    AnyView::new(view! {
        control(
            class = "chip",
            class:chip-on = move || on.get(),
            tabindex = Focus::Sequential,
            a11y:role = Role::CheckBox,
            a11y:toggled_on = move || on.get(),
            a11y:label = label.clone(),
            on:click = move |_| filters.genres.update(|g| match g.iter().position(|x| *x == genre) {
                Some(i) => { g.remove(i); }
                None => g.push(genre),
            })
        ) {
            text {{label.clone()}}
        }
    })
}

#[component]
pub fn Library() -> impl IntoView {
    let ctx = use_ctx();
    use_window().set_title("Library — Vyoo");

    let sort = ctx.library_sort;
    let kind = ctx.library_kind;
    // Coming back to the Library loads as many titles as it showed, so its scroll position exists.
    let first_limit = StoredValue::new(ctx.library_loaded.get_value().clamp(PAGE, PAGE * 10));
    let can_go_back = ctx.can_go_back();
    let shows = RwSignal::new(Vec::<Show>::new());
    let next_page = RwSignal::new(None::<String>);
    let status = RwSignal::new(Load::<()>::Loading);
    let generation = StoredValue::new(0u64);
    let collection_members = Memo::new(move |_| ctx.account.with(|account| {
        account.as_ref().is_some_and(|account| account.settings().show_collection_items)
    }));
    let filters = ctx.library_filters;
    let filter = Memo::new(move |_| filters.odata(ctx.has_account()));
    let count = Memo::new(move |_| filters.count(ctx.has_account()));

    let load_first = move || {
        let query = ctx.search.get_untracked();
        let order = SORTS[sort.get_untracked()].1.to_owned();
        let only = KINDS[kind.get_untracked()].1;
        let members = collection_members.get_untracked();
        let filter = filter.get_untracked();
        let limit = first_limit.get_value();
        first_limit.set_value(PAGE);
        generation.update_value(|g| *g += 1);
        let wanted = generation.get_value();
        status.set(Load::Loading);
        fetch_then(
            ctx,
            move |api| api.filtered_shows(&order, Some(&query), only, filter.as_deref(), limit as u32, members),
            move |result: Load<Page<Show>>| {
                if generation.try_get_value() != Some(wanted) {
                    return;
                }
                match result {
                    Load::Ready(page) => {
                        ctx.library_loaded.set_value(page.items.len());
                        shows.set(page.items);
                        next_page.set(page.next);
                        status.set(Load::Ready(()));
                    }
                    Load::Failed(e) => status.set(Load::Failed(e)),
                    Load::Loading => {}
                }
            },
        );
    };

    let load_more = move || {
        let Some(url) = next_page.get_untracked() else { return };
        next_page.set(None);
        let wanted = generation.get_value();
        let requested = url.clone();
        fetch_then(
            ctx,
            move |api| api.page::<Show>(&requested),
            move |result: Load<Page<Show>>| {
                if generation.try_get_value() != Some(wanted) {
                    return;
                }
                match result {
                    Load::Ready(page) => {
                        shows.update(|s| s.extend(page.items));
                        ctx.library_loaded.set_value(shows.with_untracked(Vec::len));
                        next_page.set(page.next);
                    }
                    // The button comes back, to ask for the same page again.
                    Load::Failed(_) => next_page.set(Some(url)),
                    Load::Loading => {}
                }
            },
        );
    };

    // Reload when a filter changes, and shortly after the search text stops changing.
    let debounce = StoredValue::new_local(None::<zgui::view::time::TimeoutHandle>);
    let reload = RenderEffect::new(move |prev: Option<(usize, usize, String, bool, Option<String>)>| {
        let key = (sort.get(), kind.get(), ctx.search.get(), collection_members.get(), filter.get());
        let typed = match &prev {
            Some(p) => p.0 == key.0 && p.1 == key.1 && p.2 != key.2 && p.3 == key.3 && p.4 == key.4,
            // Opened by typing in the header's search: the first letters wait for the rest too.
            None => ctx.keep_search_focus.get_untracked().is_some(),
        };
        if typed {
            debounce.set_value(
                Timers::current()
                    .map(|t| t.set_timeout(Duration::from_millis(300), load_first)),
            );
        } else {
            debounce.set_value(None);
            load_first();
        }
        key
    });
    on_cleanup_local(move || drop(reload));

    let searching = Memo::new(move |_| ctx.search.with(|query| !query.trim().is_empty()));

    view! {
        column(class = "screen") {
            Header()
            column(class = "scroll", node_ref = ctx.page_scroll) {
                column(class = "library") {
                    if move || can_go_back {
                        BackLink()
                    }
                    row(class = "library__head") {
                        text(class = "page-title", a11y:role = Role::Heading, a11y:level = 1usize) {
                            {move || if searching.get() {
                                format!("Results for “{}”", ctx.search.get().trim())
                            } else {
                                "Library".to_string()
                            }}
                        }
                        text(class = "library__count") {
                            {move || {
                                let n = shows.with(Vec::len);
                                match (status.get(), next_page.with(Option::is_some)) {
                                    (Load::Ready(()), false) if n == 1 => "1 title".to_string(),
                                    (Load::Ready(()), false) => format!("{n} titles"),
                                    (Load::Ready(()), true) => format!("{n}+ titles"),
                                    _ => String::new(),
                                }
                            }}
                        }
                    }
                    row(class = "filters") {
                        {segments("Show", &KINDS.map(|k| k.0), kind)}
                        spacer()
                        if move || !searching.get() {
                            {segments("Sort by", &SORTS.map(|s| s.0), sort)}
                        }
                        box(class = "filters__more") { {filters_panel(filters)} }
                    }
                    if move || filter.with(Option::is_some) {
                        row(class = "chips active-filters", a11y:role = Role::Group, a11y:label = "Filters in use") {
                            for active in move || filters.active(ctx.has_account()), key = |a: &Active| *a {
                                control(
                                    class = "chip chip--icon chip-on",
                                    tabindex = Focus::Sequential,
                                    a11y:role = Role::Button,
                                    a11y:label = format!("Remove the filter {}", active.label()),
                                    on:click = move |_| filters.remove(active)
                                ) {
                                    text {{active.label()}}
                                    Icon(icon = CLOSE, size = IconSize::Sm)
                                }
                            }
                            if move || count.get() > 1 {
                                control(
                                    class = "link-btn",
                                    tabindex = Focus::Sequential,
                                    a11y:role = Role::Button,
                                    a11y:label = "Clear all filters",
                                    on:click = move |_| filters.clear()
                                ) { text {"Clear all"} }
                            }
                        }
                    }

                    {move || match status.get() {
                        Load::Failed(e) => crate::ui::parts::page_error(
                            "Could not load the library",
                            e,
                            Some(zgui::reactive::UnsyncCallback::new(move |()| load_first())),
                        ),
                        Load::Loading if shows.with_untracked(Vec::is_empty) => AnyView::new(view! {
                            row(class = "empty") { box(class = "spinner") }
                        }),
                        _ => AnyView::new(view! {
                            column(class = "grid-wrap") {
                                if move || shows.with(Vec::is_empty) {
                                    column(class = "empty") {
                                        text(class = "empty__title") {"Nothing matches"}
                                        text(class = "empty__detail") {
                                            {move || if filter.get().is_some() {
                                                "Try fewer filters, or clear them."
                                            } else {
                                                "Try another word, or show everything."
                                            }}
                                        }
                                    }
                                }
                                box(class = "grid", node_ref = ctx.results, class:grid-stale = move || status.get() == Load::Loading) {
                                    for show in move || shows.get(), key = |s: &Show| s.id.clone() {
                                        PosterCard(show = show)
                                    }
                                }
                                if move || next_page.with(Option::is_some) {
                                    row(class = "more") {
                                        control(
                                            class = "btn",
                                            tabindex = Focus::Sequential,
                                            a11y:role = Role::Button,
                                            on:click = move |_| load_more(),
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
}

/// A row of mutually exclusive text buttons, the chosen one underlined.
pub fn segments(label: &'static str, options: &[&'static str], chosen: RwSignal<usize>) -> AnyView {
    let options = options.to_vec();
    AnyView::new(view! {
        row(class = "tabs", a11y:role = Role::RadioGroup, a11y:label = label) {
            text(class = "tabs__label") {{label}}
            for option in move || options.clone().into_iter().enumerate().collect::<Vec<_>>(), key = |o: &(usize, &str)| o.0 {
                control(
                    class = "tab",
                    class:tab-active = move || chosen.get() == option.0,
                    tabindex = Focus::Sequential,
                    a11y:role = Role::RadioButton,
                    a11y:toggled_on = move || chosen.get() == option.0,
                    on:click = move |_| chosen.set(option.0),
                    a11y:label = option.1
                ) {
                    text {{option.1}}
                }
            }
        }
    })
}
