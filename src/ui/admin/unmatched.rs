//! Videos the scanner could not match, with the scanner's progress and a rescan button.

use super::poll;
use crate::account::perm;
use crate::admin::{self, ScanRequest, Video};
use super::match_dialog::*;
use crate::api::Page;
use crate::state::{Load, Route, fetch_scoped, use_ctx};
use crate::ui::icons::{ICON_PLAY, REFRESH};
use crate::ui::parts::loading_or_error;
use std::collections::HashMap;
use std::time::Duration;
use zgui::prelude::*;
use zgui::reactive::{Owner, RenderEffect, StoredValue, task::Task};
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;
use zgui_ui_icons::set::{status::CHECK_CIRCLE, ui::SEARCH};

fn cancel(slot: StoredValue<Option<Task>, zgui::reactive::LocalStorage>) {
    if let Some(task) = slot.try_update_value(Option::take).flatten() {
        task.cancel();
    }
}

#[component]
pub fn Unmatched() -> impl IntoView {
    let ctx = use_ctx();
    let query = RwSignal::new_local(String::new());
    let videos = RwSignal::new(Vec::<Video>::new());
    let next = RwSignal::new(None::<String>);
    let paged = RwSignal::new_local(false);
    let status = RwSignal::new(Load::<()>::Loading);
    let scans = RwSignal::new(Vec::<ScanRequest>::new());
    let first_page = StoredValue::new_local(None::<Task>);
    let more_pages = StoredValue::new_local(None::<Task>);
    let scan_status = StoredValue::new_local(None::<Task>);
    let rescanning = RwSignal::new_local(false);
    let notice = RwSignal::new_local(None::<String>);

    // Refreshes keep the list on screen, and a slow request can span several refresh ticks.
    let load_first = move |quiet: bool| {
        if quiet
            && (paged.get_untracked()
                || matches!(status.get_untracked(), Load::Loading)
                || first_page
                    .with_value(|task| task.as_ref().is_some_and(|task| !task.is_finished())))
        {
            return;
        }
        if !quiet {
            cancel(first_page);
            cancel(more_pages);
            status.set(Load::Loading);
        }
        let q = query.get_untracked();
        first_page.set_value(Some(fetch_scoped(
            ctx,
            move |api| admin::unmatched(api, &q),
            move |result: Load<Page<Video>>| match result {
                Load::Ready(page) => {
                    videos.set(page.items);
                    next.set(page.next);
                    paged.set(false);
                    status.set(Load::Ready(()));
                }
                Load::Failed(e) if !quiet => status.set(Load::Failed(e)),
                _ => {}
            },
        )));
    };
    let load_more = move || {
        let Some(url) = next.get_untracked() else {
            return;
        };
        cancel(first_page);
        next.set(None);
        paged.set(true);
        let requested_url = url.clone();
        more_pages.set_value(Some(fetch_scoped(
            ctx,
            move |api| api.page::<Video>(&requested_url),
            move |result| match result {
                Load::Ready(page) => {
                    videos.update(|v| v.extend(page.items));
                    next.set(page.next);
                }
                Load::Failed(_) => next.set(Some(url)),
                Load::Loading => {}
            },
        )));
    };
    let load_scans = move || {
        if rescanning.get_untracked()
            || scan_status.with_value(|task| task.as_ref().is_some_and(|task| !task.is_finished()))
        {
            return;
        }
        scan_status.set_value(Some(fetch_scoped(ctx, admin::scan_status, move |result| {
            if let Load::Ready(list) = result {
                scans.set(list);
            }
        })));
    };

    // Search shortly after typing stops.
    let owner = Owner::current()
        .expect("Unmatched has a component scope")
        .downgrade();
    let timers = Timers::current();
    let debounce = StoredValue::new_local(None::<zgui::view::time::TimeoutHandle>);
    let reload = RenderEffect::new(move |prev: Option<String>| {
        let q = query.get();
        cancel(first_page);
        cancel(more_pages);
        if let Some(timers) = timers.as_ref().filter(|_| prev.is_some()) {
            status.set(Load::Loading);
            let owner = owner.clone();
            debounce.set_value(Some(timers.set_timeout(
                Duration::from_millis(300),
                move || {
                    if let Some(owner) = owner.upgrade() {
                        owner.with(|| load_first(false));
                    }
                },
            )));
        } else {
            load_first(false);
        }
        q
    });
    on_cleanup_local(move || drop(reload));
    load_scans();
    poll(Duration::from_secs(5), move || {
        load_scans();
        load_first(true);
    });

    let rescan = move || {
        if rescanning.get_untracked() {
            return;
        }
        cancel(scan_status);
        rescanning.set(true);
        notice.set(None);
        fetch_scoped(ctx, admin::rescan, move |result| {
            rescanning.set(false);
            notice.set(Some(match result {
                Load::Failed(e) => e,
                _ => "Scan started.".into(),
            }));
            load_scans();
        });
    };

    let by_video = Memo::new(move |_| {
        scans.with(|list| {
            let mut map = HashMap::new();
            for request in list {
                for id in &request.videos {
                    map.insert(id.clone(), request.clone());
                }
            }
            map
        })
    });
    let progress = move || {
        let (running, pending, failed) = scans.with(|s| admin::scan_counts(s));
        let mut parts = Vec::new();
        if running > 0 {
            parts.push(format!("{running} scanning"));
        }
        if pending > 0 {
            parts.push(format!("{pending} pending"));
        }
        if failed > 0 {
            parts.push(format!("{failed} failed"));
        }
        parts.join("  ·  ")
    };
    let can_match = Memo::new(move |_| ctx.can(perm::SCANNER_ADD));
    // The files the Match dialog is open for.
    let matching = RwSignal::new(None::<Vec<Video>>);
    let match_busy = RwSignal::new(false);
    let on_matched = UnsyncCallback::new(move |ids: Vec<String>| {
        let count = ids.len();
        videos.update(|list| list.retain(|v| !ids.contains(&v.id)));
        matching.set(None);
        notice.set(Some(match count {
            1 => "Matched 1 file. The scanner is adding it.".into(),
            n => format!("Matched {n} files. The scanner is adding them."),
        }));
        load_scans();
    });

    view! {
        column(class = "page page--wide") {
            row(class = "toolbar") {
                row(class = "toolbar__search") {
                    Input(class = "field-input", value = query, label = "Search videos", placeholder = "Search video files")
                    Icon(icon = SEARCH, size = IconSize::Sm, class = "toolbar__search-icon")
                }
                spacer()
                text(class = "muted") {{progress}}
                control(
                    class = "btn",
                    class:btn-busy = move || rescanning.get(),
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| rescan(),
                    a11y:label = "Rescan library"
                ) {
                    Icon(icon = REFRESH, size = IconSize::Sm)
                    text {"Rescan library"}
                }
            }
            if move || notice.get().is_some() {
                text(class = "muted") {{move || notice.get().unwrap_or_default()}}
            }
            {move || match status.get() {
                Load::Failed(e) => loading_or_error(Some(e), move || load_first(false)),
                Load::Loading if videos.with_untracked(Vec::is_empty) => {
                    loading_or_error(None, move || load_first(false))
                }
                _ if videos.with(Vec::is_empty) => AnyView::new(view! {
                    column(class = "empty") {
                        Icon(icon = CHECK_CIRCLE, size = IconSize::Lg, class = "row-symbol")
                        text(class = "empty__title") {"All videos are matched"}
                    }
                }),
                _ => AnyView::new(view! {
                    column(class = "folders", class:grid-stale = move || status.get() == Load::Loading) {
                        for group in move || folders(&videos.get()), key = |g: &Folder| (g.path.clone(), g.videos.iter().map(|v| v.id.clone()).collect::<Vec<_>>()) {
                            {folder_view(group, by_video, can_match, matching)}
                        }
                    }
                    if move || next.get().is_some() {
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
                }),
            }}
            Dialog(open = Binding::controlled(
                Signal::derive_local(move || matching.with(Option::is_some)),
                move |open: bool| if !open { matching.set(None) }
            )) {
                DialogContent(
                    class = "detail-dialog detail-dialog-wide",
                    dismiss_control = false,
                    dismiss_on_escape = Signal::derive_local(move || !match_busy.get()),
                    dismiss_on_outside_press = Signal::derive_local(move || !match_busy.get())
                ) {
                    {move || match matching.get() {
                        Some(list) => AnyView::new(view! { MatchVideos(videos = list, busy = match_busy, on_matched = on_matched) }),
                        None => AnyView::new(()),
                    }}
                }
            }
        }
    }
}

/// The videos in one folder.
#[derive(Clone, PartialEq)]
struct Folder {
    path: String,
    videos: Vec<Video>,
}

/// Groups `videos` by the folder each file is in, folders and files in path order.
fn folders(videos: &[Video]) -> Vec<Folder> {
    let mut out: Vec<Folder> = Vec::new();
    for video in videos {
        let folder = video.path.rsplit_once('/').map_or("", |(dir, _)| dir);
        match out.iter_mut().find(|f| f.path == folder) {
            Some(found) => found.videos.push(video.clone()),
            None => out.push(Folder {
                path: folder.to_owned(),
                videos: vec![video.clone()],
            }),
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    for folder in &mut out {
        folder.videos.sort_by(|a, b| a.path.cmp(&b.path));
    }
    out
}

/// A folder's last two parts, which name the show and season or the movie, and the parts
/// above them: `/video/TV Shows/Show/Season 03` gives `Show / Season 03` and `/video/TV Shows`.
fn folder_label(path: &str) -> (String, String) {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let split = parts.len().saturating_sub(2);
    // A provider id such as ` [tvdbid-303867]` is for the scanner, not for reading.
    let shown: Vec<&str> = parts[split..]
        .iter()
        .map(|p| p.split(" [").next().unwrap_or(p).trim())
        .collect();
    (shown.join(" / "), format!("/{}", parts[..split].join("/")))
}

/// A file's name without its extension, and without the show's name when it repeats the folder's,
/// as `Show (2016) - S03E10 - Title.mkv` in `Show (2016) [tvdbid-1]` gives `S03E10 - Title`.
fn file_label(path: &str) -> String {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    // The show's folder is the one above a `Season` or `Specials` folder, or the file's own.
    let mut folders = dir.rsplit('/');
    let own = folders.next().unwrap_or("");
    let show = if own.starts_with("Season") || own == "Specials" {
        folders.next().unwrap_or("")
    } else {
        own
    };
    let show = show.split(" [").next().unwrap_or(show).trim();
    match stem.strip_prefix(show) {
        Some(rest) if !show.is_empty() && !rest.trim().is_empty() => {
            rest.trim_start_matches([' ', '-', '.', '_']).to_owned()
        }
        _ => stem.to_owned(),
    }
}

fn folder_view(
    folder: Folder,
    scans: Memo<HashMap<String, ScanRequest>>,
    can_match: Memo<bool>,
    matching: RwSignal<Option<Vec<Video>>>,
) -> AnyView {
    let (name, above) = folder_label(&folder.path);
    let several = folder.videos.len() > 1;
    let count = match folder.videos.len() {
        1 => "1 file".to_string(),
        n => format!("{n} files"),
    };
    let videos = folder.videos;
    let all = StoredValue::new(videos.clone());
    AnyView::new(view! {
        column(class = "folder") {
            row(class = "folder__head") {
                column(class = "col-main") {
                    text(class = "folder__name", a11y:role = Role::Heading, a11y:level = 2usize) {{name}}
                    text(class = "folder__path") {{above}}
                }
                text(class = "row-detail") {{count}}
                if move || several && can_match.get() {
                    control(
                        class = "text-link",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = "Match all files in this folder",
                        on:click = move |_| matching.set(Some(all.get_value()))
                    ) {
                        text {"Match all"}
                    }
                }
            }
            column(class = "table") {
                for video in move || videos.clone(), key = |v: &Video| v.id.clone() {
                    {video_row(video, scans, can_match, matching)}
                }
            }
        }
    })
}

fn video_row(
    video: Video,
    scans: Memo<HashMap<String, ScanRequest>>,
    can_match: Memo<bool>,
    matching: RwSignal<Option<Vec<Video>>>,
) -> AnyView {
    let ctx = use_ctx();
    let id = video.id.clone();
    let scan = {
        let id = id.clone();
        Memo::new(move |_| scans.with(|m| m.get(&id).cloned()))
    };
    let kind = video.guess.kind.clone();
    let has_kind = kind.is_some();
    let episodes = video.guess.episodes_label();
    let has_episodes = !episodes.is_empty();
    let version = video.version.filter(|v| *v > 1).map(|v| format!("v{v}"));
    let has_version = version.is_some();
    let this = StoredValue::new(video.clone());
    let watch = Route::Watch { slug: id };

    AnyView::new(view! {
        row(class = "table__row") {
            control(
                class = "icon-btn",
                tabindex = Focus::Sequential,
                a11y:role = Role::Link,
                a11y:label = "Play",
                on:click = move |_| ctx.go(watch.clone())
            ) {
                vector(class = "icon", prop:svg = ICON_PLAY)
            }
            column(class = "col-main") {
                text(class = "row-title", a11y:description = video.path.clone()) {{file_label(&video.path)}}
                row(class = "row-meta") {
                    text(class = "row-detail") {{video.guess.title.clone()}}
                    if move || has_kind {
                        text(class = "tag") {{kind.clone().unwrap_or_default()}}
                    }
                    if move || has_episodes {
                        text(class = "row-detail") {{episodes.clone()}}
                    }
                    if move || has_version {
                        text(class = "row-detail") {{version.clone().unwrap_or_default()}}
                    }
                    {move || match scan.get() {
                        Some(s) => {
                            let (label, class) = match s.status.as_str() {
                                "running" => ("Scanning", "tag tag--accent"),
                                "failed" => ("Failed", "tag tag--error"),
                                _ => ("Pending", "tag"),
                            };
                            AnyView::new(view! { text(class = class) {{label}} })
                        }
                        None => AnyView::new(()),
                    }}
                }
                {move || match scan.get().filter(|s| s.status == "failed").and_then(|s| s.error) {
                    Some(e) => AnyView::new(view! {
                        text(class = "row-detail") {{format!("{}: {}", e.title, e.message)}}
                    }),
                    None => AnyView::new(()),
                }}
            }
            if move || can_match.get() {
                control(
                    class = "text-link",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| matching.set(Some(vec![this.get_value()])),
                    a11y:label = "Match"
                ) {
                    text {"Match"}
                }
            }
        }
    })
}

#[cfg(test)]
mod label_tests {
    use super::*;

    #[test]
    fn names_files_by_what_is_left_after_the_show() {
        let show = "/video/TV Shows/KonoSuba - God's blessing (2016) [tvdbid-303867]";
        assert_eq!(
            file_label(&format!("{show}/Season 03/KonoSuba - God's blessing (2016) - S03E10 - Bride.mkv")),
            "S03E10 - Bride"
        );
        assert_eq!(file_label(&format!("{show}/Specials/Other name - S00E06.mkv")), "Other name - S00E06");
        assert_eq!(file_label("/video/Movies/Rip (2026)/Rip (2026).mkv"), "Rip (2026)");
        assert_eq!(
            folder_label(&format!("{show}/Season 03")),
            (
                "KonoSuba - God's blessing (2016) / Season 03".to_string(),
                "/video/TV Shows".to_string()
            )
        );
        assert_eq!(folder_label("/a"), ("a".to_string(), "/".to_string()));
    }
}
