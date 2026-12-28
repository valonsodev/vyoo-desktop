//! What the transcoder is serving now: who watches what, and which parts are transcoded.

use super::poll;
use crate::admin::{self, Stream, Track, Viewer};
use crate::api::Quality;
use crate::state::{Load, Route, fetch_scoped, use_ctx};
use crate::ui::icons::{ICON_PLAY, MOVIE, PEOPLE, SCREEN, TUNE};
use crate::ui::parts::*;
use std::collections::HashSet;
use std::time::Duration;
use zgui::prelude::*;
use zgui::reactive::{StoredValue, store::KeyedFields, task::Task};
use zgui::view::view::AnyView;
use zgui_ui_icons::prelude::*;

#[component]
pub fn Streams() -> impl IntoView {
    let ctx = use_ctx();
    let order = RwSignal::new(Load::<Vec<String>>::Loading);
    let streams = KeyedFields::<String, Stream>::new();
    let in_flight = StoredValue::new_local(None::<Task>);
    let refresh = move |quiet: bool| {
        if in_flight.with_value(|task| task.as_ref().is_some_and(|task| !task.is_finished())) {
            return;
        }
        in_flight.set_value(Some(fetch_scoped(ctx, admin::streams, move |result| {
            match result {
                Load::Ready(list) => {
                    let mut ids = Vec::with_capacity(list.len());
                    for stream in list {
                        let id = stream.id.clone();
                        if streams.with_untracked(&id, |current| current == &stream) != Some(true) {
                            streams.insert(id.clone(), stream);
                        }
                        ids.push(id);
                    }
                    let changed = order.with_untracked(|state| {
                        let Some(previous) = state.ready() else { return true };
                        if previous == &ids {
                            return false;
                        }
                        let present: HashSet<_> = ids.iter().collect();
                        for id in previous {
                            if !present.contains(id) {
                                streams.remove(id);
                            }
                        }
                        true
                    });
                    if changed {
                        order.set(Load::Ready(ids));
                    }
                }
                Load::Failed(e) if !quiet => order.set(Load::Failed(e)),
                _ => {}
            }
        })));
    };
    let load = move || refresh(false);
    load();
    // Keep the last list on screen while refreshing.
    poll(Duration::from_secs(5), move || refresh(true));

    view! {
        column(class = "page page--wide") {
            if move || order.with(|state| state.ready().is_some_and(|ids| !ids.is_empty())) {
                row(class = "streams") {
                    for id in move || order.with(|state| state.ready().cloned().unwrap_or_default()), key = String::clone {
                        {move || streams.with_value(&id, stream_card).unwrap_or_else(|| AnyView::new(()))}
                    }
                }
            } else {
                {move || order.with(|state| match state {
                    Load::Loading => loading_or_error(None, load),
                    Load::Failed(e) => loading_or_error(Some(e.clone()), load),
                    Load::Ready(_) => AnyView::new(view! {
                        column(class = "empty") {
                            Icon(icon = SCREEN, size = IconSize::Lg, class = "row-symbol")
                            text(class = "empty__title") {"No active streams"}
                        }
                    }),
                })}
            }
        }
    }
}

fn viewer_name(v: &Viewer) -> String {
    v.user
        .as_ref()
        .map(|u| u.username.clone())
        .unwrap_or_else(|| "Guest".into())
}

/// `m:ss` or `h:mm:ss`.
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn stream_card(stream: &Stream) -> AnyView {
    let ctx = use_ctx();
    let image = stream
        .entries
        .first()
        .and_then(|e| e.thumbnail.clone())
        .or_else(|| {
            stream
                .show
                .as_ref()
                .and_then(|s| s.thumbnail(ctx.prefer_original_images()).cloned())
        });
    let src = image.map(|i| ctx.api.with_value(|a| a.image_url(&i, Quality::Low)));
    let has_src = src.is_some();
    let title = stream.title();
    let watch = Route::Watch {
        slug: stream.id.clone(),
    };
    let duration = stream.duration;
    let duration_label = clock(duration);
    let path = stream.path.clone();

    let viewers: Vec<AnyView> = stream
        .viewers
        .iter()
        .map(|v| {
            let name = viewer_name(v);
            let path = v.user.as_ref().map(|u| u.logo_path());
            let profile = v.user.as_ref().map(|u| Route::Profile {
                user: u.username.clone(),
            });
            let mut qualities: Vec<String> = [&v.video, &v.audio]
                .into_iter()
                .flatten()
                .map(|t| t.quality.clone())
                .filter(|q| !q.is_empty())
                .collect();
            qualities.dedup();
            let position = v
                .progress
                .map(|p| format!("{} / {duration_label}", clock(p)))
                .unwrap_or_default();
            AnyView::new(view! {
                control(
                    class = "table__row table__row-link viewer",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Link,
                    on:click = move |_| {
                        if let Some(r) = profile.clone() {
                            ctx.go(r);
                        }
                    },
                    a11y:label = name.clone()
                ) {
                    UserAvatar(name = name.clone(), path = path)
                    column(class = "col-main") {
                        text(class = "row-title") {{name.clone()}}
                        text(class = "row-detail") {{format!("Watching {}", qualities.join(" / "))}}
                    }
                    text(class = "row-detail") {{position}}
                }
            })
        })
        .collect();
    let has_viewers = !viewers.is_empty();

    let bars = |tracks: &[Track], audio: bool| -> AnyView {
        if tracks.is_empty() {
            return AnyView::new(view! { text(class = "muted") {"None"} });
        }
        let rows: Vec<AnyView> = tracks
            .iter()
            .map(|t| track_bar(t, &stream.viewers, duration, audio))
            .collect();
        AnyView::new(rows)
    };
    let video_bars = bars(&stream.videos, false);
    let audio_bars = bars(&stream.audios, true);

    AnyView::new(view! {
        column(class = "stream") {
            row(class = "stream__head") {
                if move || has_src {
                    box(class = "stream__preview") {
                        image(class = "thumb__img", src = src.clone())
                    }
                } else {
                    row(class = "stream__preview stream__placeholder") {
                        Icon(icon = MOVIE, size = IconSize::Md)
                    }
                }
                column(class = "col-main") {
                    text(class = "row-title") {{title}}
                    text(class = "row-detail stream__path") {{path}}
                }
                control(
                    class = "icon-btn",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Link,
                    a11y:label = "Play",
                    on:click = move |_| ctx.go(watch.clone())
                ) {
                    vector(class = "icon", prop:svg = ICON_PLAY)
                }
            }
            box(class = "stream__sep")
            column(class = "stream__section") {
                row(class = "stream__label-row") {
                    Icon(icon = PEOPLE, size = IconSize::Sm)
                    text(class = "stream__label") {"Viewers"}
                }
                if move || !has_viewers {
                    text(class = "muted") {"No active viewer"}
                }
                {viewers}
            }
            box(class = "stream__sep")
            column(class = "stream__section") {
                row(class = "stream__label-row") {
                    Icon(icon = MOVIE, size = IconSize::Sm)
                    text(class = "stream__label") {"Video transcodes"}
                }
                {video_bars}
                row(class = "stream__label-row") {
                    Icon(icon = TUNE, size = IconSize::Sm)
                    text(class = "stream__label") {"Audio transcodes"}
                }
                {audio_bars}
                row(class = "legend") {
                    row(class = "legend__item") {
                        box(class = "legend__swatch")
                        text(class = "row-detail") {"Available"}
                    }
                    row(class = "legend__item") {
                        box(class = "legend__swatch legend__swatch-running")
                        text(class = "row-detail") {"Transcoding"}
                    }
                }
            }
        }
    })
}

fn percent(value: f64, duration: f64) -> f64 {
    if duration > 0.0 {
        (value / duration * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    }
}

fn track_bar(track: &Track, viewers: &[Viewer], duration: f64, audio: bool) -> AnyView {
    let heads: Vec<AnyView> = track
        .heads
        .iter()
        .map(|h| {
            let left = percent(h.start, duration);
            let width = percent(h.end - h.start, duration).max(0.75);
            let running = h.is_running;
            AnyView::new(view! {
                box(
                    class = "track__head",
                    class:track__head-running = running,
                    style:left = format!("{left:.3}%"),
                    style:width = format!("{width:.3}%")
                )
            })
        })
        .collect();
    let markers: Vec<AnyView> = viewers
        .iter()
        .filter(|v| {
            let t = if audio { &v.audio } else { &v.video };
            t.as_ref()
                .is_some_and(|t| t.index == track.index && t.quality == track.quality)
        })
        .filter_map(|v| v.progress)
        .map(|p| {
            let left = percent(p, duration);
            AnyView::new(view! {
                box(class = "track__viewer", style:left = format!("{left:.3}%"))
            })
        })
        .collect();
    let label = format!("#{} {}", track.index, track.quality);
    AnyView::new(view! {
        column(class = "track") {
            text(class = "row-detail") {{label}}
            box(class = "track__bar") {
                {heads}
                {markers}
            }
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats_clock_times() {
        assert_eq!(super::clock(65.4), "1:05");
        assert_eq!(super::clock(3725.0), "1:02:05");
        assert_eq!(super::percent(30.0, 120.0), 25.0);
        assert_eq!(super::percent(30.0, 0.0), 0.0);
    }
}
