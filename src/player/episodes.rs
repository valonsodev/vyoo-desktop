//! The player's Episodes panel: every episode of the serie being watched, by season.

use super::*;
use crate::api::{Quality as Size, Season};
use crate::state::{Load, fetch};
use crate::ui::widgets::{duration_label, progress_bar, time_left, watch_route};
use zgui::view::view::AnyView;
use zgui::view::{ScrollBehavior, ScrollTarget};

/// The slug of the serie being watched. A movie has none.
pub(super) fn serie(ctrl: Controller) -> Option<String> {
    ctrl.video.with_value(|v| {
        let show = v.show.as_ref().filter(|s| s.kind == "serie")?;
        Some(show.slug.clone())
    })
}

pub(super) fn panel(ctrl: Controller) -> AnyView {
    let Some(serie) = serie(ctrl) else { return AnyView::new(()) };
    let playing = ctrl.video.with_value(|v| v.entries.first().cloned()).unwrap_or_default();
    let season = RwSignal::new(playing.season_number.unwrap_or(0));
    let slug = serie.clone();
    let seasons = fetch(ctrl.ctx, move |api| api.seasons(&slug));
    let playing = StoredValue::new(playing.id);
    AnyView::new(view! {
        row(class = "panel__head") {
            text(class = "panel__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Episodes"}
        }
        {move || match seasons.get() {
            Load::Ready(list) if list.len() > 1 => season_choice(list, season),
            _ => AnyView::new(()),
        }}
        {move || {
            let (serie, season) = (serie.clone(), season.get());
            let entries = fetch(ctrl.ctx, move |api| api.entries(&serie, season));
            move || match entries.get() {
                Load::Loading => AnyView::new(view! { row(class = "empty") { box(class = "spinner") } }),
                Load::Failed(error) => AnyView::new(view! { text(class = "panel__note") {{error}} }),
                Load::Ready(list) => AnyView::new(view! {
                    column(class = "panel__list") {
                        for entry in move || list.clone(), key = |e: &Entry| e.id.clone() {
                            {episode(ctrl, entry, playing)}
                        }
                    }
                }),
            }
        }}
    })
}

fn season_choice(seasons: Vec<Season>, chosen: RwSignal<i64>) -> AnyView {
    AnyView::new(view! {
        row(class = "segments", a11y:role = Role::RadioGroup, a11y:label = "Season") {
            for season in move || seasons.clone(), key = |s: &Season| s.season_number {
                control(
                    class = "segment",
                    class:segment-on = move || chosen.get() == season.season_number,
                    tabindex = Focus::Sequential,
                    a11y:role = Role::RadioButton,
                    a11y:label = season.label(),
                    a11y:toggled_on = move || chosen.get() == season.season_number,
                    on:click = move |_| chosen.set(season.season_number)
                ) {
                    text(class = "segment__text") {{season.label()}}
                }
            }
        }
    })
}

fn episode(ctrl: Controller, entry: Entry, playing: StoredValue<String>) -> AnyView {
    let current = playing.with_value(|id| *id == entry.id);
    let percent = entry.percent();
    let route = watch_route(&entry);
    let missing = route.is_none();
    let state = if current {
        "Now playing".to_owned()
    } else if missing {
        "Not in your library".to_owned()
    } else if percent >= 95.0 {
        "Watched".to_owned()
    } else {
        time_left(&entry)
            .or_else(|| entry.runtime.filter(|r| *r > 0.0).map(duration_label))
            .unwrap_or_default()
    };
    let title = match entry.episode_number.or(entry.number) {
        Some(n) => format!("{n}. {}", entry.title()),
        None => entry.title(),
    };
    let src = entry
        .thumbnail
        .as_ref()
        .map(|i| ctrl.ctx.api.with_value(|a| a.image_url(i, Size::Low)));
    let has_src = src.is_some();
    let node = NodeRef::new();
    if current {
        // The panel opens on the episode being watched.
        let show = RenderEffect::new(move |_: Option<()>| {
            if node.get().is_some() {
                node.scroll_to(ScrollTarget::IntoViewCenter, ScrollBehavior::Instant);
            }
        });
        on_cleanup_local(move || drop(show));
    }
    AnyView::new(view! {
        control(
            class = "panel-episode",
            class:panel-episode-on = move || current,
            class:episode-missing = move || missing,
            node_ref = node,
            tabindex = Focus::Sequential,
            a11y:role = Role::Button,
            a11y:label = title.clone(),
            a11y:description = state.clone(),
            on:click = move |_| match &route {
                _ if current => ctrl.menu.set(None),
                Some(Route::Watch { slug }) => ctrl.play_video(slug.clone()),
                _ => {}
            }
        ) {
            box(class = "thumb panel-episode__thumb") {
                if move || has_src {
                    image(class = "thumb__img", src = src.clone())
                }
                if move || percent > 0.5 {
                    {progress_bar(percent)}
                }
            }
            column(class = "panel-episode__body") {
                text(class = "panel-episode__title") {{title.clone()}}
                text(class = "panel-episode__state") {{state.clone()}}
            }
        }
    })
}
