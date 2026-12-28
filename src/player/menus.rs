//! The buttons at the bottom right of the player, each opening its own small panel: speed,
//! audio, subtitles (with their style), chapters, episodes and quality.

use super::*;
use crate::ui::icons::*;
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;

fn toggle(ctrl: Controller, menu: Menu) {
    ctrl.menu.update(|open| {
        let same = *open == Some(menu) || (menu == Menu::Subtitles && *open == Some(Menu::SubtitleStyle));
        *open = if same { None } else { Some(menu) };
    });
}

fn is_open(ctrl: Controller, menu: Menu) -> bool {
    let open = ctrl.menu.get();
    open == Some(menu) || (menu == Menu::Subtitles && open == Some(Menu::SubtitleStyle))
}

/// An icon button that opens `menu`, named by a tooltip.
fn menu_button(ctrl: Controller, menu: Menu, label: &'static str, icon: &'static str) -> AnyView {
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {
                control(
                    class = "icon-btn tool-btn",
                    class:tool-btn-open = move || is_open(ctrl, menu),
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = label,
                    a11y:expanded = move || is_open(ctrl, menu),
                    on:click = move |_| toggle(ctrl, menu)
                ) {
                    vector(class = "icon", prop:svg = icon)
                }
            }
            TooltipContent { {label} }
        }
    })
}

/// Speed, audio, subtitles, chapters, episodes and quality, each only when there is a choice to make.
pub(super) fn buttons(ctrl: Controller) -> AnyView {
    let subtitles_on = move || ctrl.selection.get().subtitle.is_some() || ctrl.external_sub.get().is_some();
    let has_subtitles = move || {
        ctrl.meta.with(|m| !m.subtitle_tracks.is_empty()) || ctrl.ext_subs.with(|s| !s.is_empty())
    };
    let speed_label = move || format_speed(ctrl.speed.get());
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {
                control(
                    class = "icon-btn tool-btn tool-btn--text",
                    class:tool-btn-open = move || is_open(ctrl, Menu::Speed),
                    class:tool-btn-changed = move || (ctrl.speed.get() - 1.0).abs() > 0.01,
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = move || format!("Speed {}", speed_label()),
                    a11y:expanded = move || is_open(ctrl, Menu::Speed),
                    on:click = move |_| toggle(ctrl, Menu::Speed)
                ) {
                    if move || (ctrl.speed.get() - 1.0).abs() > 0.01 {
                        text(class = "tool-btn__text") {{speed_label}}
                    }
                    if move || (ctrl.speed.get() - 1.0).abs() <= 0.01 {
                        vector(class = "icon", prop:svg = ICON_SPEED)
                    }
                }
            }
            TooltipContent {"Speed"}
        }
        if move || ctrl.meta.with(|m| m.audio_tracks.len() > 1) {
            {menu_button(ctrl, Menu::Audio, "Audio", ICON_AUDIO)}
        }
        Show(when = has_subtitles) {
            Tooltip {
                TooltipTrigger {
                    control(
                        class = "icon-btn tool-btn",
                        class:tool-btn-open = move || is_open(ctrl, Menu::Subtitles),
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = "Subtitles",
                        a11y:expanded = move || is_open(ctrl, Menu::Subtitles),
                        on:click = move |_| toggle(ctrl, Menu::Subtitles)
                    ) {
                        vector(class = "icon", prop:svg = ICON_SUBTITLES)
                        box(class = "tool-btn__on", class:tool-btn__on-shown = subtitles_on)
                    }
                }
                TooltipContent {"Subtitles"}
            }
        }
        if move || ctrl.meta.with(|m| m.chapters.len() > 1) {
            {menu_button(ctrl, Menu::Chapters, "Chapters", ICON_CHAPTERS)}
        }
        if move || episodes::serie(ctrl).is_some() {
            {menu_button(ctrl, Menu::Episodes, "Episodes", ICON_EPISODES)}
        }
        if move || ctrl.meta.with(|m| !m.variants.is_empty()) {
            {menu_button(ctrl, Menu::Quality, "Quality", ICON_QUALITY)}
        }
    })
}

/// One choice in a panel's list, with a tick when it is the current one.
fn option_row(
    label: String,
    meta: String,
    on: impl Fn() -> bool + Copy + 'static,
    pick: impl Fn() + 'static,
) -> AnyView {
    let has_meta = !meta.is_empty();
    AnyView::new(view! {
        control(
            class = "menu-item",
            class:menu-active = on,
            tabindex = Focus::Sequential,
            on:click = move |_| pick(),
            a11y:role = Role::MenuItemRadio,
            a11y:label = label.clone(),
            a11y:toggled_on = on
        ) {
            box(class = "menu-item__check") {
                Show(when = on) {
                    vector(class = "icon icon--xs", prop:svg = ICON_CHECK)
                }
            }
            text(class = "menu-item__label") {{label.clone()}}
            if move || has_meta {
                spacer()
                text(class = "menu-item__meta") {{meta.clone()}}
            }
        }
    })
}

fn heading(title: &'static str) -> AnyView {
    AnyView::new(view! {
        row(class = "panel__head") {
            text(class = "panel__title", a11y:role = Role::Heading, a11y:level = 2usize) {{title}}
        }
    })
}

/// A number written in a field: click in and type over it. Enter, or leaving the field, applies
/// what was typed when `apply` can read it; Escape puts the number back.
fn number_field(
    label: &'static str,
    shown: impl Fn() -> String + Copy + 'static,
    apply: impl Fn(&str) -> bool + Copy + 'static,
) -> AnyView {
    let field = NodeRef::new();
    let draft = RwSignal::new_local(String::new());
    let editing = RwSignal::new_local(false);
    // The field follows the number while nobody is typing in it. An effect, so the panel's build
    // never subscribes to the number and rebuilds every time it changes.
    let follow = zgui::reactive::RenderEffect::new(move |_| {
        let now = shown();
        if !editing.get_untracked() {
            draft.set(now);
        }
    });
    on_cleanup_local(move || drop(follow));
    let finish = move |keep: bool| {
        if !editing.get_untracked() {
            return;
        }
        editing.set(false);
        if keep {
            let typed = draft.get_untracked();
            apply(&typed);
        }
        draft.set(shown());
    };
    AnyView::new(view! {
        row(
            class = "num-field",
            on:focus_in = move |_| {
                if !editing.get_untracked() {
                    editing.set(true);
                    field.select_all();
                }
            },
            on:focus_out = move |_| finish(true),
            on:key_down = move |ev| match ev.key {
                Key::Named(NamedKey::Enter) => {
                    ev.prevent_default();
                    finish(true);
                    editing.set(true);
                }
                Key::Named(NamedKey::Escape) => {
                    ev.prevent_default();
                    ev.stop_propagation();
                    finish(false);
                    editing.set(true);
                }
                _ => {}
            }
        ) {
            Input(node_ref = field, value = draft, label = label)
        }
    })
}

/// Seconds as typed, as `0.4`, `+0.4s`, `-1.2` or `400ms`, in milliseconds.
pub fn parse_delay_ms(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase().replace(',', ".").replace(' ', "");
    let (num, factor) = match t.strip_suffix("ms") {
        Some(ms) => (ms.to_owned(), 1.0),
        None => (t.trim_end_matches('s').to_owned(), 1000.0),
    };
    let v: f64 = num.trim_start_matches('+').parse().ok()?;
    v.is_finite().then(|| (v * factor).round() as i64)
}

/// A rate as typed, as `1.25`, `1.25x`, `1.25×` or `125%`.
pub fn parse_speed(text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase().replace(',', ".").replace(' ', "");
    let v = match t.strip_suffix('%') {
        Some(pct) => pct.parse::<f64>().ok()? / 100.0,
        None => t.trim_end_matches(['x', '×']).parse::<f64>().ok()?,
    };
    (v.is_finite() && v > 0.0).then_some(v)
}

fn speed_panel(ctrl: Controller) -> AnyView {
    AnyView::new(view! {
        {heading("Speed")}
        row(class = "speed-dial") {
            control(class = "step-btn", tabindex = Focus::Sequential, a11y:role = Role::Button, a11y:label = "Slower", on:click = move |_| ctrl.step_speed(-1)) {
                text(class = "step-btn__text") {"−"}
            }
            box(class = "speed-dial__value") {
                {number_field("Speed", move || format!("{:.2}×", ctrl.speed.get()), move |typed| {
                    parse_speed(typed).map(|v| ctrl.set_speed(v.clamp(SPEED_MIN, SPEED_MAX))).is_some()
                })}
            }
            control(class = "step-btn", tabindex = Focus::Sequential, a11y:role = Role::Button, a11y:label = "Faster", on:click = move |_| ctrl.step_speed(1)) {
                text(class = "step-btn__text") {"+"}
            }
        }
        row(
            class = "segments",
            class:segments-even = move || ctrl.ctx.player_config.with(|c| c.speeds().len() <= 7),
            a11y:role = Role::RadioGroup,
            a11y:label = "Speed"
        ) {
            for rate in move || ctrl.ctx.player_config.with(PlayerConfig::speeds), key = |r: &f64| (*r * 100.0).round() as i32 {
                control(
                    class = "segment",
                    class:segment-on = move || (ctrl.speed.get() - rate).abs() < 0.01,
                    tabindex = Focus::Sequential,
                    on:click = move |_| ctrl.set_speed(rate),
                    a11y:role = Role::RadioButton,
                    a11y:label = format!("Speed {}", format_speed(rate)),
                    a11y:toggled_on = move || (ctrl.speed.get() - rate).abs() < 0.01
                ) {
                    text(class = "segment__text") {{format_speed(rate)}}
                }
            }
        }
    })
}

fn audio_panel(ctrl: Controller) -> AnyView {
    AnyView::new(view! {
        {heading("Audio")}
        column(class = "panel__list") {
            for track in move || ctrl.meta.with(|m| m.audio_tracks.clone()), key = |t: &TrackRow<AudioTrackId>| t.id {
                {option_row(
                    track.name.clone(),
                    track.format.clone(),
                    move || ctrl.selection.get().audio == Some(track.id),
                    move || ctrl.select_audio(Some(track.id)),
                )}
            }
        }
    })
}

fn subtitles_panel(ctrl: Controller) -> AnyView {
    let off = move || ctrl.selection.get().subtitle.is_none() && ctrl.external_sub.get().is_none();
    AnyView::new(view! {
        {heading("Subtitles")}
        column(class = "panel__list") {
            {option_row("Off".into(), String::new(), off, move || ctrl.select_subtitle(None))}
            for track in move || ctrl.meta.with(|m| m.subtitle_tracks.clone()), key = |t: &TrackRow<SubtitleTrackId>| t.id {
                {option_row(
                    track.name.clone(),
                    track.format.clone(),
                    move || ctrl.selection.get().subtitle == Some(track.id) && ctrl.external_sub.get().is_none(),
                    move || ctrl.select_subtitle(Some(track.id)),
                )}
            }
            for entry in move || ctrl.ext_subs.get().into_iter().enumerate().collect::<Vec<_>>(), key = |e: &(usize, ExtSub)| e.0 {
                {option_row(
                    entry.1.label.clone(),
                    entry.1.format.clone(),
                    move || ctrl.external_sub.get() == Some(entry.0),
                    move || ctrl.select_external(entry.0),
                )}
            }
        }
        column(class = "panel__foot") {
            row(class = "panel__row") {
                text(class = "panel__row-label") {"Timing"}
                spacer()
                control(
                    class = "step-btn",
                    tabindex = Focus::Sequential,
                    on:click = move |_| ctrl.adjust_sub_delay(-ctrl.ctx.player_config.with_untracked(PlayerConfig::subtitle_delay_step_ms)),
                    a11y:role = Role::Button,
                    a11y:label = move || format!("Subtitles {} earlier", format_delay_ms(ctrl.ctx.player_config.with(PlayerConfig::subtitle_delay_step_ms)).trim_start_matches('+'))
                ) {
                    text(class = "step-btn__text") {"−"}
                }
                box(class = "delay-val") {
                    {number_field("Subtitle delay in seconds", move || format_delay_ms(ctrl.sub_delay_ms.get()), move |typed| {
                        parse_delay_ms(typed).map(|ms| ctrl.set_sub_delay(ms)).is_some()
                    })}
                }
                control(
                    class = "step-btn",
                    tabindex = Focus::Sequential,
                    on:click = move |_| ctrl.adjust_sub_delay(ctrl.ctx.player_config.with_untracked(PlayerConfig::subtitle_delay_step_ms)),
                    a11y:role = Role::Button,
                    a11y:label = move || format!("Subtitles {} later", format_delay_ms(ctrl.ctx.player_config.with(PlayerConfig::subtitle_delay_step_ms)).trim_start_matches('+'))
                ) {
                    text(class = "step-btn__text") {"+"}
                }
            }
            control(
                class = "panel__row panel__link",
                tabindex = Focus::Sequential,
                a11y:role = Role::Button,
                a11y:label = "Subtitle style",
                on:click = move |_| ctrl.menu.set(Some(Menu::SubtitleStyle))
            ) {
                text(class = "panel__row-label") {"Style"}
                spacer()
                text(class = "menu-item__meta") {{move || ctrl.look.with(SubtitleLook::summary)}}
                vector(class = "icon icon--sm panel__chevron", prop:svg = ICON_CHEVRON_RIGHT)
            }
        }
    })
}

/// Whether the subtitles on screen take the viewer's style.
fn current_takes_style(ctrl: Controller) -> bool {
    if let Some(i) = ctrl.external_sub.get() {
        return ctrl.ext_subs.with(|s| s.get(i).is_none_or(|s| s.takes_style));
    }
    let Some(id) = ctrl.selection.get().subtitle else {
        return true;
    };
    ctrl.meta
        .with(|m| m.subtitle_tracks.iter().find(|t| t.id == id).is_none_or(|t| t.takes_style))
}

fn style_panel(ctrl: Controller) -> AnyView {
    let look = Signal::derive_local(move || ctrl.look.get());
    AnyView::new(view! {
        row(class = "panel__head") {
            control(
                class = "icon-btn panel__back",
                tabindex = Focus::Sequential,
                a11y:role = Role::Button,
                a11y:label = "Back to subtitles",
                on:click = move |_| ctrl.menu.set(Some(Menu::Subtitles))
            ) {
                vector(class = "icon icon--sm", prop:svg = ICON_BACK)
            }
            text(class = "panel__title", a11y:role = Role::Heading, a11y:level = 2usize) {"Subtitle style"}
            spacer()
            control(
                class = "panel__reset",
                class:panel__reset-hidden = move || ctrl.look.with(|l| *l == SubtitleLook::default()),
                tabindex = Focus::Sequential,
                a11y:role = Role::Button,
                a11y:label = "Reset subtitle style",
                on:click = move |_| ctrl.set_look(SubtitleLook::default())
            ) {
                text {"Reset"}
            }
        }
        if move || !current_takes_style(ctrl) {
            text(class = "panel__note") {"This track keeps its own style. The style applies to plain text subtitles such as SRT."}
        }
        column(class = "panel__scroll") {
            {crate::ui::subtitle_editor::editor(look, move |next| ctrl.set_look(next), ctrl.font_list_open)}
        }
    })
}

fn chapters_panel(ctrl: Controller, active: Memo<Option<usize>>) -> AnyView {
    AnyView::new(view! {
        {heading("Chapters")}
        column(class = "panel__list") {
            for entry in move || ctrl.meta.with(|m| m.chapters.clone()), key = |e: &(usize, i64, String, String)| e.0 {
                {option_row(
                    entry.2.clone(),
                    entry.3.clone(),
                    move || active.get() == Some(entry.0),
                    move || ctrl.jump_chapter(entry.0),
                )}
            }
        }
    })
}

fn quality_panel(ctrl: Controller) -> AnyView {
    AnyView::new(view! {
        {heading("Quality")}
        column(class = "panel__list") {
            {option_row("Auto".into(), String::new(), move || ctrl.quality.get() == Quality::Auto, move || ctrl.set_quality(Quality::Auto))}
            for variant in move || ctrl.meta.with(|m| m.variants.clone()), key = |v: &(videox::VideoTrackId, String)| v.0 {
                {option_row(
                    variant.1.clone(),
                    String::new(),
                    move || ctrl.quality.get() == Quality::Fixed(variant.0),
                    move || ctrl.set_quality(Quality::Fixed(variant.0)),
                )}
            }
        }
    })
}

/// The open panel's content.
pub(super) fn panel(ctrl: Controller, active_chapter: Memo<Option<usize>>) -> AnyView {
    match ctrl.menu.get() {
        Some(Menu::Speed) => speed_panel(ctrl),
        Some(Menu::Audio) => audio_panel(ctrl),
        Some(Menu::Subtitles) => subtitles_panel(ctrl),
        Some(Menu::SubtitleStyle) => style_panel(ctrl),
        Some(Menu::Chapters) => chapters_panel(ctrl, active_chapter),
        Some(Menu::Quality) => quality_panel(ctrl),
        Some(Menu::Episodes) => episodes::panel(ctrl),
        None => AnyView::new(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_delay_ms, parse_speed};

    #[test]
    fn reads_typed_delays_and_speeds() {
        assert_eq!(parse_delay_ms("0.4"), Some(400));
        assert_eq!(parse_delay_ms("+0.4s"), Some(400));
        assert_eq!(parse_delay_ms("-1,2"), Some(-1200));
        assert_eq!(parse_delay_ms("250ms"), Some(250));
        assert_eq!(parse_delay_ms("soon"), None);
        assert_eq!(parse_speed("1.25×"), Some(1.25));
        assert_eq!(parse_speed("1.5x"), Some(1.5));
        assert_eq!(parse_speed("150%"), Some(1.5));
        assert_eq!(parse_speed("0"), None);
    }

    #[test]
    fn formats_delay_with_needed_precision() {
        assert_eq!(super::format_delay_ms(0), "0.0s");
        assert_eq!(super::format_delay_ms(100), "+0.1s");
        assert_eq!(super::format_delay_ms(-200), "-0.2s");
        assert_eq!(super::format_delay_ms(50), "+0.05s");
        assert_eq!(super::format_delay_ms(-250), "-0.25s");
        assert_eq!(super::format_delay_ms(25), "+0.025s");
        assert_eq!(super::format_delay_ms(-5), "-0.005s");
    }
}
