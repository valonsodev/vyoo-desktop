use super::show_editors::*;
use crate::api::{EmbeddedVideo, Entry, MediaInfo, Show, WatchStatus};
use crate::downloads::Download;
use crate::state::{Ctx, Load, fetch, fetch_then, use_ctx};
use crate::ui::icons::{
    BOOKMARK, DELETE, DONE_ALL, DOWNLOAD, DOWNLOAD_DONE, FILE, FOLDER_OPEN, ICON_MORE, LINK,
    REFRESH, TUNE,
};
use zgui::prelude::*;
use zgui::reactive::UnsyncCallback;
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;

pub const WATCH_STATUSES: &[(&str, &str)] = &[
    ("planned", "Plan to watch"),
    ("watching", "Watching"),
    ("completed", "Completed"),
    ("rewatching", "Rewatching"),
    ("dropped", "Dropped"),
];

#[component]
pub fn WatchStatusControl(
    kind: String,
    slug: String,
    status: Option<WatchStatus>,
    loaded: RwSignal<Load<Show>>,
) -> impl IntoView {
    let ctx = use_ctx();
    let target = StoredValue::new((kind, slug));
    let current = RwSignal::new(status.and_then(|status| status.status).unwrap_or_default());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let update = move |value: &'static str| {
        if busy.get_untracked() || current.with_untracked(|current| current == value) {
            return;
        }
        error.set(None);
        busy.set(true);
        let (kind, slug) = target.get_value();
        fetch_then(
            ctx,
            move |api| {
                let status =
                    api.change_watch_status(&kind, &slug, (!value.is_empty()).then_some(value))?;
                Ok((status, api.show(&kind, &slug).ok()))
            },
            move |result| {
                if busy.try_set(false).is_some() {
                    return;
                }
                match result {
                    Load::Ready((status, show)) => {
                        current.set(status.and_then(|status| status.status).unwrap_or_default());
                        if let Some(show) = show {
                            let _ = loaded.try_set(Load::Ready(show));
                        }
                    }
                    Load::Failed(message) => error.set(Some(message)),
                    Load::Loading => {}
                }
            },
        );
    };
    view! {
        column(class = "watch-status") {
            DropdownMenu {
                DropdownMenuTrigger(
                    variant = ButtonVariant::Secondary,
                    disabled = Signal::derive_local(move || busy.get()),
                    a11y:label = "Edit watch status"
                ) {
                    Icon(icon = BOOKMARK, size = IconSize::Sm)
                    text { {move || current.with(|current| WATCH_STATUSES.iter()
                        .find(|(value, _)| value == current)
                        .map_or("Set watch status", |(_, label)| *label))} }
                }
                DropdownMenuContent {
                    MenuLabel {"Edit watch status"}
                    for status in move || WATCH_STATUSES.iter().copied(), key = |status: &(&str, &str)| status.0 {
                        MenuItem(on_select = UnsyncCallback::new(move |()| update(status.0))) {{status.1}}
                    }
                    if move || !current.with(String::is_empty) {
                        MenuSeparator()
                        MenuItem(on_select = UnsyncCallback::new(move |()| update(""))) {"Remove watch status"}
                    }
                }
            }
            if move || error.get().is_some() {
                text(class = "action-error") {{error.get().unwrap_or_default()}}
            }
        }
    }
}

#[derive(Clone)]
struct ShowTarget {
    kind: String,
    slug: String,
    loaded: RwSignal<Load<Show>>,
}

#[derive(Clone)]
enum Panel {
    Info,
    MapVideos,
    Remap,
    Delete,
}

/// The three-dot menu on a title: file info, and the admin tools.
#[component]
pub fn ShowActions(
    kind: String,
    slug: String,
    name: String,
    videos: Vec<EmbeddedVideo>,
    admin: Signal<bool, LocalStorage>,
    loaded: RwSignal<Load<Show>>,
) -> impl IntoView {
    let ctx = use_ctx();
    let name = StoredValue::new(name);
    let has_videos = !videos.is_empty();
    let videos = StoredValue::new(videos);
    let movie_or_series = kind != "collection";
    let show = StoredValue::new(ShowTarget { kind, slug, loaded });
    let panel = RwSignal::new(Panel::Delete);
    let dialog = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let notice = Notice::new();

    let refresh = move || {
        let show = show.get_value();
        fetch_then(
            ctx,
            move |api| api.refresh_show_metadata(&show.kind, &show.slug),
            move |result| match result {
                Load::Ready(()) => notice.show(false, "Metadata refresh queued".into()),
                Load::Failed(message) => notice.show(true, message),
                Load::Loading => {}
            },
        );
    };
    let delete = move || {
        if busy.get_untracked() {
            return;
        }
        let show = show.get_value();
        busy.set(true);
        fetch_then(
            ctx,
            move |api| api.delete_show(&show.kind, &show.slug),
            move |result| {
                if busy.try_set(false).is_some() {
                    return;
                }
                match result {
                    Load::Ready(()) => ctx.back(),
                    Load::Failed(message) => {
                        notice.show(true, message);
                        dialog.set(false);
                    }
                    Load::Loading => {}
                }
            },
        );
    };
    let open = move |which: Panel| {
        panel.set(which);
        dialog.set(true);
    };

    view! {
        box(class = "detail-actions") {
            if move || has_videos || admin.get() {
                DropdownMenu {
                    DropdownMenuTrigger(variant = ButtonVariant::Secondary, size = ButtonSize::Icon, a11y:label = name.with_value(|name| format!("More actions for {name}"))) {
                        vector(class = "icon", prop:svg = ICON_MORE)
                    }
                    DropdownMenuContent {
                        if move || has_videos {
                            MenuItem(on_select = UnsyncCallback::new(move |()| open(Panel::Info))) { Icon(icon = FILE, size = IconSize::Sm) "See file info" }
                        }
                        if move || admin.get() {
                            if move || has_videos {
                                MenuSeparator()
                            }
                            MenuLabel {"Admin"}
                            if move || movie_or_series {
                                MenuItem(on_select = UnsyncCallback::new(move |()| open(Panel::MapVideos))) { Icon(icon = LINK, size = IconSize::Sm) "Edit video mappings" }
                                MenuItem(on_select = UnsyncCallback::new(move |()| open(Panel::Remap))) { Icon(icon = TUNE, size = IconSize::Sm) "Remap" }
                                MenuItem(on_select = UnsyncCallback::new(move |()| refresh())) { Icon(icon = REFRESH, size = IconSize::Sm) "Refresh metadata" }
                            }
                            MenuItem(destructive = true, on_select = UnsyncCallback::new(move |()| open(Panel::Delete))) { Icon(icon = DELETE, size = IconSize::Sm) "Delete" }
                        }
                    }
                }
            }
            {notice.view()}
            Dialog(open = Binding::controlled(Signal::derive_local(move || dialog.get()), move |open| dialog.set(open))) {
                DialogContent(
                    class = "detail-dialog",
                    class:detail-dialog-wide = move || !matches!(panel.get(), Panel::Delete),
                    dismiss_control = false,
                    dismiss_on_escape = Signal::derive_local(move || !busy.get()),
                    dismiss_on_outside_press = Signal::derive_local(move || !busy.get())
                ) {
                    {move || match panel.get() {
                        Panel::Info => AnyView::new(view! { FileInfo(videos = videos.get_value()) }),
                        Panel::MapVideos => {
                            let show = show.get_value();
                            AnyView::new(view! { MapShowVideos(kind = show.kind, slug = show.slug, busy = busy, loaded = show.loaded) })
                        }
                        Panel::Remap => {
                            let show = show.get_value();
                            AnyView::new(view! { RemapShow(kind = show.kind, slug = show.slug, name = name.get_value(), busy = busy) })
                        }
                        Panel::Delete => AnyView::new(view! {
                            DialogHeader {
                                DialogTitle {{format!("Delete {}?", name.get_value())}}
                                DialogDescription {"This removes the title and its saved watch history and watch statuses from the Kyoo library."}
                            }
                            DialogFooter {
                                if move || !busy.get() {
                                    DialogClose {"Cancel"}
                                }
                                Button(
                                    variant = ButtonVariant::Destructive,
                                    disabled = Signal::derive_local(move || busy.get()),
                                    on:click = move |_| delete()
                                ) {"Delete"}
                            }
                        }),
                    }}
                }
            }
        }
    }
}

/// A short message under a control that does not move anything around it, and goes away by
/// itself after a few seconds.
#[derive(Clone, Copy)]
struct Notice {
    message: RwSignal<Option<(bool, String)>>,
    shown: StoredValue<u64>,
}

impl Notice {
    fn new() -> Self {
        Self {
            message: RwSignal::new(None),
            shown: StoredValue::new(0),
        }
    }

    fn show(self, error: bool, message: String) {
        if self.message.try_set(Some((error, message))).is_some() {
            return;
        }
        self.shown.update_value(|n| *n += 1);
        let shown = self.shown.get_value();
        zgui::reactive::spawn_local(async move {
            futures_timer::Delay::new(std::time::Duration::from_secs(if error { 8 } else { 4 })).await;
            if self.shown.try_get_value() == Some(shown) {
                let _ = self.message.try_set(None);
            }
        });
    }

    fn view(self) -> impl IntoView {
        let message = self.message;
        view! {
            if move || message.with(Option::is_some) {
                text(
                    class = "action-notice",
                    class:action-error = move || message.with(|m| m.as_ref().is_some_and(|(error, _)| *error)),
                    a11y:live = zgui::vocab::Live::Polite
                ) {
                    {move || message.get().map_or_else(String::new, |(_, message)| message)}
                }
            }
        }
    }
}

/// File info for a title's videos, picking one first when there are several.
#[component]
pub fn FileInfo(videos: Vec<EmbeddedVideo>) -> impl IntoView {
    let several = videos.len() > 1;
    let picked = RwSignal::new((!several).then(|| videos.first().map(|v| v.slug.clone())).flatten());
    let videos = StoredValue::new(videos);
    view! {
        DialogHeader { DialogTitle {"File info"} }
        {move || match picked.get() {
            Some(slug) => AnyView::new(view! {
                FileDetails(slug = slug)
                DialogFooter {
                    if move || several {
                        Button(variant = ButtonVariant::Secondary, on:click = move |_| picked.set(None)) {"Back"}
                    }
                    DialogClose {"Close"}
                }
            }),
            None => AnyView::new(view! {
                column(class = "detail-file-list") {
                    for video in move || videos.get_value(), key = |v: &EmbeddedVideo| v.slug.clone() {
                        Button(variant = ButtonVariant::Secondary, on:click = {
                            let slug = video.slug.clone();
                            move |_| picked.set(Some(slug.clone()))
                        }) {{video_label(&video)}}
                    }
                }
                DialogFooter { DialogClose {"Cancel"} }
            }),
        }}
    }
}

fn video_label(video: &EmbeddedVideo) -> String {
    video
        .path
        .as_deref()
        .and_then(|path| path.rsplit(['/', '\\']).next())
        .map_or_else(|| video.slug.clone(), str::to_owned)
}

/// An icon button with a label that shows on hover and keyboard focus.
fn tip(label: impl Fn() -> String + Copy + 'static, control: impl IntoView + 'static) -> impl IntoView {
    view! {
        Tooltip {
            TooltipTrigger { {control} }
            TooltipContent { {label} }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Active,
    Done,
    Failed,
}

/// The download of a title's videos that a button shows: one in progress, else one saved, else
/// one that failed.
fn shown_download(ctx: Ctx, videos: &[EmbeddedVideo]) -> Option<(String, Download)> {
    let states: Vec<_> = videos
        .iter()
        .filter_map(|video| ctx.downloads.state(&video.slug).map(|state| (video.slug.clone(), state)))
        .collect();
    let find = |pick: fn(&Download) -> bool| states.iter().find(|(_, state)| pick(state)).cloned();
    find(Download::active)
        .or_else(|| find(|state| matches!(state, Download::Done(_))))
        .or_else(|| states.first().cloned())
}

pub fn download_label(state: Option<&Download>) -> String {
    match state {
        None => "Download".into(),
        Some(Download::Queued) => "Waiting to download".into(),
        Some(state @ Download::Running { done, .. }) => match state.fraction() {
            Some(fraction) => format!("Downloading, {:.0}%", fraction * 100.0),
            None => format!("Downloading, {:.0} MiB", *done as f64 / 1_048_576.0),
        },
        Some(Download::Done(_)) => "Downloaded".into(),
        Some(Download::Failed(error)) => format!("Download failed, {error}. Select to retry"),
    }
}

/// A ring that fills as a download saves: a quarter turn that spins while the size is unknown.
fn ring_svg(fraction: Option<f64>) -> String {
    const R: f64 = 16.0;
    let arc = |f: f64| {
        if f >= 0.999 {
            return format!("M18 2 A{R} {R} 0 1 1 17.99 2");
        }
        let angle = std::f64::consts::TAU * f.max(0.02);
        let (x, y) = (18.0 + R * angle.sin(), 18.0 - R * angle.cos());
        format!("M18 2 A{R} {R} 0 {} 1 {x:.2} {y:.2}", u8::from(f > 0.5))
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36" fill="none" stroke-width="2.4" stroke-linecap="round"><circle cx="18" cy="18" r="{R}" stroke="currentColor" stroke-opacity="0.22"/><path d="{}" stroke="currentColor"/></svg>"#,
        arc(fraction.unwrap_or(0.25))
    )
}

/// Saves a title's video to the Downloads folder, with a ring that shows how far it has got.
/// A saved one opens its folder or is deleted, and one in progress is cancelled, from its menu.
#[component]
pub fn DownloadButton(name: String, videos: Vec<EmbeddedVideo>, #[prop(optional)] large: bool) -> impl IntoView {
    let ctx = use_ctx();
    for video in &videos {
        ctx.downloads.notice_saved(video);
    }
    let several = videos.len() > 1;
    let videos = StoredValue::new(videos);
    let name = StoredValue::new(name);
    let current = move || videos.with_value(|videos| shown_download(ctx, videos));
    let phase = Memo::new(move |_| match current().map(|(_, state)| state) {
        None => Phase::Idle,
        Some(state) if state.active() => Phase::Active,
        Some(Download::Done(_)) => Phase::Done,
        Some(_) => Phase::Failed,
    });
    let label = move || {
        let what = download_label(current().as_ref().map(|(_, state)| state));
        name.with_value(|name| format!("{what}: {name}"))
    };
    let start = move |video: EmbeddedVideo| ctx.downloads.start(ctx.api(), &video);
    let error = RwSignal::new(None::<String>);
    let icon = move || if phase.get() == Phase::Done { DOWNLOAD_DONE } else { DOWNLOAD };
    let size = ButtonSize::Icon;

    let control = move || match phase.get() {
        Phase::Idle | Phase::Failed if several => AnyView::new(view! {
            DropdownMenu {
                DropdownMenuTrigger(variant = ButtonVariant::Secondary, size = size, a11y:label = label()) {
                    Icon(icon = DOWNLOAD, size = IconSize::Sm)
                }
                DropdownMenuContent {
                    MenuLabel {"Download a version"}
                    for video in move || videos.get_value(), key = |v: &EmbeddedVideo| v.slug.clone() {
                        MenuItem(on_select = UnsyncCallback::new({
                            let video = video.clone();
                            move |()| start(video.clone())
                        })) {{video_label(&video)}}
                    }
                }
            }
        }),
        Phase::Idle | Phase::Failed => AnyView::new(view! {
            Button(
                variant = ButtonVariant::Secondary,
                size = size,
                class:dl-failed = move || phase.get() == Phase::Failed,
                a11y:label = label(),
                on:click = move |_| {
                    if let Some(video) = videos.with_value(|videos| videos.first().cloned()) {
                        start(video);
                    }
                }
            ) { Icon(icon = DOWNLOAD, size = IconSize::Sm) }
        }),
        Phase::Active => AnyView::new(view! {
            DropdownMenu {
                DropdownMenuTrigger(variant = ButtonVariant::Secondary, size = size, a11y:label = label()) {
                    Icon(icon = DOWNLOAD, size = IconSize::Sm)
                }
                DropdownMenuContent {
                    MenuLabel {{move || download_label(current().as_ref().map(|(_, state)| state))}}
                    MenuItem(destructive = true, on_select = UnsyncCallback::new(move |()| {
                        if let Some((slug, _)) = current() {
                            ctx.downloads.cancel(&slug);
                        }
                    })) { Icon(icon = DELETE, size = IconSize::Sm) "Cancel download" }
                }
            }
        }),
        Phase::Done => AnyView::new(view! {
            DropdownMenu {
                DropdownMenuTrigger(variant = ButtonVariant::Secondary, size = size, class = "dl-done", a11y:label = label()) {
                    Icon(icon = icon(), size = IconSize::Sm)
                }
                DropdownMenuContent {
                    MenuItem(on_select = UnsyncCallback::new(move |()| {
                        if let Some((_, Download::Done(path))) = current() {
                            let folder = path.parent().map(std::path::Path::to_path_buf).unwrap_or(path);
                            if let Err(e) = open::that_detached(&folder) {
                                error.set(Some(format!("Could not open {}: {e}", folder.display())));
                            }
                        }
                    })) { Icon(icon = FOLDER_OPEN, size = IconSize::Sm) "Show in folder" }
                    MenuItem(destructive = true, on_select = UnsyncCallback::new(move |()| {
                        if let Some((slug, _)) = current()
                            && let Err(e) = ctx.downloads.remove(&slug)
                        {
                            error.set(Some(format!("Could not delete the download: {e}")));
                        }
                    })) { Icon(icon = DELETE, size = IconSize::Sm) "Delete download" }
                }
            }
        }),
    };

    let control = tip(label, control);
    view! {
        box(class = "dl", class:dl-large = large) {
            {control}
            if move || phase.get() == Phase::Active {
                {move || {
                    let fraction = current().and_then(|(_, state)| state.fraction());
                    view! {
                        vector(
                            class = if fraction.is_none() { "dl__ring dl__ring-spin" } else { "dl__ring" },
                            a11y:hidden = true,
                            prop:svg = ring_svg(fraction)
                        )
                    }
                }}
            }
            if move || error.get().is_some() {
                text(class = "action-notice action-error dl__error", a11y:live = zgui::vocab::Live::Polite) {{move || error.get().unwrap_or_default()}}
            }
        }
    }
}

/// What a season offers at once: mark it watched, and download every episode of it.
// The view macro needs closures where clippy would pass the function.
#[allow(clippy::redundant_closure)]
#[component]
pub fn SeasonTools(
    serie: String,
    season: i64,
    entries: Vec<Entry>,
    on_marked: UnsyncCallback<()>,
) -> impl IntoView {
    let ctx = use_ctx();
    let videos: Vec<EmbeddedVideo> = entries
        .iter()
        .filter_map(|entry| entry.videos.first().cloned())
        .collect();
    for video in &videos {
        ctx.downloads.notice_saved(video);
    }
    let count = videos.len();
    let videos = StoredValue::new(videos);
    let all_watched = entries.iter().all(|entry| entry.percent() >= 95.0);
    let busy = RwSignal::new(false);
    let notice = Notice::new();
    let serie = StoredValue::new(serie);
    let tally = move || {
        videos.with_value(|videos| {
            let mut tally = (0usize, 0usize, 0.0f64);
            for video in videos {
                match ctx.downloads.state(&video.slug) {
                    Some(Download::Done(_)) => tally.0 += 1,
                    Some(state) if state.active() => {
                        tally.1 += 1;
                        tally.2 += state.fraction().unwrap_or(0.0);
                    }
                    _ => {}
                }
            }
            tally
        })
    };
    let active = move || tally().1 > 0;
    let all_saved = move || count > 0 && tally().0 == count;
    let label = move || {
        let (done, running, _) = tally();
        if running > 0 {
            format!("Downloading season, {done} of {} saved", done + running)
        } else if count > 0 && done == count {
            "Season downloaded".into()
        } else if done > 0 {
            format!("Download the other {} episodes", count - done)
        } else {
            "Download season".into()
        }
    };
    let fraction = move || {
        let (done, running, partial) = tally();
        let batch = done + running;
        (batch > 0).then_some((done as f64 + partial) / batch as f64)
    };
    let download = move || {
        let api = ctx.api();
        videos.with_value(|videos| {
            for video in videos {
                ctx.downloads.start(api.clone(), video);
            }
        });
    };
    let mark = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let serie = serie.get_value();
        fetch_then(
            ctx,
            move |api| api.mark_season_watched(&serie, season),
            move |result| {
                if busy.try_set(false).is_some() {
                    return;
                }
                match result {
                    Load::Ready(()) => on_marked.run(()),
                    Load::Failed(message) => notice.show(true, message),
                    Load::Loading => {}
                }
            },
        );
    };
    view! {
        row(class = "season-tools") {
            {notice.view()}
            if move || ctx.has_account() && !all_watched {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Sm,
                    disabled = Signal::derive_local(move || busy.get()),
                    on:click = move |_| mark()
                ) {
                    Icon(icon = DONE_ALL, size = IconSize::Sm)
                    "Mark season watched"
                }
            }
            if move || count > 0 {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Sm,
                    class = "season-download",
                    disabled = Signal::derive_local(all_saved),
                    a11y:label = label(),
                    on:click = move |_| { if !active() { download() } }
                ) {
                    box(class = "dl-inline") {
                        Icon(icon = if all_saved() { DOWNLOAD_DONE } else { DOWNLOAD }, size = IconSize::Sm)
                        if move || active() {
                            {move || view! { vector(class = "dl__ring dl__ring-inline", a11y:hidden = true, prop:svg = ring_svg(fraction())) }}
                        }
                    }
                    text {{label}}
                }
            }
        }
    }
}

#[component]
fn FileDetails(slug: String) -> impl IntoView {
    let info = fetch(use_ctx(), move |api| api.media_info(&slug).map(info_rows));
    view! {
        column(class = "detail-file-list") {
            {move || match info.get() {
                Load::Loading => AnyView::new(view! {text {"Loading file info…"}}),
                Load::Failed(error) => AnyView::new(view! {text(class = "action-error") {{error}}}),
                Load::Ready(rows) => AnyView::new(view! {
                    for item in move || rows.clone().into_iter().enumerate(), key = |row: &(usize, (&'static str, String))| row.0 {
                        row(class = "file-info-row") {
                            text(class = "file-info-label") {{{ let (_, (label, _)) = &item; *label }}}
                            text(class = "file-info-value") {{{ let (_, (_, value)) = item; value }}}
                        }
                    }
                }),
            }}
        }
    }
}

fn info_rows(info: MediaInfo) -> Vec<(&'static str, String)> {
    let duration = info.duration.map(|seconds| {
        let seconds = seconds.round() as u64;
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    });
    let size = info
        .size
        .map(|bytes| format!("{:.1} MiB", bytes as f64 / 1_048_576.0));
    let mut rows: Vec<_> = [
        ("File", info.path),
        ("Container", info.container),
        ("Duration", duration),
        ("Size", size),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label, value?)))
    .collect();
    for (label, tracks) in [
        ("Video", info.videos),
        ("Audio", info.audios),
        ("Subtitles", info.subtitles),
    ] {
        for track in tracks.into_iter().flatten() {
            let dimensions = track
                .width
                .zip(track.height)
                .map(|(w, h)| format!("{w} × {h}"));
            let channels = track
                .channels
                .map(|channels| format!("{channels} channels"));
            let value = [
                track.title,
                track.language,
                track.codec,
                dimensions,
                channels,
            ]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            if !value.is_empty() {
                rows.push((label, value));
            }
        }
    }
    rows
}
