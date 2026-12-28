//! The watch screen: loading, the video surface and its overlay controls.

use super::*;
use crate::state::{Load, use_ctx};
use crate::ui::icons::*;
use crate::ui::subtitle_editor::{Drag, nudge, recentred};

use zgui::view::view::AnyView;

/// How long the pointer must rest before the controls fade while playing.
const IDLE_AFTER: Duration = Duration::from_millis(2600);

/// How many seconds the next episode is offered for before it starts.
const NEXT_AFTER: u32 = 8;

#[derive(Clone, PartialEq)]
struct Titles {
    show: String,
    episode: Option<String>,
}

/// Loads `slug` and plays it.
#[component]
pub fn Watch(slug: String) -> impl IntoView {
    let ctx = use_ctx();
    let window = use_window();
    let (waker, lifetime) = Waker::new();
    on_cleanup_local(move || drop(lifetime));

    // The opened player waits here until the view below takes it.
    let pending = StoredValue::new_local(None::<Opened>);
    let phase = RwSignal::new(Load::<()>::Loading);
    let device = ctx.output.with_value(|o| o.native());
    let wake = waker.wake.clone();
    let api = ctx.api();
    let settings = ctx
        .account
        .with_untracked(|account| account.as_ref().map(|a| a.settings()));
    let wanted = slug.clone();
    let playback_mode = ctx.playback_mode;
    let from_start = ctx.start_over.try_update_value(Option::take).flatten().as_ref() == Some(&slug);
    spawn(async move {
        let result = zgui::reactive::blocking(move || {
            open(&api, &wanted, device, wake, settings, playback_mode, from_start)
        })
        .await;
        match result {
            Ok(opened) => {
                let _ = pending.try_set_value(Some(opened));
                let _ = phase.try_set(Load::Ready(()));
            }
            Err(e) => {
                let msg = ctx.handle_error(&e);
                log::error!("could not open video: {msg}");
                let _ = phase.try_set(Load::Failed(msg));
            }
        }
    });
    window.set_title("Vyoo");

    move || match phase.get() {
        Load::Loading => AnyView::new(view! {
            column(class = "watch-loading") {
                control(
                    class = "watch-back watch-back--floating",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = "Back",
                    on:click = move |_| ctx.back()
                ) {
                    vector(class = "icon", prop:svg = ICON_BACK)
                }
                box(class = "spinner")
                text(class = "watch-loading__text") {"Opening video…"}
            }
        }),
        Load::Failed(msg) => AnyView::new(view! {
            column(class = "watch-loading") {
                text(class = "watch-error__title") {"Could not play this video"}
                text(class = "watch-error__detail") {{msg}}
                control(
                    class = "btn btn--primary",
                    tabindex = Focus::Sequential,
                    on:click = move |_| ctx.back(),
                    a11y:role = Role::Button,
                    a11y:label = "Go back"
                ) {
                    text {"Go back"}
                }
            }
        }),
        Load::Ready(()) => {
            let opened = pending.try_update_value(Option::take).flatten();
            match opened {
                Some(opened) => {
                    let titles = titles(&opened.video);
                    let w = use_window();
                    w.set_title(match &titles.episode {
                        Some(e) => format!("{} · {e} — Vyoo", titles.show),
                        None => format!("{} — Vyoo", titles.show),
                    });
                    let (handle, ctrl) = start(ctx, opened, waker.clone());
                    AnyView::new(
                        view! { PlayerView(handle = handle, ctrl = ctrl, titles = titles) },
                    )
                }
                None => AnyView::new(view! {
                    column(class = "watch-loading") { box(class = "spinner") }
                }),
            }
        }
    }
}

fn titles(video: &FullVideo) -> Titles {
    let show = video
        .show
        .as_ref()
        .map(|s| s.name.clone())
        .unwrap_or_else(|| video.slugs.first().cloned().unwrap_or_default());
    let episode = video
        .entries
        .first()
        .filter(|e| e.kind != "movie")
        .map(|e| match e.number_label() {
            Some(n) => format!("{n} · {}", e.title()),
            None => e.title(),
        });
    Titles { show, episode }
}

fn slider_fraction(node: NodeRef, x_css: f32) -> Option<f64> {
    let bounds = node.window_bounds()?;
    if bounds.size.width.0 <= 0.0 {
        return None;
    }
    let x = x_css * node.scale();
    Some(f64::from((x - bounds.origin.x.0) / bounds.size.width.0).clamp(0.0, 1.0))
}

fn toggle_fullscreen(window: &WindowHandle) {
    let next = if window.fullscreen().get_untracked().is_some() {
        None
    } else {
        Some(FullscreenMode::Borderless)
    };
    window.set_fullscreen(next);
}

#[component]
fn PlayerView(handle: SurfaceHandle, ctrl: Controller, titles: Titles) -> impl IntoView {
    let ctx = use_ctx();
    let window = StoredValue::new_local(use_window());
    let anchor = NodeRef::new();
    let stage_ref = NodeRef::new();
    let timeline_ref = NodeRef::new();
    let volume_ref = NodeRef::new();
    let popover_ref = NodeRef::new();
    let tools_ref = NodeRef::new();
    let guide_ref = NodeRef::new();
    let zone_ref = NodeRef::new();
    let drag = RwSignal::new_local(None::<Drag>);
    // The box as it was when a drag began; the drag moves it by as much as the style has moved,
    // because the pictures that show the new place arrive a few frames later.
    let drag_box = RwSignal::new_local(None::<(f32, f32, f32, f32)>);
    // Where subtitles go with no line on screen: a sample box at the style's place.
    // The box over subtitles on screen, with a little air around the letters so it is easy to
    // take hold of.
    let padded = |b: videox::SubtitleBounds| {
        (b.x - 0.01, b.y - 0.012, b.width + 0.02, b.height + 0.024)
    };
    // After a release the box stays where it was dropped until a picture shows the subtitles
    // there, or a moment passes.
    let settling = RwSignal::new_local(None::<Drag>);
    let settle_timer = crate::ui::subtitle_editor::Debounce::new();
    let settled = RenderEffect::new(move |seen: Option<Option<videox::SubtitleBounds>>| {
        let bounds = ctrl.sub_bounds.get();
        if seen.is_some_and(|seen| seen != bounds) {
            settling.set(None);
        }
        bounds
    });
    on_cleanup_local(move || drop(settled));

    // Leaving fullscreen with the player keeps the rest of the app windowed.
    on_cleanup_local(move || {
        let _ = window.try_with_value(|w| {
            if w.fullscreen().get_untracked().is_some() {
                w.set_fullscreen(None);
            }
        });
    });

    // Window-wide keyboard shortcuts work before any control is focused.
    let shortcut_guard = RenderEffect::new(move |previous: Option<Option<WindowShortcut>>| {
        drop(previous);
        anchor.get();
        anchor.window_shortcut()
    });
    on_cleanup_local(move || drop(shortcut_guard));

    // Dismiss the open panel on any press outside it and the buttons that open panels.
    let menu = ctrl.menu;
    let dismissed_on_stage = RwSignal::new_local(false);
    let dismiss_guard = RenderEffect::new(move |previous: Option<Option<ListenerGuard>>| {
        drop(previous);
        if menu.with(Option::is_none) {
            return None;
        }
        let root = anchor.window_root()?;
        root.listen(events::POINTER_DOWN, ListenerOptions::CAPTURE, move |ev| {
            if !popover_ref.contains(ev.target) && !tools_ref.contains(ev.target) && !guide_ref.contains(ev.target) && !ctrl.font_list_open.get_untracked() {
                if stage_ref.contains(ev.target) {
                    dismissed_on_stage.set(true);
                }
                menu.set(None);
            }
        })
    });
    on_cleanup_local(move || drop(dismiss_guard));

    // Controls fade out while playing and the pointer rests.
    let active = RwSignal::new_local(true);
    let idle_timer = StoredValue::new_local(None::<zgui::view::time::TimeoutHandle>);
    let poke = move || {
        if !active.get_untracked() {
            active.set(true);
        }
        let timers = Timers::current();
        idle_timer.set_value(timers.map(|t| {
            t.set_timeout(IDLE_AFTER, move || {
                let _ = active.try_set(false);
            })
        }));
    };
    poke();
    let chrome_hidden = Memo::new(move |_| {
        !active.get()
            && ctrl.playing.get()
            && ctrl.menu.with(Option::is_none)
            && ctrl.scrubbing.get().is_none()
    });

    // Fit the surface to the stage at the source's display aspect ratio.
    let stage_size = stage_ref.observe_content_size();
    let fitted_video_size = Memo::new(move |_| {
        let size = stage_size.get();
        let aspect = ctrl.meta.with(|meta| meta.aspect);
        let scale = stage_ref.scale().max(1.0);
        let sw = size.width.0 / scale;
        let sh = size.height.0 / scale;
        if sw <= 1.0 || sh <= 1.0 {
            return None;
        }
        let w = sw.min(sh * aspect);
        Some((w, w / aspect))
    });

    // Where the box goes over real subtitles, or `None` for a sample line drawn in the style,
    // shown while no line is on screen. A drag keeps the kind it started with.
    let real_rect = move || match (drag.get().or(settling.get()), drag_box.get()) {
        (Some(d), Some((x, y, w, h))) => {
            let (c, p) = ctrl.look.with(|l| (l.center(), l.position()));
            Some((x + c - d.start.0, y - (p - d.start.1), w, h))
        }
        (Some(_), None) => None,
        _ => ctrl.sub_bounds.get().map(padded),
    };
    let sample = move || real_rect().is_none();
    let video_height = move || fitted_video_size.get().map_or(400.0, |(_, h)| h);
    let sample_css = move |i: usize| {
        move || {
            sample().then(|| {
                ctrl.look.with(|l| crate::ui::subtitle_editor::line_css(l, video_height(), crate::ui::subtitle_editor::TRUE_SIZE)[i].1.clone())
            })
        }
    };
    // A sample line centred like libass centres one, between uneven side padding.
    let sample_side = move |left: bool| {
        move || {
            sample().then(|| {
                let c = ctrl.look.with(|l| l.center());
                let pad = if left { (2.0 * c - 1.0).max(0.0) } else { (1.0 - 2.0 * c).max(0.0) };
                format!("{:.3}%", pad * 100.0)
            })
        }
    };
    let pct = |v: f32| format!("{:.3}%", v * 100.0);

    let displayed_pos = move || ctrl.scrubbing.get().unwrap_or_else(|| ctrl.position.get());
    let elapsed_text = Memo::new(move |_| format_time(displayed_pos()));
    let total_text = Memo::new(move |_| ctrl.meta.with(|meta| meta.duration.map(format_time)));
    let seek_pct = move || {
        let Some(dur) = ctrl.meta.with(|meta| meta.duration) else {
            return Some("0%".to_string());
        };
        Some(format!(
            "{:.4}%",
            (displayed_pos() / dur).clamp(0.0, 1.0) * 100.0
        ))
    };
    let volume_pct = move || Some(format!("{:.2}%", ctrl.volume.get() * 100.0));
    let volume_dragging = RwSignal::new_local(false);
    let hover_timeline = ctrl.preview.hover;

    let chapter_markers = Memo::new(move |_| ctrl.meta.with(|meta| {
        let Some(dur) = meta.duration else {
            return Vec::new();
        };
        meta.chapters
            .iter()
            .filter_map(|(i, start, _, _)| {
                let s = *start as f64 / 1e6;
                (s > 0.05 && s < dur - 0.05).then_some((*i, (s / dur) * 100.0))
            })
            .collect::<Vec<_>>()
    }));
    let active_chapter = Memo::new(move |_| {
        let pos_us = (displayed_pos() * 1e6) as i64;
        ctrl.meta.with(|meta| {
            meta.chapters
                .iter()
                .rfind(|(_, start, _, _)| *start <= pos_us)
                .map(|(i, _, _, _)| *i)
        })
    });
    let hover_label = Memo::new(move |_| {
        let (_, secs) = hover_timeline.get()?;
        let time = format_time(secs);
        let pos_us = (secs * 1e6) as i64;
        let chapter = ctrl.meta.with(|meta| {
            meta.chapters
                .iter()
                .rfind(|(_, start, _, _)| *start <= pos_us)
                .map(|(_, _, title, _)| title.clone())
        });
        Some(match chapter {
            Some(title) => format!("{time}  {title}"),
            None => time,
        })
    });
    // Hovering only previews: the player seeks once a drag starts.
    let hover_at = move |x| {
        let duration = ctrl
            .meta
            .with_untracked(|m| m.duration.filter(|_| m.seekable))?;
        let fraction = slider_fraction(timeline_ref, x)?;
        let seconds = fraction * duration;
        ctrl.preview.show(fraction, seconds);
        Some(seconds)
    };
    let preview_size = Memo::new(move |_| {
        let (width, height) = ctrl.preview.size.get()?;
        let scale = stage_ref.scale().max(1.0);
        let stage = stage_size.get();
        let max_w = (stage.width.0 / scale - 42.0).clamp(1.0, 196.0);
        let max_h = (stage.height.0 / scale - 80.0).clamp(1.0, 110.0);
        let factor = (max_w / width as f32).min(max_h / height as f32);
        Some((width as f32 * factor, height as f32 * factor))
    });
    let track_size = timeline_ref.observe_content_size();
    let hover_x = move || {
        let (frac, _) = hover_timeline.get()?;
        let width = track_size.get().width.0 / timeline_ref.scale().max(1.0);
        // Keep the tooltip inside the deck: it is 210px wide with a thumbnail.
        let half = if preview_size.get().is_some() {
            105.0
        } else {
            40.0
        };
        let margin = (half - 22.0_f32).max(0.0).min(width / 2.0);
        // The track is inset by the timeline's 8px padding.
        let x = 8.0 + (frac as f32 * width).clamp(margin, width - margin);
        Some(format!("{x:.2}px"))
    };

    // Skip intro / recap / credits, from the server's chapter detection.
    let skip = Memo::new(move |_| {
        let pos = ctrl.position.get();
        ctrl.skippable(pos).map(|c| {
            let label = match c.kind.as_str() {
                "intro" => "Skip intro",
                "recap" => "Skip recap",
                "preview" => "Skip preview",
                _ => "Skip credits",
            };
            (label, c.end_time, ctrl.final_credits(&c))
        })
    });
    let next = StoredValue::new_local(ctrl.next_video());
    let mut skipped = std::collections::HashSet::new();
    let auto_skip = RenderEffect::new(move |_: Option<()>| {
        let position = ctrl.position.get();
        if !ctrl.playing.get()
            || ctrl.buffering.get()
            || ctrl.ended.get()
            || ctrl.scrubbing.get().is_some()
        {
            return;
        }
        let Some(chapter) = ctrl.skippable(position) else {
            return;
        };
        let start = chapter.start_time + if chapter.kind == "credits" { 4.0 } else { 0.0 };
        if ctrl.chapter_mode(&chapter) == preferences::ChapterMode::Auto
            && position >= start
            && skipped.insert(chapter.start_time.to_bits())
        {
            if ctrl.final_credits(&chapter) && next.with_value(Option::is_some) {
                ctrl.play_next();
            } else {
                ctrl.seek_to(chapter.end_time);
            }
        }
    });
    on_cleanup_local(move || drop(auto_skip));
    let has_previous = ctrl.previous_video().is_some();

    // Offer the next episode at the end, and go there after a countdown that Dismiss stops.
    let countdown = RwSignal::new(None::<u32>);
    let auto_next = StoredValue::new_local(None::<zgui::view::time::TimeoutHandle>);
    let ended_effect = RenderEffect::new(move |_: Option<()>| {
        let offer = ctrl.ended.get() && next.with_value(Option::is_some);
        countdown.set(offer.then_some(NEXT_AFTER));
    });
    on_cleanup_local(move || drop(ended_effect));
    let count_effect = RenderEffect::new(move |_: Option<()>| {
        let Some(left) = countdown.get() else {
            auto_next.set_value(None);
            return;
        };
        auto_next.set_value(Timers::current().map(|t| {
            t.set_timeout(Duration::from_secs(1), move || match left {
                0 | 1 => ctrl.play_next(),
                _ => countdown.set(Some(left - 1)),
            })
        }));
    });
    on_cleanup_local(move || drop(count_effect));

    let show_title = titles.show.clone();
    let episode_title = titles.episode.clone();

    view! {
        column(
            class = "player",
            class:chrome-hidden = move || chrome_hidden.get(),
            node_ref = anchor,
            on:pointer_move = move |_| poke(),
            on:pointer_down:capture = move |_| poke(),
            on:key_down:capture = move |ev| {
                use crate::shortcuts::Action;
                poke();
                // Letters typed into a field, such as the font search, are not shortcuts.
                if zgui::view::focus_is_text_entry() {
                    return;
                }
                // Escape closes an open menu or leaves fullscreen before running any shortcut.
                if ev.key == Key::Named(NamedKey::Escape) && ev.modifiers.held().is_empty() {
                    if ctrl.menu.get_untracked() == Some(Menu::SubtitleStyle) {
                        ctrl.menu.set(Some(Menu::Subtitles));
                        ev.prevent_default();
                        ev.stop_propagation();
                        return;
                    }
                    if ctrl.menu.get_untracked().is_some() {
                        ctrl.menu.set(None);
                        ev.prevent_default();
                        ev.stop_propagation();
                        return;
                    }
                    if window.with_value(|w| w.fullscreen().get_untracked().is_some()) {
                        window.with_value(|w| w.set_fullscreen(None));
                        ev.prevent_default();
                        ev.stop_propagation();
                        return;
                    }
                }
                let action = ctx
                    .shortcuts
                    .with_untracked(|s| s.match_player(&ev.key, ev.modifiers));
                let (seek_step, volume_step, delay_step) = ctx.player_config.with_untracked(|c| {
                    (
                        c.seek_step_secs(),
                        c.volume_step(),
                        c.subtitle_delay_step_ms(),
                    )
                });
                let handled = match action {
                    Some(Action::PlayPause) => { ctrl.toggle_play(); true }
                    Some(Action::SeekBackward) => { ctrl.seek_by(-seek_step); true }
                    Some(Action::SeekForward) => { ctrl.seek_by(seek_step); true }
                    Some(Action::SpeedDown) => { ctrl.step_speed(-1); true }
                    Some(Action::SpeedUp) => { ctrl.step_speed(1); true }
                    Some(Action::VolumeUp) => { ctrl.adjust_volume(volume_step); true }
                    Some(Action::VolumeDown) => { ctrl.adjust_volume(-volume_step); true }
                    Some(Action::Mute) => { ctrl.toggle_mute(); true }
                    Some(Action::Fullscreen) => {
                        window.with_value(toggle_fullscreen);
                        true
                    }
                    Some(Action::Subtitles) => { ctrl.toggle_subtitles(); true }
                    Some(Action::SubtitleDelayDown) => { ctrl.adjust_sub_delay(-delay_step); true }
                    Some(Action::SubtitleDelayUp) => { ctrl.adjust_sub_delay(delay_step); true }
                    Some(Action::NextEpisode) => { ctrl.play_next(); true }
                    Some(Action::SkipChapter) => {
                        if let Some((_, end, _)) = skip.get_untracked() {
                            ctrl.seek_to(end);
                        }
                        true
                    }
                    Some(Action::PlayerBack) => { ctx.back(); true }
                    Some(_) => false,
                    None => match &ev.key {
                        Key::Character(k)
                            if ev.modifiers.held().is_empty()
                                && k.len() == 1
                                && k.as_bytes()[0].is_ascii_digit() =>
                        {
                            ctrl.seek_fraction((k.as_bytes()[0] - b'0') as f64 / 10.0);
                            true
                        }
                        Key::Named(NamedKey::Escape) if ev.modifiers.held().is_empty() => {
                            ctx.back();
                            true
                        }
                        _ => false,
                    },
                };
                if handled {
                    ev.prevent_default();
                    ev.stop_propagation();
                }
            }
        ) {
            box(
                class = "stage",
                node_ref = stage_ref,
                on:click = move |_| {
                    if dismissed_on_stage.get_untracked() {
                        dismissed_on_stage.set(false);
                    } else if ctrl.menu.get_untracked().is_some() {
                        ctrl.menu.set(None);
                    } else {
                        ctrl.toggle_play();
                    }
                },
                on:double_click = move |_| window.with_value(toggle_fullscreen)
            ) {
                {zgui::elements::surface()
                    .class("video")
                    .style_property("width", move || {
                        fitted_video_size.get().map(|(w, _)| format!("{w:.2}px"))
                    })
                    .style_property("height", move || {
                        fitted_video_size.get().map(|(_, h)| format!("{h:.2}px"))
                    })
                    .source(&handle)
                    .into_view()}
            }

            // While the subtitle style is open, a box sits over the subtitles on screen, or where
            // they will appear, and dragging it moves them.
            if move || ctrl.menu.get() == Some(Menu::SubtitleStyle) {
                box(class = "sub-zone") {
                    box(
                        class = "sub-zone__video",
                        node_ref = zone_ref,
                        style:width = move || fitted_video_size.get().map(|(w, _)| format!("{w:.2}px")),
                        style:height = move || fitted_video_size.get().map(|(_, h)| format!("{h:.2}px"))
                    ) {
                        control(
                            class = "sub-handle",
                            class:sub-handle-dragging = move || drag.with(Option::is_some),
                            class:sub-handle-sample = sample,
                            node_ref = guide_ref,
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Slider,
                            a11y:label = "Subtitle position. Drag it, or use the arrow keys. Double-click to centre it",
                            style:left = move || Some(real_rect().map_or_else(|| "0%".to_owned(), |r| pct(r.0))),
                            style:top = move || real_rect().map(|r| pct(r.1)),
                            style:width = move || Some(real_rect().map_or_else(|| "100%".to_owned(), |r| pct(r.2))),
                            style:height = move || real_rect().map(|r| pct(r.3)),
                            style:bottom = move || sample().then(|| pct(ctrl.look.with(|l| l.position()))),
                            style:padding-left = sample_side(true),
                            style:padding-right = sample_side(false),
                            on:pointer_down = move |ev| {
                                if ev.button != Some(PointerButton::Primary) {
                                    return;
                                }
                                if let Some(d) = ctrl.look.with_untracked(|l| Drag::begin(zone_ref, ev.position.x.0, ev.position.y.0, l)) {
                                    ev.capture_pointer();
                                    drag_box.set(ctrl.sub_bounds.get_untracked().map(padded));
                                    settling.set(None);
                                    drag.set(Some(d));
                                }
                            },
                            on:pointer_move = move |ev| {
                                if let Some(d) = drag.get_untracked()
                                    && let Some(next) = ctrl.look.with_untracked(|l| d.moved(zone_ref, ev.position.x.0, ev.position.y.0, l))
                                {
                                    ctrl.set_look(next);
                                }
                            },
                            on:pointer_up = move |ev| {
                                if let Some(d) = drag.get_untracked() {
                                    settling.set(Some(d));
                                    drag.set(None);
                                    ev.release_pointer();
                                    settle_timer.run(1500, move || { let _ = settling.try_set(None); });
                                }
                            },
                            on:pointer_cancel = move |ev| {
                                if drag.get_untracked().is_some() {
                                    drag.set(None);
                                    ev.release_pointer();
                                }
                            },
                            on:double_click = move |_| ctrl.set_look(ctrl.look.with_untracked(recentred)),
                            on:key_down = move |ev| {
                                if let Some(next) = ctrl.look.with_untracked(|l| nudge(&ev.key, l)) {
                                    ev.prevent_default();
                                    ev.stop_propagation();
                                    ctrl.set_look(next);
                                }
                            }
                        ) {
                            Show(when = sample) {
                                box(class = "sub-handle__sample") {
                                    text(
                                        class = "sub-handle__line",
                                        style:color = sample_css(0),
                                        style:background-color = sample_css(1),
                                        style:text-shadow = sample_css(2),
                                        style:font-family = sample_css(3),
                                        style:font-size = sample_css(4),
                                        style:font-weight = sample_css(5)
                                    ) {"Lorem ipsum dolor sit amet"}
                                    box(class = "sub-handle__grip") { vector(class = "icon icon--xs", prop:svg = ICON_MOVE) }
                                }
                            }
                            if move || !sample() {
                                box(class = "sub-handle__grip") { vector(class = "icon icon--xs", prop:svg = ICON_MOVE) }
                            }
                        }
                    }
                }
            }

            if move || ctrl.buffering.get() {
                box(class = "buffering") { box(class = "spinner") }
            }

            row(class = "topbar") {
                control(
                    class = "watch-back",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = "Back",
                    on:click = move |_| ctx.back()
                ) {
                    vector(class = "icon", prop:svg = ICON_BACK)
                }
                column(class = "topbar__titles") {
                    text(class = "topbar__show") {{show_title.clone()}}
                    if move || episode_title.is_some() {
                        text(class = "topbar__episode") {{titles.episode.clone().unwrap_or_default()}}
                    }
                }
            }

            if move || ctrl.notice.get().is_some() {
                box(class = "notice") {
                    text(class = "notice__text") {
                        {move || ctrl.notice.get().map(|(_, m)| m).unwrap_or_default()}
                    }
                }
            }

            if move || skip.get().is_some() && !ctrl.ended.get() {
                control(
                    class = "skip-btn",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = move || match skip.get() {
                        Some((_, _, true)) if next.with_value(Option::is_some) => "Next episode".to_string(),
                        Some((label, _, _)) => label.to_string(),
                        None => String::new(),
                    },
                    on:click = move |_| {
                        if let Some((_, end, credits)) = skip.get_untracked() {
                            if credits && next.with_value(Option::is_some) {
                                ctrl.play_next();
                            } else {
                                ctrl.seek_to(end);
                            }
                        }
                    }
                ) {
                    text(class = "skip-btn__text") {
                        {move || match skip.get() {
                            Some((_, _, true)) if next.with_value(Option::is_some) => "Next episode".to_string(),
                            Some((label, _, _)) => label.to_string(),
                            None => String::new(),
                        }}
                    }
                    vector(class = "icon icon--sm", prop:svg = ICON_NEXT)
                }
            }

            if move || countdown.with(Option::is_some) {
                {up_next(ctrl, countdown)}
            }

            column(class = "deck") {
                control(
                    class = "timeline",
                    class:timeline-disabled = move || ctrl.meta.with(|m| !(m.seekable && m.duration.is_some())),
                    class:timeline-scrubbing = move || ctrl.scrubbing.get().is_some(),
                    var:--seek = seek_pct,
                    var:--hover-x = hover_x,
                    tabindex = {Focus::Sequential},
                    a11y:role = Role::Slider,
                    a11y:label = "Playback position",
                    on:pointer_down = move |ev| {
                        if ev.button == Some(PointerButton::Primary)
                            && let Some(seconds) = hover_at(ev.position.x.0)
                        {
                            ev.capture_pointer();
                            ctrl.begin_scrub(seconds);
                        }
                    },
                    on:pointer_move = move |ev| {
                        if let Some(seconds) = hover_at(ev.position.x.0)
                            && ctrl.scrubbing.get_untracked().is_some()
                        {
                            ctrl.update_scrub(seconds);
                        }
                    },
                    on:pointer_leave = move |_| {
                        if ctrl.scrubbing.get_untracked().is_none() {
                            ctrl.preview.hide();
                        }
                    },
                    on:pointer_up = move |ev| {
                        if let Some(target) = ctrl.scrubbing.get_untracked() {
                            ev.release_pointer();
                            let final_pos = hover_at(ev.position.x.0).unwrap_or(target);
                            ctrl.finish_scrub(final_pos);
                            // A drag released outside the bar, or by touch, leaves no hover.
                            let scale = timeline_ref.scale();
                            let x = ev.position.x.0 * scale;
                            let y = ev.position.y.0 * scale;
                            let inside = ev.bounds().is_some_and(|b| {
                                (b.origin.x.0..b.origin.x.0 + b.size.width.0).contains(&x)
                                    && (b.origin.y.0..b.origin.y.0 + b.size.height.0).contains(&y)
                            });
                            if !(**ev).kind.can_hover() || !inside {
                                ctrl.preview.hide();
                            }
                        }
                    },
                    on:pointer_cancel = move |ev| {
                        ctrl.preview.hide();
                        if ctrl.scrubbing.get_untracked().is_some() {
                            ev.release_pointer();
                            ctrl.cancel_scrub();
                        }
                    }
                ) {
                    if move || hover_label.get().is_some() {
                        column(
                            class = "timeline__tooltip",
                            class:timeline__tooltip-preview = move || preview_size.get().is_some()
                        ) {
                            if move || preview_size.get().is_some() {
                                {zgui::elements::surface()
                                    .class("timeline__preview")
                                    .style_property("width", move || {
                                        preview_size.get().map(|(w, _)| format!("{w:.2}px"))
                                    })
                                    .style_property("height", move || {
                                        preview_size.get().map(|(_, h)| format!("{h:.2}px"))
                                    })
                                    .source(&ctrl.preview.surface.get_value())
                                    .into_view()}
                            }
                            text(class = "timeline__tooltip-text") {
                                {move || hover_label.get().unwrap_or_default()}
                            }
                        }
                    }
                    box(class = "timeline__rail") {
                        box(class = "timeline__track", node_ref = timeline_ref) {
                            box(class = "timeline__fill")
                            for chapter in move || chapter_markers.get(), key = |c: &(usize, f64)| c.0 {
                                box(
                                    class = "timeline__chapter",
                                    style:left = format!("{:.4}%", chapter.1)
                                )
                            }
                        }
                        box(class = "timeline__thumb")
                    }
                }

                row(class = "controls") {
                    if move || has_previous {
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            a11y:label = "Previous episode",
                            on:click = move |_| ctrl.play_previous()
                        ) {
                            vector(class = "icon icon--sm", prop:svg = ICON_PREV)
                        }
                    }
                    control(
                        class = "icon-btn icon-btn--play",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = "Play or pause",
                        on:click = move |_| ctrl.toggle_play()
                    ) {
                        if move || {
                            ctrl.playing.get()
                                || (ctrl.scrubbing.get().is_some() && ctrl.scrub_resume.get())
                        } {
                            vector(class = "icon icon--play", prop:svg = ICON_PAUSE)
                        } else {
                            vector(class = "icon icon--play", prop:svg = ICON_PLAY)
                        }
                    }
                    if move || next.with_value(Option::is_some) {
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            a11y:label = "Next episode",
                            on:click = move |_| ctrl.play_next()
                        ) {
                            vector(class = "icon icon--sm", prop:svg = ICON_NEXT)
                        }
                    }

                    row(
                        class = "volume",
                        on:wheel = move |ev| {
                            let dy = match ev.delta {
                                ScrollDelta::Lines { y, .. } => y,
                                ScrollDelta::Pixels(sz) => sz.height.0 / 40.0,
                                _ => 0.0,
                            };
                            if dy.abs() > 0.01 {
                                let step = (ctx.player_config.with_untracked(PlayerConfig::volume_step) * 0.5).clamp(0.01, 0.25);
                                ctrl.adjust_volume(if dy < 0.0 { step } else { -step });
                                ev.prevent_default();
                            }
                        }
                    ) {
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Button,
                            a11y:label = "Mute or unmute",
                            on:click = move |_| ctrl.toggle_mute()
                        ) {
                            if move || ctrl.volume.get() <= 0.005 {
                                vector(class = "icon", prop:svg = ICON_VOL_MUTE)
                            } else {
                                vector(class = "icon", prop:svg = ICON_VOL_HIGH)
                            }
                        }
                        control(
                            class = "volume__slider",
                            class:volume-dragging = move || volume_dragging.get(),
                            var:--vol = volume_pct,
                            tabindex = Focus::Sequential,
                            a11y:role = Role::Slider,
                            a11y:label = "Volume",
                            on:pointer_down = move |ev| {
                                if ev.button != Some(PointerButton::Primary) {
                                    return;
                                }
                                if let Some(frac) = slider_fraction(volume_ref, ev.position.x.0) {
                                    ev.capture_pointer();
                                    volume_dragging.set(true);
                                    ctrl.set_volume(frac as f32);
                                }
                            },
                            on:pointer_move = move |ev| {
                                if !volume_dragging.get_untracked() {
                                    return;
                                }
                                if let Some(frac) = slider_fraction(volume_ref, ev.position.x.0) {
                                    ctrl.set_volume(frac as f32);
                                }
                            },
                            on:pointer_up = move |ev| {
                                if volume_dragging.get_untracked() {
                                    volume_dragging.set(false);
                                    ev.release_pointer();
                                }
                            },
                            on:pointer_cancel = move |ev| {
                                if volume_dragging.get_untracked() {
                                    volume_dragging.set(false);
                                    ev.release_pointer();
                                }
                            }
                        ) {
                            box(class = "volume__rail") {
                                box(class = "volume__track", node_ref = volume_ref) {
                                    box(class = "volume__fill")
                                }
                                box(class = "volume__thumb")
                            }
                        }
                    }

                    row(class = "timecode") {
                        text(class = "timecode__current") {{move || elapsed_text.get()}}
                        if move || total_text.get().is_some() {
                            text(class = "timecode__sep") {"/"}
                            text(class = "timecode__total") {
                                {move || total_text.get().unwrap_or_default()}
                            }
                        }
                    }

                    spacer()

                    row(class = "tools", node_ref = tools_ref) {
                        {menus::buttons(ctrl)}
                    }

                    control(
                        class = "icon-btn",
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = "Toggle fullscreen",
                        on:click = move |_| window.with_value(toggle_fullscreen)
                    ) {
                        if move || window.with_value(|w| w.fullscreen().get().is_some()) {
                            vector(class = "icon", prop:svg = ICON_FS_EXIT)
                        } else {
                            vector(class = "icon", prop:svg = ICON_FS_ENTER)
                        }
                    }
                }
            }

            if move || ctrl.menu.with(Option::is_some) {
                column(
                    class = "popover",
                    class:popover-wide = move || matches!(ctrl.menu.get(), Some(Menu::SubtitleStyle | Menu::Episodes)),
                    node_ref = popover_ref
                ) {
                    {move || menus::panel(ctrl, active_chapter)}
                }
            }
        }
    }
}

/// The next episode, over the end of this one.
fn up_next(ctrl: Controller, countdown: RwSignal<Option<u32>>) -> AnyView {
    let entry = ctrl.next_entry().unwrap_or_default();
    let title = ctrl.next_video().map(|(_, label)| label).unwrap_or_default();
    let src = entry
        .thumbnail
        .as_ref()
        .map(|i| ctrl.ctx.api.with_value(|a| a.image_url(i, crate::api::Quality::Medium)));
    let has_src = src.is_some();
    let left = move || countdown.get().map_or_else(String::new, |s| format!("Up next in {s}s"));
    AnyView::new(view! {
        column(class = "up-next") {
            if move || has_src {
                image(class = "up-next__img", src = src.clone())
            }
            column(class = "up-next__body") {
                text(class = "up-next__kicker") {{left}}
                text(class = "up-next__title") {{title}}
                row(class = "up-next__actions") {
                    control(
                        class = "btn btn--primary",
                        tabindex = Focus::Sequential,
                        on:click = move |_| ctrl.play_next(),
                        a11y:role = Role::Button,
                        a11y:label = "Play now"
                    ) {
                        vector(class = "icon icon--sm", prop:svg = ICON_PLAY)
                        text {"Play now"}
                    }
                    control(
                        class = "btn",
                        tabindex = Focus::Sequential,
                        on:click = move |_| countdown.set(None),
                        a11y:role = Role::Button,
                        a11y:label = "Dismiss"
                    ) {
                        text {"Dismiss"}
                    }
                }
            }
        }
    })
}
