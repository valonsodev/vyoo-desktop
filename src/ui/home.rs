//! Home: one featured title, what to continue, what is new, the best rated of the rest, and the
//! collections.
//!
//! Kyoo's `/news` lists every new episode on its own, so new episodes of one serie are grouped
//! into one card here, and a title shown in one row is left out of the rows after it.

use crate::api::{Api, Entry, Quality, Show};
use crate::state::{Load, Route, Section, fetch_again, fetch_then, use_ctx};
use crate::ui::card_menu::*;
use crate::ui::parts::page_error;
use crate::ui::icons::*;
use crate::ui::widgets::*;
use std::collections::{HashMap, HashSet};
use zgui::prelude::*;
use zgui::reactive::UnsyncCallback;
use zgui::view::view::AnyView;

/// What the home screen shows, worked out once its lists have loaded.
#[derive(Clone, Default)]
struct Rows {
    featured: Option<Entry>,
    resume: Vec<Entry>,
    recent: Vec<(Show, Option<String>)>,
    rated: Vec<Show>,
    collections: Vec<Show>,
}

fn arrange(next_up: Vec<Entry>, news: Vec<Entry>, rated: Vec<Show>, collections: Vec<Show>) -> Rows {
    let mut seen = HashSet::new();
    let show_id = |e: &Entry| e.show.as_ref().map(|s| s.id.clone());

    let mut next_up = next_up.into_iter();
    let featured = next_up
        .next()
        .or_else(|| news.iter().find(|e| e.show.is_some()).cloned());
    let resume: Vec<_> = next_up.collect();
    seen.extend(featured.iter().filter_map(show_id));
    seen.extend(resume.iter().filter_map(show_id));

    // One card a show, in the order of its newest entry, with the number of new entries.
    let mut recent: Vec<(Show, usize)> = Vec::new();
    let mut recent_indices = HashMap::<_, usize>::new();
    for entry in news {
        let Some(show) = entry.show else { continue };
        if seen.contains(&show.id) {
            continue;
        }
        if let Some(&index) = recent_indices.get(&show.id) {
            recent[index].1 += 1;
        } else {
            recent_indices.insert(show.id.clone(), recent.len());
            recent.push((*show, 1));
        }
    }
    let recent = recent
        .into_iter()
        .map(|(show, count)| {
            let note = (show.kind == "serie").then(|| match count {
                1 => "New episode".to_string(),
                n => format!("{n} new episodes"),
            });
            (show, note)
        })
        .collect::<Vec<_>>();
    seen.extend(recent.iter().map(|(s, _)| s.id.clone()));

    let rated: Vec<Show> = rated
        .into_iter()
        .filter(|s| !seen.contains(&s.id) && s.score().is_some())
        .take(18)
        .collect::<Vec<_>>();
    seen.extend(rated.iter().map(|s| s.id.clone()));
    let collections = collections
        .into_iter()
        .filter(|s| !seen.contains(&s.id))
        .collect();
    Rows {
        featured,
        resume,
        recent,
        rated,
        collections,
    }
}

fn load(api: &Api) -> anyhow::Result<Rows> {
    std::thread::scope(|scope| {
        let next_up = scope.spawn(|| api.next_up().map(|p| p.items).unwrap_or_default());
        let rated = scope.spawn(|| {
            api.shows("-rating:themoviedatabase", None, None, 40, false)
                .map(|p| p.items)
                .unwrap_or_default()
        });
        let collections = scope.spawn(|| {
            api.shows("name", None, Some("collection"), 30, false)
                .map(|p| p.items)
                .unwrap_or_default()
        });
        let news = api.news()?.items;
        Ok(arrange(
            next_up.join().unwrap(),
            news,
            rated.join().unwrap(),
            collections.join().unwrap(),
        ))
    })
}

#[component]
pub fn Home() -> impl IntoView {
    let ctx = use_ctx();
    use_window().set_title("Vyoo");
    let (loaded, again) = fetch_again(ctx, load);
    // What is on screen. A change from a card's menu updates it in place, so the page keeps its
    // scroll position and the cards that stay are not drawn again.
    let rows = RwSignal::new(Rows::default());
    let refresh = UnsyncCallback::new(move |()| {
        fetch_then(ctx, load, move |result| {
            if let Load::Ready(new) = result {
                let _ = rows.try_set(new);
            }
        });
    });

    view! {
        column(class = "screen") {
            Header()
            column(class = "scroll", node_ref = ctx.page_scroll) {
                {move || match loaded.get() {
                    Load::Loading => AnyView::new(view! { row(class = "empty empty--tall") { box(class = "spinner") } }),
                    Load::Failed(e) => AnyView::new(view! {
                        column(class = "empty--tall") {
                            {page_error("Could not load your library", e, Some(again))}
                        }
                    }),
                    Load::Ready(first) => {
                        rows.set(first);
                        home_rows(rows, refresh)
                    }
                }}
            }
        }
    }
}

/// An entry's place in a row: a card is drawn again when its progress changes.
fn entry_key(entry: &Entry) -> (String, i64) {
    (entry.id.clone(), entry.percent() as i64)
}

fn home_rows(rows: RwSignal<Rows>, refresh: UnsyncCallback<()>) -> AnyView {
    let ctx = use_ctx();
    let featured = Memo::new(move |_| rows.with(|r| r.featured.clone()));
    AnyView::new(view! {
        column(class = "home") {
            {move || match featured.get() {
                Some(entry) => AnyView::new(view! { Featured(entry = entry, changed = refresh) }),
                None => AnyView::new(()),
            }}
            column(class = "home__rows") {
                if move || rows.with(|r| !r.resume.is_empty()) {
                    Shelf(title = "Continue watching") {
                        for entry in move || rows.with(|r| r.resume.clone()), key = entry_key {
                            EntryCard(entry = entry, changed = refresh)
                        }
                    }
                }
                if move || rows.with(|r| !r.recent.is_empty()) {
                    Shelf(title = "Recently added") {
                        for item in move || rows.with(|r| r.recent.clone()), key = |i: &(Show, Option<String>)| i.0.id.clone() {
                            {match item.1 {
                                Some(note) => view! { PosterCard(show = item.0, note = note) },
                                None => view! { PosterCard(show = item.0) },
                            }}
                        }
                    }
                }
                if move || rows.with(|r| !r.rated.is_empty()) {
                    Shelf(title = "Highest rated", detail = "From the rest of your library") {
                        for show in move || rows.with(|r| r.rated.clone()), key = |s: &Show| s.id.clone() {
                            PosterCard(show = show)
                        }
                    }
                }
                if move || rows.with(|r| !r.collections.is_empty()) {
                    Shelf(title = "Collections") {
                        for show in move || rows.with(|r| r.collections.clone()), key = |s: &Show| s.id.clone() {
                            CollectionCard(show = show)
                        }
                    }
                }
                if move || rows.with(|r| r.featured.is_none() && r.rated.is_empty()) {
                    column(class = "empty empty--tall") {
                        text(class = "empty__title") {"Your library is empty"}
                        text(class = "empty__detail") {"Titles appear here once the server has scanned them."}
                    }
                }
                row(class = "home__foot") {
                    control(
                        class = "btn",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Link,
                        on:click = move |_| ctx.open_section(Section::Library),
                        a11y:label = "Browse the whole library"
                    ) {
                        text {"Browse the whole library"}
                    }
                }
            }
        }
    })
}

/// The first thing on the home screen: the title to resume, or the newest one.
#[component]
fn Featured(entry: Entry, changed: UnsyncCallback<()>) -> impl IntoView {
    let ctx = use_ctx();
    let show = entry.show.clone().map(|s| *s).unwrap_or_default();
    let api = ctx.api();
    let art = [false, true].map(|original| {
        (
            show.backdrop(original)
                .map(|i| api.image_url(i, Quality::High)),
            show.logo(original).map(|i| api.image_url(i, Quality::Medium)),
        )
    });
    let art = Memo::new(move |_| art[usize::from(ctx.prefer_original_images())].clone());
    let resuming = time_left(&entry).is_some();
    let mut facts: Vec<String> = show.years().into_iter().collect();
    // Once it is started, the time left says more than the length.
    if let Some(r) = entry.runtime.or(show.runtime).filter(|r| *r > 0.0 && !resuming) {
        facts.push(duration_label(r));
    }
    facts.extend(show.genres.iter().take(2).map(|g| genre_label(g)));
    let rating = show.score().map(|r| format!("{:.0}%", r));
    let has_rating = rating.is_some();
    let facts_label = facts
        .iter()
        .cloned()
        .chain(rating.iter().map(|r| format!("rated {r}")))
        .collect::<Vec<_>>()
        .join(", ")
        .replace(" – ", " to ");
    let own_description = entry.description.clone().filter(|_| entry.kind != "movie" && entry.name.is_some());
    let description = own_description.or_else(|| show.description.clone()).unwrap_or_default();
    let label = if resuming { "Resume" } else { "Play" };
    let play = StoredValue::new_local(watch_route(&entry));
    let can_play = play.with_value(Option::is_some);
    let details = Route::Details {
        kind: show.kind.clone(),
        slug: show.slug.clone(),
    };
    let name = show.name.clone();
    let line = watch_line(&entry);
    let watched = RwSignal::new(entry.percent() >= 95.0);
    view! {
        box(class = "feature") {
            if move || art.with(|a| a.0.is_some()) {
                {move || view! { image(class = "feature__img", src = art.get().0) }}
            }
            box(class = "feature__shade")
            box(class = "feature__fade")
            column(class = "feature__body") {
                {move || match art.get().1 {
                    Some(src) => AnyView::new(view! { image(class = "feature__logo", src = src, a11y:role = Role::Heading, a11y:level = 1usize, a11y:label = name.clone()) }),
                    None => AnyView::new(view! { text(class = "feature__title", a11y:role = Role::Heading, a11y:level = 1usize) {{name.clone()}} }),
                }}
                row(class = "facts", a11y:role = Role::Label, a11y:value = facts_label.clone()) {
                    for fact in move || facts.clone(), key = |f: &String| f.clone() {
                        text(class = "facts__item") {{fact}}
                    }
                    if move || has_rating {
                        text(class = "facts__item facts__rating") {{rating.clone().unwrap_or_default()}}
                    }
                }
                {line}
                text(class = "feature__text", a11y:role = Role::Paragraph) {{description}}
                row(class = "feature__actions") {
                    if move || can_play {
                        control(
                            class = "btn btn--primary btn--large",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            on:click = move |_| {
                                if let Some(r) = play.get_value() {
                                    ctx.go(r);
                                }
                            },
                            a11y:label = label
                        ) {
                            vector(class = "icon icon--sm", prop:svg = ICON_PLAY)
                            text {{label}}
                        }
                    }
                    control(
                        class = "btn btn--ghost btn--large",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Link,
                        on:click = move |_| ctx.go(details.clone()),
                        a11y:label = "Details"
                    ) {
                        text {"Details"}
                    }
                    box(class = "menu-alone") {
                        EntryMenu(entry = entry, place = MenuFor::Home, watched = watched, changed = changed) { {()} }
                    }
                }
            }
        }
    }
}

/// `science-fiction` as `Science fiction`.
pub fn genre_label(genre: &str) -> String {
    let words = genre.replace('-', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(id: &str, kind: &str) -> Box<Show> {
        Box::new(Show {
            id: id.into(),
            kind: kind.into(),
            ..Show::default()
        })
    }

    fn entry(id: &str, show_id: &str, kind: &str) -> Entry {
        Entry {
            id: id.into(),
            kind: if kind == "serie" { "episode" } else { "movie" }.into(),
            show: Some(show(show_id, kind)),
            ..Entry::default()
        }
    }

    #[test]
    fn groups_new_episodes_and_leaves_out_titles_shown_above() {
        let next_up = vec![entry("a", "resume", "movie")];
        let news = vec![
            entry("e1", "lain", "serie"),
            entry("e2", "lain", "serie"),
            entry("m", "resume", "movie"),
            entry("n", "new", "movie"),
        ];
        let rated = vec![*show("lain", "serie"), *show("other", "movie")];
        let rows = arrange(next_up, news, rated, Vec::new());
        assert_eq!(rows.featured.unwrap().id, "a");
        assert!(rows.resume.is_empty());
        let recent: Vec<_> = rows
            .recent
            .iter()
            .map(|(s, n)| (s.id.as_str(), n.as_deref()))
            .collect();
        assert_eq!(recent, [("lain", Some("2 new episodes")), ("new", None)]);
        // `other` has no rating, so nothing is left for the last row.
        assert!(rows.rated.is_empty());
    }

    #[test]
    fn genres_read_as_words() {
        assert_eq!(genre_label("science-fiction"), "Science fiction");
        assert_eq!(genre_label(""), "");
    }
}
