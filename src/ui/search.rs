//! What the header's search offers before anything is typed: the latest searches, and the
//! library's genres to browse.

use crate::api::{Quality, Show};
use crate::state::{Ctx, Load, Route, fetch_into, use_ctx};
use crate::ui::home::genre_label;
use crate::ui::icons::HISTORY;
use crate::ui::library::GENRES;
use std::collections::HashMap;
use zgui::prelude::*;
use zgui::view::view::AnyView;
use zgui_ui_icons::prelude::*;

/// How many of the best rated titles the genres are taken from.
const GENRE_SAMPLE: u32 = 200;

/// How many genres the panel shows. The Library's filters have the others.
const SHOWN_GENRES: usize = 9;

/// A genre, with a title of it for its artwork.
#[derive(Clone, Debug, PartialEq)]
pub struct GenreTile {
    pub genre: &'static str,
    pub show: Show,
}

/// The genres of `shows`, most common first, each with the artwork of a title the others use
/// least.
fn genre_tiles(shows: &[Show]) -> Vec<GenreTile> {
    let mut genres: Vec<(&'static str, Vec<&Show>)> = GENRES
        .iter()
        .map(|genre| (*genre, shows.iter().filter(|s| s.genres.iter().any(|g| g == genre)).collect()))
        .filter(|(_, titles): &(_, Vec<_>)| !titles.is_empty())
        .collect();
    genres.sort_by_key(|(_, titles)| std::cmp::Reverse(titles.len()));
    genres.truncate(SHOWN_GENRES);
    let mut used = HashMap::<String, usize>::new();
    genres
        .into_iter()
        .map(|(genre, titles)| {
            let show = titles
                .iter()
                .min_by_key(|s| (s.backdrop(false).is_none(), used.get(&s.id).copied().unwrap_or(0)))
                .expect("a genre here has a title");
            *used.entry(show.id.clone()).or_default() += 1;
            GenreTile { genre, show: (*show).clone() }
        })
        .collect()
}

/// Shows the titles of `genre` alone in the Library.
fn open_genre(ctx: Ctx, genre: &'static str) {
    ctx.library_filters.only_genre(genre);
    ctx.library_kind.set(0);
    ctx.search.set(String::new());
    ctx.go(Route::Library);
}

/// The panel under the empty search field. `close` puts it away.
#[component]
pub fn SearchPanel<F: Fn() + Copy + 'static>(close: F) -> impl IntoView {
    let ctx = use_ctx();
    // Asked for once a session, and again after a failure.
    if !matches!(ctx.genres.get_untracked(), Load::Ready(_)) {
        fetch_into(ctx, ctx.genres, |api| {
            let shows = api.shows("-rating:themoviedatabase", None, None, GENRE_SAMPLE, false)?;
            Ok(genre_tiles(&shows.items))
        });
    }
    let has_recent = move || ctx.recent_searches.with(|r| !r.is_empty());
    view! {
        column(class = "search-panel", node_ref = ctx.search_panel, a11y:role = Role::Group, a11y:label = "Search suggestions") {
            Show(when = has_recent) {
                column(class = "search-panel__section") {
                    row(class = "search-panel__head") {
                        text(class = "search-panel__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Recent searches"}
                        spacer()
                        control(
                            class = "link-btn",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            a11y:label = "Clear recent searches",
                            on:click = move |_| ctx.set_recent_searches(Vec::new())
                        ) { text {"Clear"} }
                    }
                    row(class = "chips") {
                        for query in move || ctx.recent_searches.get(), key = |q: &String| q.clone() {
                            {recent_chip(ctx, query, close)}
                        }
                    }
                }
            }
            {move || match ctx.genres.get() {
                Load::Loading => AnyView::new(view! { row(class = "search-panel__wait") { box(class = "spinner spinner--small") } }),
                Load::Ready(tiles) if !tiles.is_empty() => AnyView::new(view! {
                    column(class = "search-panel__section") {
                        text(class = "search-panel__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Browse by genre"}
                        box(class = "genre-grid") {
                            for tile in move || tiles.clone(), key = |t: &GenreTile| t.genre {
                                {genre_tile(ctx, tile, close)}
                            }
                        }
                    }
                }),
                _ if has_recent() => AnyView::new(()),
                _ => AnyView::new(view! { text(class = "search-panel__hint") {"Type a title to search for it"} }),
            }}
        }
    }
}

fn recent_chip(ctx: Ctx, query: String, close: impl Fn() + Copy + 'static) -> AnyView {
    let label = query.clone();
    let said = format!("Search {query}");
    AnyView::new(view! {
        control(
            class = "chip chip--icon",
            tabindex = Focus::Sequential,
            a11y:role = Role::Button,
            a11y:label = said,
            on:click = move |_| {
                close();
                ctx.search.set(query.clone());
                ctx.remember_search();
                ctx.go(Route::Library);
            }
        ) {
            Icon(icon = HISTORY, size = IconSize::Sm)
            text {{label}}
        }
    })
}

fn genre_tile(ctx: Ctx, tile: GenreTile, close: impl Fn() + Copy + 'static) -> AnyView {
    let src = tile
        .show
        .backdrop(false)
        .map(|i| ctx.api.with_value(|api| api.image_url(i, Quality::Low)));
    let has_src = src.is_some();
    let label = genre_label(tile.genre);
    AnyView::new(view! {
        control(
            class = "genre-tile",
            tabindex = Focus::Sequential,
            a11y:role = Role::Link,
            a11y:label = label.clone(),
            on:click = move |_| {
                close();
                open_genre(ctx, tile.genre);
            }
        ) {
            if move || has_src {
                image(class = "genre-tile__img", src = src.clone())
            }
            box(class = "genre-tile__shade")
            text(class = "genre-tile__name") {{label}}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Image;

    fn show(id: &str, genres: &[&str]) -> Show {
        Show {
            id: id.into(),
            genres: genres.iter().map(|g| g.to_string()).collect(),
            backdrop: Some(Image { id: id.into() }),
            ..Show::default()
        }
    }

    #[test]
    fn genres_are_most_common_first_with_different_artwork() {
        let shows = [show("a", &["fantasy", "comedy"]), show("b", &["comedy"]), show("c", &["unheard-of"])];
        let tiles = genre_tiles(&shows);
        let shown: Vec<_> = tiles.iter().map(|t| (t.genre, t.show.id.as_str())).collect();
        // Comedy takes `a`, the only title Fantasy has, so Fantasy shows it too.
        assert_eq!(shown, [("comedy", "a"), ("fantasy", "a")]);
        let shows = [show("a", &["comedy", "drama"]), show("b", &["comedy", "drama"])];
        let used: Vec<_> = genre_tiles(&shows).into_iter().map(|t| t.show.id).collect();
        assert_eq!(used, ["a", "b"]);
    }
}
