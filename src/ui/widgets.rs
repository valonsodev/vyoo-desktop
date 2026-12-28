//! Cards and the app header shared by the browsing screens.

use crate::api::{Entry, Quality, Show};
use crate::state::{Route, Section, use_ctx};
use crate::ui::card_menu::*;
use crate::ui::icons::*;
use crate::ui::nav::*;
use crate::ui::search::*;
use zgui::geom::{DevicePx, Point};
use zgui::prelude::*;
use zgui::reactive::UnsyncCallback;
use zgui::view::{ScrollBehavior, ScrollTarget, current_host};
use zgui::view::view::AnyView;
use zgui::vocab::AriaCurrent;
use zgui_ui::prelude::*;

/// Where an entry's play button goes, if it has a video.
pub fn watch_route(entry: &Entry) -> Option<Route> {
    entry.videos.first().map(|v| Route::Watch {
        slug: v.slug.clone(),
    })
}

/// `1h 05m` or `42 min`.
pub fn duration_label(minutes: f64) -> String {
    let minutes = minutes.round() as i64;
    if minutes >= 60 {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

/// How long is left of an entry the user started, such as `18 min left`.
pub fn time_left(entry: &Entry) -> Option<String> {
    let percent = entry.percent();
    if percent <= 0.5 || percent >= 95.0 {
        return None;
    }
    let runtime = entry.runtime.filter(|r| *r > 0.0)?;
    let left = (runtime * (100.0 - percent) / 100.0).max(1.0);
    Some(format!("{} left", duration_label(left)))
}

/// The watched part of a video, as a hairline along the bottom edge of its artwork.
pub fn progress_bar(percent: f64) -> impl IntoView {
    view! {
        box(class = "progress") {
            box(class = "progress__fill", style:width = format!("{:.1}%", percent.clamp(2.0, 100.0)))
        }
    }
}

/// A poster with the title and year below it. `note` replaces the year, as in `13 new episodes`.
#[component]
pub fn PosterCard(
    show: Show,
    #[prop(optional, into)] note: Option<String>,
) -> impl IntoView {
    let ctx = use_ctx();
    let original = show.poster(true).cloned();
    let translated = show.poster(false).cloned();
    let src = Memo::new(move |_| {
        let poster = if ctx.prefer_original_images() { &original } else { &translated };
        poster.as_ref().map(|image| ctx.api.with_value(|api| api.image_url(image, Quality::Medium)))
    });
    let initial = show.name.chars().next().unwrap_or('?').to_string();
    let status = show.watch_status.clone().unwrap_or_default();
    let current = RwSignal::new(status.status.unwrap_or_default());
    let watched = move || current.with(|s| s == "completed");
    let percent = status.percent.unwrap_or(0.0);
    let started = move || !watched() && percent > 0.5 && percent < 95.0;
    let kind = match show.kind.as_str() {
        "collection" => "Collection",
        "serie" => "Series",
        _ => "Movie",
    };
    let has_note = note.is_some();
    let meta = note.unwrap_or_else(|| show.years().unwrap_or_default());
    let has_meta = !meta.is_empty();
    let route = Route::Details {
        kind: show.kind.clone(),
        slug: show.slug.clone(),
    };
    let label = show.name.clone();
    // What the artwork and the line below the title show, as words.
    let mut said = vec![kind.to_string()];
    // An airing series shows `2013 – `, which a screen reader reads as a bare dash.
    said.extend(Some(meta.clone()).filter(|m| !m.is_empty()).map(|m| match m.strip_suffix(" – ") {
        Some(start) => format!("since {start}"),
        None => m.replace(" – ", " to "),
    }));
    let description = move || {
        let mut said = said.clone();
        if watched() {
            said.push("watched".to_string());
        } else if started() {
            said.push(format!("{percent:.0}% watched"));
        }
        said.join(", ")
    };
    let name = show.name.clone();
    let card = view! {
        control(
            class = "poster-card",
            tabindex = Focus::Sequential,
            a11y:role = Role::Link,
            a11y:label = label,
            a11y:description = description,
            on:click = move |_| ctx.go(route.clone())
        ) {
            box(class = "poster") {
                if move || src.get().is_some() {
                    {move || view! { image(class = "poster__img", src = src.get()) }}
                } else {
                    box(class = "poster__fallback") {
                        text(class = "poster__initial") {{initial.clone()}}
                    }
                }
                Show(when = started) {
                    {progress_bar(percent)}
                }
            }
            text(class = "poster-card__title") {{name}}
            row(class = "card-meta") {
                if move || has_meta {
                    text(class = "card-meta__item", class:card-meta__note = move || has_note) {{meta.clone()}}
                }
                text(class = "card-meta__item card-meta__kind") {{kind}}
                spacer()
                Show(when = watched) {
                    row(class = "card-meta__watched") {
                        vector(class = "icon icon--xs", prop:svg = ICON_CHECK)
                    }
                }
            }
        }
    };
    view! { ShowMenu(show = show, status = current) { {card} } }
}

/// A collection as a wide picture with its name set on it.
#[component]
pub fn CollectionCard(show: Show) -> impl IntoView {
    let ctx = use_ctx();
    let art = [false, true].map(|original| {
        show.backdrop(original)
            .cloned()
            .map(|image| ctx.api.with_value(|api| api.image_url(&image, Quality::Medium)))
    });
    let src = Memo::new(move |_| art[usize::from(ctx.prefer_original_images())].clone());
    let route = Route::Details {
        kind: show.kind.clone(),
        slug: show.slug.clone(),
    };
    let name = show.name.trim_end_matches(" Collection").trim_end_matches(" Franchise").to_owned();
    view! {
        control(
            class = "collection-card",
            tabindex = Focus::Sequential,
            a11y:role = Role::Link,
            a11y:label = show.name.clone(),
            a11y:description = "Collection",
            on:click = move |_| ctx.go(route.clone())
        ) {
            if move || src.get().is_some() {
                {move || view! { image(class = "collection-card__img", src = src.get()) }}
            }
            box(class = "collection-card__shade")
            text(class = "collection-card__name") {{name}}
        }
    }
}

/// A wide thumbnail for an episode or movie, with watch progress. In Continue watching, `changed`
/// runs once its menu has changed what there is to continue; without it, the card is in a history.
#[component]
pub fn EntryCard(
    entry: Entry,
    #[prop(optional)] changed: Option<UnsyncCallback<()>>,
) -> impl IntoView {
    let ctx = use_ctx();
    let thumbnail = entry.thumbnail.clone();
    let original = entry.show.as_ref().and_then(|show| show.thumbnail(true)).cloned();
    let translated = entry.show.as_ref().and_then(|show| show.thumbnail(false)).cloned();
    let src = Memo::new(move |_| {
        let show_thumb = if ctx.prefer_original_images() { &original } else { &translated };
        thumbnail.as_ref().or(show_thumb.as_ref())
            .map(|image| ctx.api.with_value(|api| api.image_url(image, Quality::Medium)))
    });
    let show_name = entry.show.as_ref().map(|s| s.name.clone());
    let title = show_name.clone().unwrap_or_else(|| entry.title());
    let number = entry.number_label().filter(|_| show_name.is_some()).unwrap_or_default();
    let has_number = !number.is_empty();
    let subtitle = match &show_name {
        Some(_) if entry.kind != "movie" => entry.title(),
        _ => String::new(),
    };
    let has_subtitle = !subtitle.is_empty();
    let left = time_left(&entry)
        .or_else(|| entry.runtime.filter(|r| *r > 0.0).map(duration_label))
        .unwrap_or_default();
    let percent = entry.percent();
    let description = [number.clone(), subtitle.clone(), left.clone()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let target = watch_route(&entry).or_else(|| {
        entry.show.as_ref().map(|s| Route::Details {
            kind: s.kind.clone(),
            slug: s.slug.clone(),
        })
    });
    let watched = RwSignal::new(percent >= 95.0);
    let card = view! {
        control(
            class = "entry-card",
            tabindex = Focus::Sequential,
            a11y:role = Role::Link,
            a11y:label = title.clone(),
            a11y:description = description,
            on:click = move |_| {
                if let Some(r) = target.clone() {
                    ctx.go(r);
                }
            }
        ) {
            box(class = "thumb") {
                if move || src.get().is_some() {
                    {move || view! {image(class = "thumb__img", src = src.get())}}
                }
                box(class = "thumb__play") {
                    vector(class = "icon", prop:svg = ICON_PLAY)
                }
                if move || percent > 0.5 {
                    {progress_bar(percent)}
                }
            }
            text(class = "entry-card__title") {{title}}
            row(class = "card-meta") {
                if move || has_number {
                    text(class = "card-meta__number") {{number.clone()}}
                }
                if move || has_subtitle {
                    text(class = "card-meta__item card-meta__grow") {{subtitle.clone()}}
                }
                text(class = "card-meta__item card-meta__left") {{left}}
            }
        }
    };
    match changed {
        Some(changed) => AnyView::new(view! {
            EntryMenu(entry = entry, place = MenuFor::Home, watched = watched, changed = changed) { {card} }
        }),
        None => AnyView::new(view! {
            EntryMenu(entry = entry, place = MenuFor::History, watched = watched) { {card} }
        }),
    }
}

/// How far a started episode or movie is: which one, a bar, and the time left.
pub fn watch_line(entry: &Entry) -> AnyView {
    let movie = entry.kind == "movie";
    let number = entry.number_label().unwrap_or_default();
    let name = if movie { String::new() } else { entry.name.clone().unwrap_or_default() };
    let left = time_left(entry);
    let started = left.is_some();
    let left = left.unwrap_or_default();
    let has_title = !(number.is_empty() && name.is_empty());
    let percent = entry.percent().clamp(2.0, 100.0);
    if !has_title && !started {
        return AnyView::new(());
    }
    AnyView::new(view! {
        column(class = "watch-line") {
            if move || has_title {
                row(class = "watch-line__title") {
                    text(class = "watch-line__number") {{number.clone()}}
                    text(class = "watch-line__name") {{name.clone()}}
                }
            }
            if move || started {
                row(class = "watch-line__progress") {
                    box(class = "watch-line__track") {
                        box(class = "progress__fill", style:width = format!("{percent:.1}%"))
                    }
                    text(class = "watch-line__left") {{left.clone()}}
                }
            }
        }
    })
}

/// The bar at the top of the browsing screens: the app's two places, search and the account.
#[component]
pub fn Header() -> impl IntoView {
    let ctx = use_ctx();
    let search_field = ctx.search_field;
    // Typing the first letters of a search opens the Library, whose header is a new one: put the
    // caret back at the end of the text there.
    let refocus = zgui::reactive::RenderEffect::new(move |_| {
        let Some(field) = search_field.get() else { return };
        // The old header's field may still be bound when this header is built.
        if ctx.keep_search_focus.get_untracked().is_some_and(|old| old != field) {
            ctx.keep_search_focus.set(None);
            search_field.focus();
            let end = ctx.search.with_untracked(String::len);
            search_field.set_selection(end..end);
        }
    });
    on_cleanup_local(move || drop(refocus));
    // The empty search offers recent searches and genres for as long as the keyboard is in it or
    // in what it offers. Closing it by hand lasts until the keyboard has been elsewhere.
    let search_box = NodeRef::new();
    let host = StoredValue::new_local(current_host());
    let inside = Memo::new(move |_| {
        let focused = host.with_value(|host| host.as_ref().map(|host| host.focused())).and_then(|f| f.get());
        focused.is_some_and(|node| search_box.contains(node))
    });
    let closed = RwSignal::new(false);
    let reopen = zgui::reactive::RenderEffect::new(move |_| {
        if !inside.get() {
            closed.set(false);
        }
    });
    on_cleanup_local(move || drop(reopen));
    let offering = Memo::new(move |_| inside.get() && !closed.get() && ctx.search.with(String::is_empty));
    let tab = move |section: Section, label: &'static str| {
        view! {
            control(
                class = "nav-tab",
                class:nav-tab-active = move || ctx.section.get() == section,
                tabindex = Focus::Sequential,
                a11y:role = Role::Link,
                a11y:label = label,
                a11y:current = move || if ctx.section.get() == section { AriaCurrent::Page } else { AriaCurrent::False },
                on:click = move |_| ctx.open_section(section)
            ) {
                text(class = "nav-tab__label") {{label}}
                box(class = "nav-tab__bar")
            }
        }
    };
    view! {
        row(class = "header", node_ref = ctx.header) {
            text(class = "brand", a11y:hidden = true) {"vyoo"}
            row(class = "nav-tabs", a11y:role = Role::Navigation, a11y:label = "Sections") {
                {tab(Section::Home, "Home")}
                {tab(Section::Library, "Library")}
            }
            spacer()
            row(
                class = "search",
                node_ref = search_box,
                on:key_down = move |ev| {
                    if ev.key == Key::Named(NamedKey::Enter) && search_field.contains(ev.target) {
                        ctx.remember_search();
                    }
                    if ev.key == Key::Named(NamedKey::Escape) {
                        // The first Escape clears the search, the next leaves the field.
                        if ctx.search.with_untracked(String::is_empty) {
                            if let Some(node) = crate::ui::keys::first_in_page(ctx) {
                                ev.request_focus(node);
                            }
                        } else {
                            ctx.search.set(String::new());
                        }
                        ev.prevent_default();
                        ev.stop_propagation();
                    }
                }
            ) {
                Input(
                    node_ref = search_field,
                    class = "search__input",
                    value = Binding::controlled(
                        Signal::derive_local(move || ctx.search.get()),
                        move |text: String| {
                            ctx.search.set(text);
                            // A search typed on another screen opens the Library over it, so
                            // Back returns there.
                            if !matches!(ctx.route.get_untracked(), Route::Library) {
                                ctx.keep_search_focus.set(search_field.get_untracked());
                                ctx.go(Route::Library);
                            }
                        }
                    ),
                    label = "Search",
                    placeholder = "Search the library"
                )
                vector(class = "icon icon--sm search__icon", prop:svg = ICON_SEARCH)
                if move || offering.get() {
                    SearchPanel(close = move || closed.set(true))
                }
            }
            AccountNav()
        }
    }
}

/// Returns to the previous screen. Sub-pages show it at the top of their content.
#[component]
pub fn BackLink(#[prop(optional)] on_media: bool) -> impl IntoView {
    let ctx = use_ctx();
    view! {
        control(
            class = if on_media { "back-link back-link--media" } else { "back-link" },
            node_ref = ctx.back_link,
            tabindex = Focus::Sequential,
            a11y:role = Role::Button,
            a11y:label = "Back",
            on:click = move |_| ctx.back()
        ) {
            vector(class = "icon icon--sm", prop:svg = ICON_BACK)
            text(class = "back-link__label") {"Back"}
        }
    }
}

/// A heading and a horizontally scrolling row of cards, with arrows when there are more cards
/// than fit.
#[component]
pub fn Shelf(
    #[prop(into)] title: String,
    #[prop(optional, into)] detail: Option<String>,
    children: Children,
) -> impl IntoView {
    let detail = detail.unwrap_or_default();
    let has_detail = !detail.is_empty();
    let cards = NodeRef::new();
    let position = cards.observe_scroll();
    let at_start = Memo::new(move |_| position.get().offset.x.0 <= 1.0);
    let at_end = Memo::new(move |_| position.get().remaining().width.0 <= 1.0);
    let overflows = Memo::new(move |_| !at_start.get() || !at_end.get());
    // Most of a screenful, so the last card seen stays in view.
    let turn = move |direction: f32| {
        let by = direction * cards.scroll_position().scrollport.width.0 * 0.8;
        cards.scroll_to(ScrollTarget::By(Point::new(DevicePx(by), DevicePx(0.0))), ScrollBehavior::Smooth);
    };
    let arrow = move |label: &'static str, icon: &'static str, direction: f32, end: Memo<bool>| {
        view! {
            control(
                class = "shelf__arrow",
                class:shelf__arrow-end = move || end.get(),
                // The arrow keys already move along the cards.
                tabindex = Focus::Programmatic,
                a11y:role = Role::Button,
                a11y:label = label,
                a11y:disabled = move || end.get(),
                on:click = move |_| turn(direction)
            ) {
                vector(class = "icon icon--sm", prop:svg = icon)
            }
        }
    };
    view! {
        column(class = "shelf") {
            row(class = "shelf__head") {
                text(class = "shelf__title", a11y:role = Role::Heading, a11y:level = 2usize) {{title}}
                if move || has_detail {
                    text(class = "shelf__detail") {{detail.clone()}}
                }
                spacer()
                if move || overflows.get() {
                    row(class = "shelf__arrows") {
                        {arrow("Scroll back", ICON_BACK, -1.0, at_start)}
                        {arrow("Scroll on", ICON_CHEVRON_RIGHT, 1.0, at_end)}
                    }
                }
            }
            row(class = "shelf__row", node_ref = cards) {{children.into_view_once()}}
        }
    }
}

/// Puts the caret after the text a field opens holding, as a prefilled field should, once the
/// field exists. A field built with a value otherwise starts with the caret before its first
/// character.
pub fn caret_at_end(field: NodeRef) {
    let placed = zgui::reactive::RenderEffect::new(move |done: Option<bool>| {
        if done == Some(true) {
            return true;
        }
        if field.get().is_none() {
            return false;
        }
        field.set_selection(usize::MAX..usize::MAX);
        true
    });
    zgui::reactive::on_cleanup_local(move || drop(placed));
}
