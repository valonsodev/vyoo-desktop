//! One movie, serie or collection.

use super::detail_actions::*;
use crate::api::{CollectionRef, Credit, Entry, Quality, Season, Show};
use crate::state::{Load, Route, fetch, fetch_again, fetch_then, use_ctx};
use zgui::reactive::UnsyncCallback;
use crate::ui::card_menu::*;
use crate::ui::icons::*;
use crate::ui::home::genre_label;
use crate::ui::parts::{open_url, page_error};
use crate::ui::widgets::*;
use zgui_ui_icons::prelude::*;
use zgui::prelude::*;
use zgui::view::view::AnyView;

#[component]
pub fn Details(kind: String, slug: String) -> impl IntoView {
    let ctx = use_ctx();
    let wanted = (kind.clone(), slug.clone());
    let (show, again) = fetch_again(ctx, move |api| api.show(&wanted.0, &wanted.1));
    // The season picked here before wins over the one the history suggests.
    let picked = ctx.picked_seasons.with_value(|seasons| seasons.get(&slug).copied());
    let active_season = RwSignal::new_local(picked);

    view! {
        column(class = "screen") {
            Header()
            column(class = "scroll", node_ref = ctx.page_scroll) {
                {move || match show.get() {
                    Load::Loading => AnyView::new(view! {
                        row(class = "empty") { box(class = "spinner") }
                    }),
                    Load::Failed(e) => AnyView::new(view! {
                        column(class = "library") {
                            {page_error("Could not load this title", e, Some(again))}
                        }
                    }),
                    Load::Ready(item) => AnyView::new(view! {
                        ShowPage(show = item, loaded = show, active_season = active_season)
                    }),
                }}
            }
        }
    }
}

#[component]
fn ShowPage(
    show: Show,
    loaded: RwSignal<Load<Show>>,
    active_season: RwSignal<Option<i64>, LocalStorage>,
) -> impl IntoView {
    let ctx = use_ctx();
    use_window().set_title(format!("{} — Vyoo", show.name));
    let api = ctx.api();
    let art = [false, true].map(|original| {
        (
            show.backdrop(original).map(|i| api.image_url(i, Quality::High)),
            show.logo(original).map(|i| api.image_url(i, Quality::Medium)),
        )
    });
    let art = Memo::new(move |_| art[usize::from(ctx.prefer_original_images())].clone());
    let has_account = ctx.api().token().is_some();

    let kind_label = match show.kind.as_str() {
        "movie" => "Movie",
        "serie" => "Series",
        _ => "Collection",
    };
    let mut facts = vec![kind_label.to_string()];
    if let Some(y) = show.years() {
        facts.push(y);
    }
    if let Some(r) = show.runtime.filter(|r| *r > 0.0) {
        facts.push(duration_label(r));
    }
    if show.kind == "serie"
        && let Some(n) = show.entries_count
    {
        facts.push(format!("{n} episodes"));
    }
    let rating = show.score().map(|r| format!("{r:.0}%"));
    let has_rating = rating.is_some();
    let facts_label = facts
        .iter()
        .cloned()
        .chain(rating.iter().map(|r| format!("rated {r}")))
        .collect::<Vec<_>>()
        .join(", ")
        .replace(" – ", " to ");

    // What the main button plays: the movie, or the serie's next unwatched entry.
    let (play_route, play_label) = match show.kind.as_str() {
        "movie" => {
            let slug = show
                .videos
                .as_ref()
                .and_then(|v| v.first())
                .map(|v| v.slug.clone());
            let resumed = show
                .watch_status
                .as_ref()
                .and_then(|w| w.percent)
                .is_some_and(|p| p > 0.5 && p < 95.0);
            (
                slug.map(|slug| Route::Watch { slug }),
                if resumed { "Resume" } else { "Play" }.to_string(),
            )
        }
        "serie" => {
            let entry = show.next_entry.as_deref().or(show.first_entry.as_deref());
            let label = match entry {
                Some(e) => match e.number_label() {
                    Some(n) if e.percent() > 0.5 => format!("Resume {n}"),
                    Some(n) => format!("Play {n}"),
                    None => "Play".into(),
                },
                None => "Play".into(),
            };
            (entry.and_then(watch_route), label)
        }
        _ => (None, String::new()),
    };
    let can_play = play_route.is_some();
    // Which episode the button plays, and how much of it is left.
    let next_up = match show.kind.as_str() {
        "serie" => show.next_entry.as_deref().or(show.first_entry.as_deref()).filter(|_| can_play),
        _ => None,
    };
    let line = next_up.map(watch_line);
    // The line above the button names the episode.
    let play_text = if play_label.starts_with("Resume") { "Resume" } else { "Play" };
    let play_route = StoredValue::new_local(play_route);

    let tagline = show.tagline.clone().unwrap_or_default();
    let has_tagline = !tagline.is_empty();
    let description = show.description.clone().unwrap_or_else(|| "No description yet.".into());
    // The first few tags say enough; the rest wait behind More.
    let tags: Vec<String> = show.tags.iter().take(24).cloned().collect();
    let has_tags = !tags.is_empty();
    let hidden_tags = tags.len().saturating_sub(SHOWN_TAGS);
    let all_tags = RwSignal::new(false);
    let tags = StoredValue::new_local(tags);
    let kind = show.kind.clone();
    let slug = show.slug.clone();
    let movie_videos = show.videos.clone().unwrap_or_default();
    let first_video = movie_videos.first().map(|v| v.slug.clone());
    let has_movie_videos = kind == "movie" && !movie_videos.is_empty();
    let download_videos = StoredValue::new(movie_videos.clone());
    let actions = StoredValue::new_local((kind.clone(), slug.clone(), show.name.clone()));
    let is_admin = Signal::derive_local(move || {
        ctx.account
            .with(|account| account.as_ref().is_some_and(|account| account.is_admin()))
    });
    let editable_watch_status = has_account && matches!(kind.as_str(), "movie" | "serie");
    let history_season = show
        .next_entry
        .as_ref()
        .and_then(|entry| (entry.percent() > 0.0).then(|| entry.season_number.unwrap_or(0)));
    let watch_status = show.watch_status.clone();
    let name = show.name.clone();
    let show_name = show.name.clone();
    let collection = show.collection.clone();
    let genre = show.genres.first().cloned();
    let self_id = show.id.clone();
    let has_credits = kind != "collection";
    let fact_rows = fact_rows(&show);

    view! {
        column(class = "show") {
            box(class = "backdrop") {
                if move || art.with(|a| a.0.is_some()) {
                    {move || view! { image(class = "backdrop__img", src = art.get().0) }}
                }
                box(class = "backdrop__shade")
                box(class = "backdrop__fade")
                row(class = "backdrop__top") { BackLink(on_media = true) }
                column(class = "backdrop__body") {
                    {move || match art.get().1 {
                        Some(src) => AnyView::new(view! { image(class = "show__logo", src = src, a11y:role = Role::Heading, a11y:level = 1usize, a11y:label = name.clone()) }),
                        None => AnyView::new(view! { text(class = "show__title", a11y:role = Role::Heading, a11y:level = 1usize) {{name.clone()}} }),
                    }}
                    row(class = "facts", a11y:role = Role::Label, a11y:value = facts_label.clone()) {
                        for fact in move || facts.clone(), key = |f: &String| f.clone() {
                            text(class = "facts__item") {{fact}}
                        }
                        if move || has_rating {
                            text(class = "facts__item facts__rating") {{rating.clone().unwrap_or_default()}}
                        }
                    }
                    if move || has_tagline {
                        text(class = "show__tagline") {{tagline.clone()}}
                    }
                    {line}
                    row(class = "show__actions") {
                        if move || can_play {
                            control(
                                class = "btn btn--primary btn--large",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                on:click = move |_| {
                                    if let Some(r) = play_route.get_value() {
                                        ctx.go(r);
                                    }
                                },
                                a11y:label = play_label.clone()
                            ) {
                                vector(class = "icon icon--sm", prop:svg = ICON_PLAY)
                                text {{play_text}}
                            }
                        }
                        if move || editable_watch_status {
                            WatchStatusControl(
                                kind = actions.with_value(|(kind, _, _)| kind.clone()),
                                slug = actions.with_value(|(_, slug, _)| slug.clone()),
                                status = watch_status.clone(),
                                loaded = loaded
                            )
                        }
                        if move || has_movie_videos {
                            DownloadButton(name = actions.with_value(|(_, _, name)| name.clone()), videos = download_videos.get_value(), large = true)
                        }
                        ShowActions(
                            kind = actions.with_value(|(kind, _, _)| kind.clone()),
                            slug = actions.with_value(|(_, slug, _)| slug.clone()),
                            name = actions.with_value(|(_, _, name)| name.clone()),
                            videos = movie_videos,
                            admin = is_admin,
                            loaded = loaded
                        )
                    }
                }
            }
            row(class = "show__body") {
                column(class = "show__main") {
                    column(class = "overview") {
                        text(class = "overview__text", a11y:role = Role::Paragraph) {{description}}
                        if move || has_tags {
                            row(class = "tags") {
                                for tag in move || {
                                    let all = all_tags.get();
                                    tags.with_value(|t| t.iter().take(if all { t.len() } else { SHOWN_TAGS }).cloned().collect::<Vec<_>>())
                                }, key = |t: &String| t.clone() {
                                    text(class = "tag-word") {{tag}}
                                }
                                if move || hidden_tags > 0 && !all_tags.get() {
                                    control(
                                        class = "tag-more",
                                        tabindex = Focus::Sequential,
                                        a11y:role = Role::Button,
                                        a11y:label = format!("Show {hidden_tags} more tags"),
                                        on:click = move |_| all_tags.set(true)
                                    ) {
                                        text {{format!("{hidden_tags} more")}}
                                    }
                                }
                            }
                        }
                    }
                    {match kind.as_str() {
                        "serie" => AnyView::new(view! {
                            column(class = "serie-sections") {
                                Episodes(serie = slug.clone(), show_name = show_name.clone(), history_season = history_season, active = active_season)
                                Extras(serie = slug.clone())
                            }
                        }),
                        "collection" => AnyView::new(view! { CollectionShows(slug = slug.clone()) }),
                        _ => AnyView::new(()),
                    }}
                    if move || has_credits {
                        Credits(kind = kind.clone(), slug = slug.clone())
                    }
                    {collection.clone().map(|c| AnyView::new(view! { PartOf(collection = c) })).unwrap_or_else(|| AnyView::new(()))}
                    {genre.clone().map(|g| AnyView::new(view! { MoreLikeThis(genre = g, exclude = self_id.clone()) })).unwrap_or_else(|| AnyView::new(()))}
                }
                column(class = "show__aside") {
                    column(class = "fact-list") {
                        for row in move || fact_rows.clone(), key = |r: &(&'static str, String)| r.0 {
                            column(class = "fact", a11y:role = Role::Label, a11y:value = format!("{}: {}", row.0, row.1)) {
                                text(class = "fact__label") {{row.0}}
                                text(class = "fact__value") {{row.1}}
                            }
                        }
                        {studio_links(&show)}
                    }
                    {external_links(&show.external_id)}
                    {first_video.clone().map(|v| AnyView::new(view! { FileFacts(slug = v) })).unwrap_or_else(|| AnyView::new(()))}
                }
            }
        }
    }
}

/// How many tags show before More.
const SHOWN_TAGS: usize = 8;

/// Label and value pairs for the side column, leaving out what Kyoo does not know.
fn fact_rows(show: &Show) -> Vec<(&'static str, String)> {
    let date = |d: &Option<String>| d.as_deref().map(long_date);
    let mut rows = Vec::new();
    match show.kind.as_str() {
        "movie" => rows.extend(date(&show.air_date).map(|d| ("Released", d))),
        // A collection's dates and original title are those of one of its movies.
        "collection" => {}
        _ => {
            rows.extend(date(&show.start_air).map(|d| ("First aired", d)));
            if show.status.as_deref() != Some("airing") {
                rows.extend(
                    date(&show.end_air)
                        .filter(|_| show.end_air != show.start_air)
                        .map(|d| ("Last aired", d)),
                );
            }
        }
    }
    if let Some(status) = show.status.as_deref() {
        let label = match status {
            "finished" => "Finished",
            "airing" => "Airing",
            "planned" => "Planned",
            other => other,
        };
        rows.push(("Status", label.to_string()));
    }
    if let Some(r) = show.runtime.filter(|r| *r > 0.0) {
        let what = if show.kind == "serie" { "Episode length" } else { "Runtime" };
        rows.push((what, duration_label(r)));
    }
    if show.kind == "serie"
        && let (Some(all), Some(have)) = (show.entries_count, show.available_count)
    {
        rows.push(("In your library", format!("{have} of {all} episodes")));
    }
    for (source, score) in &show.rating {
        if *score > 0.0 {
            rows.push(("Rating", format!("{score:.0}% on {}", provider_name(source))));
            break;
        }
    }
    if !show.genres.is_empty() {
        rows.push((
            "Genres",
            show.genres.iter().map(|g| genre_label(g)).collect::<Vec<_>>().join(", "),
        ));
    }
    if let Some(original) = show.original.as_ref().filter(|_| show.kind != "collection") {
        if let Some(n) = original.name.as_ref().filter(|n| **n != show.name) {
            let latin = original.latin_name.as_ref().map(|l| format!(" ({l})")).unwrap_or_default();
            rows.push(("Original title", format!("{n}{latin}")));
        }
        if let Some(language) = original.language.as_deref() {
            rows.push(("Original language", language_name(language)));
        }
    }
    rows
}

/// `2024-12-20` as `20 December 2024`.
pub fn long_date(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ];
    let mut parts = iso.get(..10).unwrap_or(iso).split('-');
    match (parts.next(), parts.next().and_then(|m| m.parse::<usize>().ok()), parts.next().and_then(|d| d.parse::<u32>().ok())) {
        (Some(y), Some(m @ 1..=12), Some(d)) => format!("{d} {} {y}", MONTHS[m - 1]),
        _ => iso.to_owned(),
    }
}

/// `subrip` as `SRT`, `hevc` as `HEVC`.
fn codec_name(codec: &str) -> String {
    match codec {
        "subrip" => "SRT".into(),
        "hdmv_pgs_subtitle" => "PGS".into(),
        "dvd_subtitle" => "VobSub".into(),
        "mov_text" => "Timed text".into(),
        "webvtt" => "WebVTT".into(),
        "eac3" => "E-AC3".into(),
        "truehd" => "TrueHD".into(),
        other => other.to_uppercase(),
    }
}

fn provider_name(id: &str) -> String {
    match id {
        "themoviedatabase" => "TMDB".into(),
        "tvdb" => "TVDB".into(),
        "imdb" => "IMDb".into(),
        "anidb" => "AniDB".into(),
        other => other.to_owned(),
    }
}

/// A readable name for an ISO 639 code, or the code itself.
pub fn language_name(code: &str) -> String {
    let name = match code.to_ascii_lowercase().as_str() {
        "en" | "eng" => "English",
        "ja" | "jpn" => "Japanese",
        "es" | "spa" => "Spanish",
        "fr" | "fre" | "fra" => "French",
        "de" | "ger" | "deu" => "German",
        "it" | "ita" => "Italian",
        "pt" | "por" => "Portuguese",
        "ru" | "rus" => "Russian",
        "zh" | "chi" | "zho" => "Chinese",
        "ko" | "kor" => "Korean",
        "ca" | "cat" => "Catalan",
        "nl" | "dut" | "nld" => "Dutch",
        "sv" | "swe" => "Swedish",
        "pl" | "pol" => "Polish",
        "ar" | "ara" => "Arabic",
        "hi" | "hin" => "Hindi",
        "und" => "Unknown",
        _ => return code.to_uppercase(),
    };
    name.to_owned()
}

/// Buttons that open a show on the metadata providers Kyoo matched it with, under a heading.
pub fn external_links(
    ids: &std::collections::BTreeMap<String, Vec<crate::api::ExternalLink>>,
) -> AnyView {
    if !ids.values().flatten().any(|id| id.link.is_some()) {
        return AnyView::new(());
    }
    let links = provider_links(ids);
    AnyView::new(view! {
        column(class = "fact") {
            text(class = "fact__label", a11y:role = Role::Heading, a11y:level = 2usize) {"Elsewhere"}
            {links}
        }
    })
}

/// The provider links alone, in a row.
pub fn provider_links(
    ids: &std::collections::BTreeMap<String, Vec<crate::api::ExternalLink>>,
) -> AnyView {
    let links: Vec<(String, String)> = ids
        .iter()
        .filter_map(|(provider, ids)| {
            let link = ids.iter().find_map(|id| id.link.clone())?;
            Some((provider_name(provider), link))
        })
        .collect();
    if links.is_empty() {
        return AnyView::new(());
    }
    AnyView::new(view! {
        row(class = "link-row") {
            for link in move || links.clone(), key = |l: &(String, String)| l.0.clone() {
                control(
                    class = "text-link",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Link,
                    on:click = move |_| open_url(&link.1),
                    a11y:label = link.0.clone()
                ) {
                    text {{link.0.clone()}}
                    Icon(icon = OPEN_IN_NEW, size = IconSize::Sm)
                }
            }
        }
    })
}

/// The studios, each a link to what else it made.
fn studio_links(show: &Show) -> AnyView {
    let studios = show.studios.clone().unwrap_or_default();
    if studios.is_empty() {
        return AnyView::new(());
    }
    let ctx = use_ctx();
    let title = if studios.len() == 1 { "Studio" } else { "Studios" };
    AnyView::new(view! {
        column(class = "fact") {
            text(class = "fact__label") {{title}}
            column(class = "studio-links") {
                for studio in move || studios.clone(), key = |s: &crate::api::Studio| s.slug.clone() {
                    control(
                        class = "text-link",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Link,
                        on:click = move |_| ctx.go(Route::Studio { slug: studio.slug.clone() }),
                        a11y:label = studio.name.clone()
                    ) {
                        text {{studio.name.clone()}}
                    }
                }
            }
        }
    })
}

/// The movie's file: resolution, codecs, audio and subtitle tracks and size.
#[component]
fn FileFacts(slug: String) -> impl IntoView {
    let info = fetch(use_ctx(), move |api| api.media_info(&slug).map(file_rows));
    move || {
        let Load::Ready(rows) = info.get() else { return AnyView::new(()) };
        if rows.is_empty() {
            return AnyView::new(());
        }
        AnyView::new(view! {
            column(class = "fact-list fact-list--file") {
                text(class = "aside-title", a11y:role = Role::Heading, a11y:level = 2usize) {"File"}
                for row in move || rows.clone(), key = |r: &(&'static str, String)| r.0 {
                    column(class = "fact", a11y:role = Role::Label, a11y:value = format!("{}: {}", row.0, row.1)) {
                        text(class = "fact__label") {{row.0}}
                        text(class = "fact__value") {{row.1}}
                    }
                }
            }
        })
    }
}

fn file_rows(info: crate::api::MediaInfo) -> Vec<(&'static str, String)> {
    {
        let mut rows: Vec<(&'static str, String)> = Vec::new();
        for track in info.videos.iter().flatten().take(1) {
            let size = track.width.zip(track.height).map(|(w, h)| format!("{w} × {h}"));
            let codec = track.codec.as_deref().map(codec_name);
            let value = [size, codec].into_iter().flatten().collect::<Vec<_>>().join(", ");
            if !value.is_empty() {
                rows.push(("Video", value));
            }
        }
        let track_line = |t: &crate::api::TrackInfo, channels: bool| {
            let mut parts = vec![t.language.as_deref().map(language_name).unwrap_or_else(|| "Unknown".into())];
            parts.extend(t.codec.as_deref().map(codec_name));
            if channels && let Some(c) = t.channels {
                parts.push(match c { 1 => "Mono".into(), 2 => "Stereo".into(), 6 => "5.1".into(), 8 => "7.1".into(), n => format!("{n} ch") });
            }
            parts.join(", ")
        };
        let audios: Vec<String> = info.audios.iter().flatten().map(|t| track_line(t, true)).collect();
        if !audios.is_empty() {
            rows.push((if audios.len() == 1 { "Audio" } else { "Audio tracks" }, audios.join("\n")));
        }
        let subtitles: Vec<String> = info.subtitles.iter().flatten().map(|t| track_line(t, false)).collect();
        if !subtitles.is_empty() {
            rows.push(("Subtitles", subtitles.join("\n")));
        }
        if let Some(bytes) = info.size {
            rows.push(("File size", format!("{:.1} GB", bytes as f64 / 1e9)));
        }
        rows
    }
}

/// A serie's trailers, openings and other extras, hidden when it has none.
#[component]
fn Extras(serie: String) -> impl IntoView {
    let extras = fetch(use_ctx(), move |api| api.extras(&serie));
    move || match extras.get() {
        Load::Ready(list) if !list.is_empty() => {
            let count = if list.len() == 1 { "1 video".to_string() } else { format!("{} videos", list.len()) };
            AnyView::new(view! {
                Shelf(title = "Extras", detail = count) {
                    for extra in move || list.clone(), key = |e: &crate::api::Extra| e.id.clone() {
                        ExtraCard(extra = extra)
                    }
                }
            })
        }
        _ => AnyView::new(()),
    }
}

/// `behind-the-scene` as `Behind the scenes`.
pub fn extra_kind(kind: &str) -> String {
    match kind {
        "trailer" => "Trailer".into(),
        "interview" => "Interview".into(),
        "behind-the-scene" => "Behind the scenes".into(),
        "deleted-scene" => "Deleted scene".into(),
        "blooper" => "Bloopers".into(),
        _ => "Extra".into(),
    }
}

#[component]
fn ExtraCard(extra: crate::api::Extra) -> impl IntoView {
    let ctx = use_ctx();
    let src = extra
        .thumbnail
        .as_ref()
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::Medium)));
    let has_src = src.is_some();
    let kind = extra_kind(&extra.kind);
    let length = extra.runtime.filter(|r| *r > 0.0).map(duration_label).unwrap_or_default();
    let percent = extra.progress.as_ref().and_then(|p| p.percent).unwrap_or(0.0);
    let description = [kind.clone(), length.clone()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    // An extra's video carries the extra's slug, as an episode's carries the episode's.
    let route = Route::Watch { slug: extra.slug.clone() };
    view! {
        control(
            class = "entry-card",
            tabindex = Focus::Sequential,
            a11y:role = Role::Link,
            a11y:label = extra.name.clone(),
            a11y:description = description,
            on:click = move |_| ctx.go(route.clone())
        ) {
            box(class = "thumb") {
                if move || has_src {
                    image(class = "thumb__img", src = src.clone())
                }
                text(class = "thumb__badge") {{kind.clone()}}
                box(class = "thumb__play") {
                    vector(class = "icon", prop:svg = ICON_PLAY)
                }
                if move || percent > 0.5 {
                    {progress_bar(percent)}
                }
            }
            text(class = "entry-card__title") {{extra.name.clone()}}
            row(class = "card-meta") {
                text(class = "card-meta__item card-meta__grow") {{length}}
            }
        }
    }
}

/// Cast first, then crew, each with a portrait when the provider has one.
#[component]
fn Credits(kind: String, slug: String) -> impl IntoView {
    let credits = fetch(use_ctx(), move |api| api.staff(&kind, &slug));
    move || match credits.get() {
        Load::Ready(list) if !list.is_empty() => {
            let mut list = list;
            list.sort_by_key(|c| c.kind != "actor");
            AnyView::new(view! {
                Shelf(title = "Cast and crew") {
                    for credit in move || list.clone(), key = |c: &Credit| c.id.clone() {
                        PersonCard(credit = credit)
                    }
                }
            })
        }
        _ => AnyView::new(()),
    }
}

/// A crew member's job, such as `Director`.
pub fn job_label(kind: &str) -> String {
    match kind {
        "actor" => "Actor".into(),
        "director" => "Director".into(),
        "writter" | "writer" => "Writer".into(),
        "producer" => "Producer".into(),
        "music" => "Music".into(),
        other => genre_label(other),
    }
}

#[component]
fn PersonCard(credit: Credit) -> impl IntoView {
    let ctx = use_ctx();
    let src = credit
        .staff
        .image
        .as_ref()
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::Low)));
    let has_src = src.is_some();
    let initials: String = credit
        .staff
        .name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    let role = match credit.kind.as_str() {
        "actor" => credit.character.and_then(|c| c.name).unwrap_or_default(),
        other => job_label(other),
    };
    let person_label = if role.is_empty() {
        credit.staff.name.clone()
    } else {
        format!("{}, {role}", credit.staff.name)
    };
    let route = Route::Person { slug: credit.staff.slug.clone() };
    view! {
        control(
            class = "person",
            tabindex = Focus::Sequential,
            a11y:role = Role::Link,
            a11y:label = person_label,
            on:click = move |_| ctx.go(route.clone())
        ) {
            box(class = "person__photo") {
                text(class = "person__initials") {{initials}}
                if move || has_src {
                    image(class = "person__img", src = src.clone())
                }
            }
            text(class = "person__name") {{credit.staff.name.clone()}}
            text(class = "person__role") {{role}}
        }
    }
}

/// The collection a movie belongs to, as a wide link.
#[component]
fn PartOf(collection: CollectionRef) -> impl IntoView {
    let ctx = use_ctx();
    let src = collection
        .backdrop
        .as_ref()
        .or(collection.thumbnail.as_ref())
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::Medium)));
    let has_src = src.is_some();
    let route = Route::Details {
        kind: "collection".into(),
        slug: collection.slug.clone(),
    };
    let description = collection.description.clone().unwrap_or_default();
    view! {
        column(class = "shelf") {
            row(class = "shelf__head") {
                text(class = "shelf__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Part of a collection"}
            }
            control(
                class = "part-of",
                tabindex = Focus::Sequential,
                a11y:role = Role::Link,
                a11y:label = collection.name.clone(),
                on:click = move |_| ctx.go(route.clone())
            ) {
                if move || has_src {
                    image(class = "part-of__img", src = src.clone())
                }
                box(class = "part-of__shade")
                column(class = "part-of__body") {
                    text(class = "part-of__name") {{collection.name.clone()}}
                    text(class = "part-of__text") {{description}}
                }
            }
        }
    }
}

/// The best rated other titles that share the first genre.
#[component]
fn MoreLikeThis(genre: String, exclude: String) -> impl IntoView {
    let title = format!("More {}", genre_label(&genre).to_lowercase());
    let shows = fetch(use_ctx(), move |api| {
        Ok(api
            .by_genre(&genre, 24)?
            .into_iter()
            .filter(|s| s.id != exclude)
            .take(16)
            .collect::<Vec<_>>())
    });
    move || match shows.get() {
        Load::Ready(list) if !list.is_empty() => {
            let title = title.clone();
            AnyView::new(view! {
                Shelf(title = title) {
                    for show in move || list.clone(), key = |s: &Show| s.id.clone() {
                        PosterCard(show = show)
                    }
                }
            })
        }
        _ => AnyView::new(()),
    }
}

#[component]
fn CollectionShows(slug: String) -> impl IntoView {
    let ctx = use_ctx();
    let shows = fetch(ctx, move |api| api.collection_shows(&slug));
    view! {
        column(class = "shelf") {
            row(class = "shelf__head") {
                text(class = "shelf__title", a11y:role = Role::Heading, a11y:level = 2usize) {"In this collection"}
                text(class = "shelf__detail") {
                    {move || shows.with(|state| state.ready().map(|s| match s.len() {
                        1 => "1 title".to_string(),
                        n => format!("{n} titles"),
                    }).unwrap_or_default())}
                }
            }
            box(class = "grid") {
                for show in move || shows.with(|state| state.ready().cloned().unwrap_or_default()), key = |s: &Show| s.id.clone() {
                    PosterCard(show = show)
                }
            }
        }
    }
}

#[component]
fn Episodes(
    serie: String,
    show_name: String,
    history_season: Option<i64>,
    active: RwSignal<Option<i64>, LocalStorage>,
) -> impl IntoView {
    let ctx = use_ctx();
    let wanted = serie.clone();
    let (seasons, again) = fetch_again(ctx, move |api| {
        let list = api.seasons(&wanted)?;
        let recent = api
            .last_watched_season(&wanted)
            .ok()
            .flatten()
            .or(history_season);
        Ok((list, recent))
    });

    move || match seasons.get() {
        Load::Loading => AnyView::new(view! {
            row(class = "empty") { box(class = "spinner") }
        }),
        Load::Failed(error) => page_error("Could not load the seasons", error, Some(again)),
        Load::Ready((list, recent)) => {
            let initial = initial_season(&list, active.get_untracked().or(recent));
            AnyView::new(view! {
                SeasonPicker(serie = serie.clone(), show_name = show_name.clone(), seasons = list, initial = initial, active = active)
            })
        }
    }
}

/// `Cyberpunk: Edgerunners 2` on Cyberpunk: Edgerunners as `Season 2`; other names as they are.
fn season_tab_label(season: &Season, show: &str) -> String {
    let label = season.label();
    let repeats = !show.is_empty() && label.to_lowercase().starts_with(&show.to_lowercase());
    match (repeats, season.season_number) {
        (true, 0) => "Specials".into(),
        (true, n) => format!("Season {n}"),
        _ => label,
    }
}

fn initial_season(seasons: &[Season], recent: Option<i64>) -> i64 {
    let regular = seasons.iter().filter(|season| season.season_number > 0);
    recent
        .filter(|number| seasons.iter().any(|season| season.season_number == *number))
        .or_else(|| {
            regular
                .clone()
                .filter(|season| season.available_count.is_none_or(|count| count > 0))
                .map(|season| season.season_number)
                .min()
        })
        .or_else(|| regular.map(|season| season.season_number).min())
        .or_else(|| seasons.first().map(|season| season.season_number))
        .unwrap_or(1)
}

#[component]
fn SeasonPicker(
    serie: String,
    show_name: String,
    seasons: Vec<Season>,
    initial: i64,
    active: RwSignal<Option<i64>, LocalStorage>,
) -> impl IntoView {
    let ctx = use_ctx();
    let slug = StoredValue::new(serie.clone());
    let selected = RwSignal::new_local(initial);
    let has_choice = seasons.len() > 1;
    // A tab that repeats the show's name says only its number.
    let seasons: Vec<Season> = seasons
        .into_iter()
        .map(|mut season| {
            season.name = Some(season_tab_label(&season, &show_name));
            season
        })
        .collect();
    let seasons = StoredValue::new_local(seasons);
    view! {
        column(class = "shelf shelf--episodes") {
            row(class = "shelf__head") {
                text(class = "shelf__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Episodes"}
            }
            if move || has_choice {
                row(class = "tabs tabs--seasons", a11y:role = Role::TabList, a11y:label = "Season") {
                    for season in move || seasons.get_value(), key = |s: &Season| s.id.clone() {
                        control(
                            class = "tab",
                            class:tab-active = move || selected.get() == season.season_number,
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Tab,
                            a11y:selected = move || selected.get() == season.season_number,
                            on:click = move |_| {
                                active.set(Some(season.season_number));
                                ctx.picked_seasons.update_value(|seasons| {
                                    seasons.insert(slug.get_value(), season.season_number);
                                });
                                selected.set(season.season_number);
                            },
                            a11y:label = season.label()
                        ) {
                            text {{season.label()}}
                            if move || season.entries_count.is_some_and(|n| n > 0) {
                                text(class = "tab__count") {{season.entries_count.unwrap_or_default().to_string()}}
                            }
                        }
                    }
                }
            }
            {move || {
                let season = selected.get();
                view! { SeasonEntries(serie = serie.clone(), season = season) }
            }}
        }
    }
}

#[component]
fn SeasonEntries(serie: String, season: i64) -> impl IntoView {
    let ctx = use_ctx();
    let serie = StoredValue::new(serie);
    let serie_slug = serie;
    let entries = fetch(ctx, move |api| api.entries(&serie.get_value(), season));
    move || match entries.get() {
        Load::Loading => AnyView::new(view! {
            row(class = "empty") { box(class = "spinner") }
        }),
        Load::Failed(error) => AnyView::new(view! {
            column(class = "empty") { text(class = "empty__detail") {{error}} }
        }),
        Load::Ready(list) if list.is_empty() => AnyView::new(view! {
            column(class = "empty") { text(class = "empty__detail") {"No episodes in this season"} }
        }),
        Load::Ready(list) => {
            let serie = serie.get_value();
            let reload = UnsyncCallback::new(move |()| {
                let serie = serie.clone();
                fetch_then(ctx, move |api| api.entries(&serie, season), move |result| {
                    if let Load::Ready(list) = result {
                        let _ = entries.try_set(Load::Ready(list));
                    }
                });
            });
            AnyView::new(view! {
                SeasonTools(serie = serie_slug.get_value(), season = season, entries = list.clone(), on_marked = reload)
                column(class = "episodes") {
                    // Keyed on the progress too, so a row marked from elsewhere is drawn again.
                    for entry in move || list.clone(), key = |e: &Entry| (e.id.clone(), e.percent() as i64) {
                        EpisodeRow(entry = entry, changed = reload)
                    }
                }
            })
        }
    }
}

#[allow(clippy::redundant_closure)] // The view macro wants closures.
#[component]
fn EpisodeRow(entry: Entry, changed: UnsyncCallback<()>) -> impl IntoView {
    let ctx = use_ctx();
    let src = entry
        .thumbnail
        .as_ref()
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::Low)));
    let has_src = src.is_some();
    let route = watch_route(&entry);
    let available = route.is_some();
    let initial_percent = entry.percent();
    let watched = RwSignal::new(initial_percent >= 95.0);
    // Marking an episode from its row shows at once, before the season is reloaded.
    let percent = move || match (watched.get(), initial_percent >= 95.0) {
        (true, false) => 100.0,
        (false, true) => 0.0,
        _ => initial_percent,
    };
    let number = match (entry.kind.as_str(), entry.episode_number, entry.number) {
        ("episode", Some(n), _) => n.to_string(),
        ("special", _, Some(n)) => format!("SP{n}"),
        _ => String::new(),
    };
    let mut base = Vec::new();
    if let Some(d) = entry.air_date.as_deref() {
        base.push(long_date(d));
    }
    let left = StoredValue::new(time_left(&entry));
    let runtime = StoredValue::new(entry.runtime.filter(|r| *r > 0.0).map(duration_label));
    let base = StoredValue::new(base);
    let download = StoredValue::new(entry.videos.first().map(|v| v.slug.clone()));
    let meta = move || {
        let mut meta = base.get_value();
        let watched = watched.get();
        // Time left only means something while the saved progress still stands.
        match left.get_value() {
            Some(left) if !watched && initial_percent < 95.0 => meta.push(left),
            _ => meta.extend(runtime.get_value()),
        }
        if watched {
            meta.push("Watched".into());
        }
        if !available {
            meta.push("Not in your library".into());
        }
        if let Some(state) = download.with_value(|slug| ctx.downloads.state(slug.as_deref()?)) {
            meta.push(download_label(Some(&state)));
        }
        meta
    };
    let description = entry.description.clone().unwrap_or_default();
    let title = entry.title();
    let row = view! {
            control(
                class = "episode",
                class:episode-missing = move || !available,
                class:episode-watched = move || watched.get(),
                tabindex = Focus::Sequential,
                a11y:role = Role::Link,
                a11y:label = if number.is_empty() { title.clone() } else { format!("Episode {number}: {title}") },
                a11y:description = move || meta().join(", "),
                on:click = move |_| {
                    if let Some(r) = route.clone() {
                        ctx.go(r);
                    }
                }
            ) {
                box(class = "thumb thumb--episode") {
                    if move || has_src {
                        image(class = "thumb__img", src = src.clone())
                    }
                    if move || available {
                        box(class = "thumb__play") {
                            vector(class = "icon", prop:svg = ICON_PLAY)
                        }
                    }
                    if move || percent() > 0.5 {
                        box(class = "progress") {
                            box(class = "progress__fill", style:width = move || Some(format!("{:.1}%", percent().clamp(2.0, 100.0))))
                        }
                    }
                }
                text(class = "episode__number") {{number}}
                column(class = "episode__body") {
                    text(class = "episode__title") {{title}}
                    row(class = "facts facts--small") {
                        for item in move || meta(), key = |m: &String| m.clone() {
                            text(class = "facts__item") {{item}}
                        }
                    }
                    text(class = "episode__description") {{description}}
                }
            }
    };
    if !available {
        return AnyView::new(view! { row(class = "episode-row") { {row} } });
    }
    AnyView::new(view! {
        box(class = "episode-row") {
            EntryMenu(entry = entry, place = MenuFor::Episode, watched = watched, changed = changed) { {row} }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_picker_prefers_the_last_watched_season_then_the_first_regular_season() {
        let season = |season_number| Season {
            season_number,
            ..Season::default()
        };
        let seasons = [season(0), season(3), season(1)];
        assert_eq!(initial_season(&seasons, Some(3)), 3);
        assert_eq!(initial_season(&seasons, Some(0)), 0);
        assert_eq!(initial_season(&seasons, Some(2)), 1);
        assert_eq!(initial_season(&seasons, None), 1);
        assert_eq!(initial_season(&[season(0)], None), 0);
        assert_eq!(
            initial_season(
                &[
                    Season {
                        available_count: Some(0),
                        ..season(1)
                    },
                    season(3)
                ],
                None
            ),
            3
        );
    }
}
