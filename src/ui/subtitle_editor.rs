//! The subtitle style editor, the same in the player's Style panel and in Settings: any
//! installed font, any size, any colour, and a position set by dragging or with a slider.

use crate::subtitle_style::{self as style, SubtitleLook};
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, RenderEffect, StoredValue};
use zgui::view::view::AnyView;
use zgui_ui::overlay::{AnchoredSurfaceProps, OverlayState};
use zgui_ui::prelude::*;

/// Colours most people reach for first, before the sliders.
const SWATCHES: [u32; 8] = [
    0xFFFF_FFFF, 0xFFE1_4BFF, 0x7FE7_F0FF, 0x9BE38AFF, 0xFF9AA2FF, 0xC8C8_C8FF, 0x5A5A_5AFF, 0x0000_00FF,
];

/// Which colour's picker is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Text,
    Edge,
    Background,
}

impl Which {
    fn label(self) -> &'static str {
        match self {
            Which::Text => "Text colour",
            Which::Edge => "Edge colour",
            Which::Background => "Background colour",
        }
    }

    fn get(self, look: &SubtitleLook) -> u32 {
        match self {
            Which::Text => look.text_rgba(),
            Which::Edge => look.edge_rgba(),
            Which::Background => look.background_rgba(),
        }
    }

    fn set(self, look: &mut SubtitleLook, rgba: u32) {
        let hex = style::hex(rgba);
        match self {
            Which::Text => look.color = hex,
            Which::Edge => look.edge_color = hex,
            Which::Background => look.background = hex,
        }
    }
}

/// Runs the last of a burst of calls once they stop, as a slider drag ends.
#[derive(Clone, Copy)]
pub struct Debounce(StoredValue<Option<zgui::view::time::TimeoutHandle>, LocalStorage>);

impl Debounce {
    pub fn new() -> Self {
        Self(StoredValue::new_local(None))
    }

    pub fn run(self, ms: u64, f: impl FnOnce() + 'static) {
        match Timers::current() {
            Some(timers) => {
                let handle = timers.set_timeout(std::time::Duration::from_millis(ms), f);
                let _ = self.0.try_set_value(Some(handle));
            }
            None => f(),
        }
    }
}

fn row(label: &'static str, control: impl IntoView + 'static) -> AnyView {
    AnyView::new(view! {
        row(class = "style-row") {
            text(class = "style-row__label") {{label}}
            row(class = "style-row__control") {{control}}
        }
    })
}

fn segments(
    label: &'static str,
    choices: &'static [(&'static str, &'static str)],
    current: impl Fn() -> &'static str + Copy + 'static,
    pick: impl Fn(&'static str) + Copy + 'static,
) -> AnyView {
    AnyView::new(view! {
        row(class = "segments segments--fill", a11y:role = Role::RadioGroup, a11y:label = label) {
            for choice in move || choices.to_vec(), key = |c: &(&str, &str)| c.0 {
                control(
                    class = "segment",
                    class:segment-on = move || current() == choice.0,
                    tabindex = Focus::Sequential,
                    a11y:role = Role::RadioButton,
                    a11y:label = choice.1,
                    a11y:toggled_on = move || current() == choice.0,
                    on:click = move |_| pick(choice.0)
                ) {
                    text(class = "segment__text") {{choice.1}}
                }
            }
        }
    })
}

/// A slider with its value written beside it.
fn slider(
    label: &'static str,
    (min, max, step): (f64, f64, f64),
    value: impl Fn() -> f64 + Copy + 'static,
    set: impl Fn(f64) + Clone + 'static,
    show: impl Fn(f64) -> String + Copy + 'static,
) -> AnyView {
    let current = Signal::derive_local(value);
    AnyView::new(view! {
        Slider(
            class = "style-slider",
            value = Binding::controlled(current, set),
            min = min,
            max = max,
            step = step,
            label = label
        )
        text(class = "style-row__value") {{move || show(value())}}
    })
}

/// A swatch that opens the colour picker for `which` under its row.
fn swatch(which: Which, look: Signal<SubtitleLook, LocalStorage>, open: RwSignal<Option<Which>>) -> AnyView {
    AnyView::new(view! {
        control(
            class = "swatch-btn",
            class:swatch-btn-open = move || open.get() == Some(which),
            tabindex = Focus::Sequential,
            a11y:role = Role::Button,
            a11y:label = which.label(),
            a11y:expanded = move || open.get() == Some(which),
            on:click = move |_| open.update(|o| *o = if *o == Some(which) { None } else { Some(which) })
        ) {
            box(class = "swatch-btn__check") {
                box(class = "swatch-btn__fill", style:background-color = move || Some(style::css(look.with(|l| which.get(l)))))
            }
            text(class = "swatch-btn__hex") {{move || style::hex(look.with(|l| which.get(l)))[..7].to_owned()}}
        }
    })
}

/// Hue, saturation, brightness and opacity sliders, quick swatches and a hex field.
fn picker(
    which: Which,
    look: Signal<SubtitleLook, LocalStorage>,
    set: impl Fn(SubtitleLook) + Copy + 'static,
) -> AnyView {
    // Kept apart from the colour so hue survives a trip through grey.
    let hsv = RwSignal::new_local(look.with_untracked(|l| style::to_hsv(which.get(l))));
    let alpha = move || look.with(|l| which.get(l) & 0xFF);
    let write = move |rgba: u32| {
        let mut next = look.get_untracked();
        which.set(&mut next, rgba);
        set(next);
    };
    let from_hsv = move |(h, s, v): (f32, f32, f32)| {
        hsv.set((h, s, v));
        write(style::from_hsv(h, s, v, look.with_untracked(|l| which.get(l) & 0xFF)));
    };
    let draft = RwSignal::new_local(style::hex(look.with_untracked(|l| which.get(l))));
    // A colour set elsewhere rewrites the field, unless the field already says it.
    let sync = RenderEffect::new(move |_| {
        let rgba = look.with(|l| which.get(l));
        if draft.with_untracked(|d| style::parse_hex(d)) != Some(rgba) {
            draft.set(style::hex(rgba));
        }
    });
    let typed = RenderEffect::new(move |_| {
        if let Some(rgba) = draft.with(|d| style::parse_hex(d))
            && look.with_untracked(|l| which.get(l)) != rgba
        {
            hsv.set(style::to_hsv(rgba));
            write(rgba);
        }
    });
    on_cleanup_local(move || {
        drop(sync);
        drop(typed);
    });
    AnyView::new(view! {
        column(class = "color-picker", a11y:role = Role::Group, a11y:label = which.label()) {
            row(class = "color-picker__swatches") {
                for rgba in move || SWATCHES.to_vec(), key = |c: &u32| *c {
                    control(
                        class = "color-dot",
                        class:color-dot-on = move || look.with(|l| which.get(l) | 0xFF) == rgba,
                        tabindex = Focus::Sequential,
                        a11y:role = Role::Button,
                        a11y:label = style::hex(rgba)[..7].to_owned(),
                        style:background-color = style::css(rgba),
                        on:click = move |_| {
                            let rgba = (rgba & 0xFFFF_FF00) | look.with_untracked(|l| which.get(l) & 0xFF).max(1);
                            hsv.set(style::to_hsv(rgba));
                            write(rgba);
                        }
                    )
                }
            }
            row(class = "color-picker__row color-picker__row--hue") {
                text(class = "color-picker__label") {"Hue"}
                {slider("Hue", (0.0, 359.0, 1.0), move || f64::from(hsv.get().0), move |h| {
                    let (_, s, v) = hsv.get_untracked();
                    from_hsv((h as f32, s, v));
                }, |h| format!("{h:.0}°"))}
            }
            row(class = "color-picker__row") {
                text(class = "color-picker__label") {"Saturation"}
                {slider("Saturation", (0.0, 100.0, 1.0), move || f64::from(hsv.get().1 * 100.0), move |s| {
                    let (h, _, v) = hsv.get_untracked();
                    from_hsv((h, s as f32 / 100.0, v));
                }, |s| format!("{s:.0}%"))}
            }
            row(class = "color-picker__row") {
                text(class = "color-picker__label") {"Brightness"}
                {slider("Brightness", (0.0, 100.0, 1.0), move || f64::from(hsv.get().2 * 100.0), move |v| {
                    let (h, s, _) = hsv.get_untracked();
                    from_hsv((h, s, v as f32 / 100.0));
                }, |v| format!("{v:.0}%"))}
            }
            row(class = "color-picker__row") {
                text(class = "color-picker__label") {"Opacity"}
                {slider("Opacity", (0.0, 100.0, 1.0), move || f64::from(alpha()) / 2.55, move |a| {
                    let rgba = look.with_untracked(|l| which.get(l));
                    write((rgba & 0xFFFF_FF00) | (a * 2.55).round().clamp(0.0, 255.0) as u32);
                }, |a| format!("{a:.0}%"))}
            }
            row(class = "color-picker__row") {
                text(class = "color-picker__label") {"Hex"}
                box(class = "color-picker__hex") {
                    Input(value = draft, label = format!("{} as hex", which.label()), placeholder = "#RRGGBBAA")
                }
            }
        }
    })
}

/// Height of one row in the font list, declared for the virtual list.
const FONT_ROW: f32 = 30.0;

/// Installed families matching `query`: names starting with it first, then names containing it.
/// `None` stands for the file's own font, offered while nothing is typed.
pub fn matching_fonts(families: &[String], query: &str) -> Vec<Option<String>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return std::iter::once(None).chain(families.iter().cloned().map(Some)).collect();
    }
    let mut starts = Vec::new();
    let mut contains = Vec::new();
    for family in families {
        let lower = family.to_lowercase();
        if lower.starts_with(&query) {
            starts.push(Some(family.clone()));
        } else if lower.contains(&query) {
            contains.push(Some(family.clone()));
        }
    }
    starts.extend(contains);
    starts
}

/// Rows of the font list in view at once; the list is this many rows tall.
const FONT_ROWS_SHOWN: f32 = 9.0;

/// The font combobox: a field that names the font and is typed into to search every installed
/// family, with the matches floating under it. Only the rows in view are built, so typing stays
/// quick with thousands of fonts. `listing` is true while the list is open; it is drawn above the
/// page, outside whatever panel holds the field.
fn font_box(
    look: Signal<SubtitleLook, LocalStorage>,
    set: impl Fn(SubtitleLook) + Copy + 'static,
    listing: RwSignal<bool>,
) -> AnyView {
    let anchor = NodeRef::new();
    let field = NodeRef::new();
    let list = NodeRef::new();
    let state = OverlayState::uncontrolled(false, None).anchored_to(anchor);
    let name = move || look.with(|l| l.font.clone().unwrap_or_default());
    // Read without subscribing: the panel around this is rebuilt from what its build reads, and
    // a rebuild in the middle of a slider drag drops the drag.
    let text = RwSignal::new_local(look.with_untracked(|l| l.font.clone().unwrap_or_default()));
    // What the field holds is a search only once something is typed; until then it names the
    // font and the list shows every family.
    let typed = RwSignal::new_local(false);
    let active = RwSignal::new_local(0usize);
    let found = Memo::new(move |_| {
        let query = if typed.get() { text.get() } else { String::new() };
        matching_fonts(style::families(), &query)
    });
    let count = Signal::derive_local(move || found.with(Vec::len));

    let mirror = RenderEffect::new(move |_| {
        let _ = listing.try_set(state.is_open());
    });
    // A font chosen elsewhere, such as by Reset, shows in the field when nobody is typing.
    let follow = RenderEffect::new(move |_| {
        let current = name();
        if !typed.get_untracked() {
            text.set(current);
        }
    });
    on_cleanup_local(move || {
        drop(mirror);
        drop(follow);
        let _ = listing.try_set(false);
    });

    let open = move || {
        if !state.is_open_untracked() {
            typed.set(false);
            let chosen = look.with_untracked(|l| l.font.clone());
            active.set(found.with_untracked(|f| f.iter().position(|e| *e == chosen)).unwrap_or(0));
            state.open();
        }
    };
    let close = move || {
        state.close();
        typed.set(false);
        text.set(name());
    };
    let pick = move |family: Option<String>| {
        let mut next = look.get_untracked();
        next.font = family;
        set(next);
        typed.set(false);
        text.set(name());
        state.close();
    };
    let reveal = move |index: usize| {
        let pos = list.scroll_position();
        let row = FONT_ROW * list.scale();
        let top = pos.offset.y.0;
        let height = pos.scrollport.height.0;
        let y = index as f32 * row;
        let to = if y < top {
            y
        } else if y + row > top + height {
            y + row - height
        } else {
            return;
        };
        list.scroll_to(
            ScrollTarget::Offset(zgui::geom::Point::new(zgui::geom::DevicePx(0.0), zgui::geom::DevicePx(to))),
            ScrollBehavior::Instant,
        );
    };
    let step = move |by: isize| {
        let total = count.get_untracked();
        if total == 0 {
            return;
        }
        let next = (active.get_untracked() as isize + by).clamp(0, total as isize - 1) as usize;
        active.set(next);
        reveal(next);
    };

    let row = move |index: usize| {
        let entry = move || found.with(|f| f.get(index).cloned());
        view! {
            control(
                class = "font-option",
                class:font-option-active = move || active.get() == index,
                class:font-option-on = move || {
                    let chosen = look.with(|l| l.font.clone());
                    entry().is_some_and(|e| e == chosen)
                },
                a11y:role = Role::Button,
                a11y:label = move || entry().flatten().unwrap_or_else(|| "File's font".into()),
                on:pointer_move = move |_| {
                    if active.get_untracked() != index {
                        active.set(index);
                    }
                },
                on:click = move |_| {
                    if let Some(e) = entry() {
                        pick(e);
                    }
                }
            ) {
                text(class = "font-option__name") {{move || entry().flatten().unwrap_or_else(|| "File's font".into())}}
            }
        }
    };

    AnyView::new(view! {
        row(
            class = "font-box",
            class:font-box-open = move || state.is_open(),
            node_ref = anchor,
            on:focus_in = move |_| {
                open();
                field.select_all();
            },
            on:key_down = move |ev| match ev.key {
                Key::Named(NamedKey::ArrowDown) => { ev.prevent_default(); open(); step(1); }
                Key::Named(NamedKey::ArrowUp) => { ev.prevent_default(); open(); step(-1); }
                Key::Named(NamedKey::PageDown) => { ev.prevent_default(); step(FONT_ROWS_SHOWN as isize); }
                Key::Named(NamedKey::PageUp) => { ev.prevent_default(); step(-(FONT_ROWS_SHOWN as isize)); }
                Key::Named(NamedKey::Enter) => {
                    ev.prevent_default();
                    if state.is_open_untracked() {
                        if let Some(e) = found.with_untracked(|f| f.get(active.get_untracked()).cloned()) {
                            pick(e);
                        }
                    } else {
                        open();
                    }
                }
                Key::Named(NamedKey::Escape) if state.is_open_untracked() => {
                    ev.prevent_default();
                    ev.stop_propagation();
                    close();
                }
                Key::Named(NamedKey::Tab) => close(),
                _ => {}
            }
        ) {
            Input(
                node_ref = field,
                class = "font-box__field",
                value = text,
                on_change = UnsyncCallback::new(move |_: String| {
                    typed.set(true);
                    active.set(0);
                    open();
                    list.scroll_to(
                        ScrollTarget::Offset(zgui::geom::Point::new(zgui::geom::DevicePx(0.0), zgui::geom::DevicePx(0.0))),
                        ScrollBehavior::Instant,
                    );
                }),
                label = "Font",
                placeholder = "File's font"
            )
            text(class = "font-box__count") {{move || if typed.get() {
                match count.get() { 1 => "1 font".to_owned(), n => format!("{n} fonts") }
            } else {
                String::new()
            }}}
        }
        AnchoredSurface(state = state, class = "font-list", role = Role::ListBox, dismiss_on_escape = false) {
            if move || count.get() == 0 {
                text(class = "font-list__empty") {"No installed font by that name"}
            }
            if move || count.get() > 0 {
                VirtualList(
                    node_ref = list,
                    class = "font-list__rows",
                    count = count,
                    row_size = FONT_ROW,
                    label = "Fonts",
                    row = row
                )
            }
        }
    })
}

/// Every setting of the style. `set` gets each change as it happens, slider drags included.
/// `listing` is true while the font list is open; it floats above the page, so a panel that
/// closes on outside presses must leave it be.
pub fn editor(
    look: Signal<SubtitleLook, LocalStorage>,
    set: impl Fn(SubtitleLook) + Copy + 'static,
    listing: RwSignal<bool>,
) -> AnyView {
    let open = RwSignal::new(None::<Which>);
    // Reading the installed fonts takes a moment, so it starts now on a worker, not on the
    // first press of the font button.
    std::thread::spawn(|| {
        style::families();
    });
    let change = move |f: &dyn Fn(&mut SubtitleLook)| {
        let mut next = look.get_untracked();
        f(&mut next);
        set(next);
    };
    let picker_for = move |which: Which| {
        AnyView::new(view! {
            if move || open.get() == Some(which) {
                {picker(which, look, set)}
            }
        })
    };
    AnyView::new(view! {
        column(class = "style-editor") {
            {row("Font", view! {
                {font_box(look, set, listing)}
                control(
                    class = "segment segment--bold",
                    class:segment-on = move || look.with(|l| l.bold),
                    tabindex = Focus::Sequential,
                    a11y:role = Role::CheckBox,
                    a11y:label = "Bold",
                    a11y:toggled_on = move || look.with(|l| l.bold),
                    on:click = move |_| change(&|l| l.bold = !l.bold)
                ) {
                    text(class = "segment__text") {"B"}
                }
            })}
            {row("Size", slider("Size", (f64::from(style::SIZE_RANGE.0) * 100.0, f64::from(style::SIZE_RANGE.1) * 100.0, 5.0),
                move || f64::from(look.with(|l| l.size()) * 100.0),
                move |v| change(&|l| l.size = v as f32 / 100.0),
                |v| format!("{v:.0}%")))}
            {row("Colour", swatch(Which::Text, look, open))}
            {picker_for(Which::Text)}
            {row("Edge", view! {
                {segments("Edge", &style::EDGES, move || look.with(|l| l.edge_kind()), move |v| change(&|l| l.edge = v.to_owned()))}
                {swatch(Which::Edge, look, open)}
            })}
            {picker_for(Which::Edge)}
            if move || look.with(|l| l.edge_kind() != "none") {
                {row("Edge width", slider("Edge width", (0.0, f64::from(style::EDGE_WIDTH_MAX) * 1000.0, 0.5),
                    move || f64::from(look.with(|l| l.edge_width()) * 1000.0),
                    move |v| change(&|l| l.edge_width = v as f32 / 1000.0),
                    |v| format!("{:.1}×", v / 5.0)))}
            }
            {row("Background", view! {
                {swatch(Which::Background, look, open)}
                {slider("Background opacity", (0.0, 100.0, 1.0),
                    move || f64::from(look.with(|l| l.background_rgba() & 0xFF)) / 2.55,
                    move |a| change(&|l| {
                        let rgba = l.background_rgba();
                        l.background = style::hex((rgba & 0xFFFF_FF00) | (a * 2.55).round().clamp(0.0, 255.0) as u32);
                    }),
                    |a| format!("{a:.0}%"))}
            })}
            {picker_for(Which::Background)}
        }
    })
}

/// Where a pointer sits in `frame`, as fractions of its width and height from the top left.
pub fn point_in(frame: NodeRef, x_css: f32, y_css: f32) -> Option<(f32, f32)> {
    let bounds = frame.window_bounds()?;
    if bounds.size.width.0 <= 0.0 || bounds.size.height.0 <= 0.0 {
        return None;
    }
    let scale = frame.scale();
    Some((
        (x_css * scale - bounds.origin.x.0) / bounds.size.width.0,
        (y_css * scale - bounds.origin.y.0) / bounds.size.height.0,
    ))
}

/// A drag that moves the subtitles by as much as the pointer moves, from where they were when
/// it started.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Drag {
    /// The pointer when it pressed, as fractions of the frame.
    pub from: (f32, f32),
    /// The style's centre and height above the bottom then.
    pub start: (f32, f32),
}

impl Drag {
    pub fn begin(frame: NodeRef, x: f32, y: f32, look: &SubtitleLook) -> Option<Self> {
        Some(Self { from: point_in(frame, x, y)?, start: (look.center(), look.position()) })
    }

    /// The look with the subtitles where the pointer has taken them.
    pub fn moved(self, frame: NodeRef, x: f32, y: f32, look: &SubtitleLook) -> Option<SubtitleLook> {
        let (px, py) = point_in(frame, x, y)?;
        let mut next = look.clone();
        next.center = (self.start.0 + px - self.from.0).clamp(style::CENTER_RANGE.0, style::CENTER_RANGE.1);
        next.position = (self.start.1 - (py - self.from.1)).clamp(0.0, style::POSITION_MAX);
        Some(next)
    }
}

/// Arrow keys nudge the subtitles half a percent; returns the look moved, if the key was one.
pub fn nudge(key: &Key, look: &SubtitleLook) -> Option<SubtitleLook> {
    let (dx, dy) = match key {
        Key::Named(NamedKey::ArrowLeft) => (-0.005, 0.0),
        Key::Named(NamedKey::ArrowRight) => (0.005, 0.0),
        Key::Named(NamedKey::ArrowUp) => (0.0, 0.005),
        Key::Named(NamedKey::ArrowDown) => (0.0, -0.005),
        _ => return None,
    };
    let mut next = look.clone();
    next.center = (look.center() + dx).clamp(style::CENTER_RANGE.0, style::CENTER_RANGE.1);
    next.position = (look.position() + dy).clamp(0.0, style::POSITION_MAX);
    Some(next)
}

/// Back to the centre, just above the bottom.
pub fn recentred(look: &SubtitleLook) -> SubtitleLook {
    let default = SubtitleLook::default();
    SubtitleLook { center: default.center, position: default.position, ..look.clone() }
}

/// The letter height libass gives a plain text track, as a fraction of the picture: FFmpeg's
/// 16 point style on a 288 line script.
pub const TRUE_SIZE: f32 = 16.0 / 288.0;

/// CSS for one line drawn in `look`, in a frame `frame_height` pixels tall, with letters
/// `size_ratio` of the frame at 100%.
pub fn line_css(look: &SubtitleLook, frame_height: f32, size_ratio: f32) -> [(&'static str, String); 6] {
    let width = (look.edge_width() * frame_height).max(0.5);
    let edge = style::css(look.edge_rgba());
    let shadow = match look.edge_kind() {
        "outline" => {
            let w = format!("{width:.1}px");
            format!("{w} 0 0 {edge}, -{w} 0 0 {edge}, 0 {w} 0 {edge}, 0 -{w} 0 {edge}, {w} {w} 0 {edge}, -{w} -{w} 0 {edge}, {w} -{w} 0 {edge}, -{w} {w} 0 {edge}")
        }
        "shadow" => format!("{width:.1}px {width:.1}px {:.1}px {edge}", width * 0.6),
        _ => "none".to_owned(),
    };
    [
        ("color", style::css(look.text_rgba())),
        ("background-color", style::css(look.background_rgba())),
        ("text-shadow", shadow),
        ("font-family", look.font.clone().unwrap_or_else(|| "sans-serif".into())),
        ("font-size", format!("{:.1}px", frame_height * size_ratio * look.size())),
        ("font-weight", if look.bold { "700" } else { "500" }.to_owned()),
    ]
}

/// A frame with one line in `look`, dragged anywhere to place it, as the player's subtitles are.
pub fn preview(look: Signal<SubtitleLook, LocalStorage>, set: impl Fn(SubtitleLook) + Copy + 'static) -> AnyView {
    const HEIGHT: f32 = 200.0;
    let frame = NodeRef::new();
    let drag = RwSignal::new_local(None::<Drag>);
    let prop = move |i: usize| move || Some(look.with(|l| line_css(l, HEIGHT, 0.1)[i].1.clone()));
    // A centred line sits midway between uneven side padding, as libass places it between margins.
    let side = move |left: bool| {
        move || {
            let c = look.with(|l| l.center());
            let pad = if left { (2.0 * c - 1.0).max(0.0) } else { (1.0 - 2.0 * c).max(0.0) };
            Some(format!("{:.3}%", pad * 100.0))
        }
    };
    let end = move |ev: &mut EventCx<'_, events::PointerUp>| {
        if drag.get_untracked().is_some() {
            drag.set(None);
            ev.release_pointer();
        }
    };
    AnyView::new(view! {
        column(
            class = "sub-preview",
            class:sub-preview-dragging = move || drag.with(Option::is_some),
            node_ref = frame,
            style:padding-left = side(true),
            style:padding-right = side(false)
        ) {
            spacer()
            control(
                class = "sub-preview__line",
                tabindex = Focus::Sequential,
                a11y:role = Role::Slider,
                a11y:label = "Subtitle position. Drag it, or use the arrow keys. Double-click to centre it",
                style:margin-bottom = move || Some(format!("{:.1}px", look.with(|l| l.position()) * HEIGHT)),
                style:color = prop(0),
                style:background-color = prop(1),
                style:text-shadow = prop(2),
                style:font-family = prop(3),
                style:font-size = prop(4),
                style:font-weight = prop(5),
                on:pointer_down = move |ev| {
                    if ev.button == Some(PointerButton::Primary)
                        && let Some(d) = look.with_untracked(|l| Drag::begin(frame, ev.position.x.0, ev.position.y.0, l))
                    {
                        ev.capture_pointer();
                        drag.set(Some(d));
                    }
                },
                on:pointer_move = move |ev| {
                    if let Some(d) = drag.get_untracked()
                        && let Some(next) = look.with_untracked(|l| d.moved(frame, ev.position.x.0, ev.position.y.0, l))
                    {
                        set(next);
                    }
                },
                on:pointer_up = end,
                on:pointer_cancel = move |ev| {
                    if drag.get_untracked().is_some() {
                        drag.set(None);
                        ev.release_pointer();
                    }
                },
                on:double_click = move |_| set(look.with_untracked(recentred)),
                on:key_down = move |ev| {
                    if let Some(next) = look.with_untracked(|l| nudge(&ev.key, l)) {
                        ev.prevent_default();
                        set(next);
                    }
                }
            ) {
                text {"Drag me anywhere. Double-click to centre."}
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::matching_fonts;

    #[test]
    fn lists_names_starting_with_the_search_first() {
        let families: Vec<String> = ["Adwaita Sans", "DejaVu Sans", "Noto Sans", "Sans Forgetica"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let all = matching_fonts(&families, "  ");
        assert_eq!(all.len(), 5);
        assert_eq!(all[0], None);
        let sans: Vec<_> = matching_fonts(&families, "SANS").into_iter().flatten().collect();
        assert_eq!(sans, ["Sans Forgetica", "Adwaita Sans", "DejaVu Sans", "Noto Sans"]);
        assert!(matching_fonts(&families, "zzz").is_empty());
    }
}
