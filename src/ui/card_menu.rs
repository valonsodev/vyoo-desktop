//! The menus of cards and episode rows. Each opens where the pointer asks with a right-click, from
//! the dots over the card, or beside the focused card with the Menu key or Shift+F10.

use super::detail_actions::*;
use crate::api::{EmbeddedVideo, Entry, Show};
use crate::downloads::Download;
use crate::state::{Ctx, Load, Route, fetch_then, use_ctx};
use crate::ui::icons::*;
use crate::ui::widgets::watch_route;
use zgui::geom::{CssPx, Point};
use zgui::prelude::*;
use zgui::reactive::UnsyncCallback;
use zgui::view::view::AnyView;
use zgui_ui::context_menu::ContextMenuPlace;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;

/// Where an entry's menu is, which decides what it offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuFor {
    /// A card in Continue watching, or the featured title.
    Home,
    /// A card in someone's history, whose progress may not be the viewer's to change.
    History,
    /// A row of the title's own page.
    Episode,
}

fn act(run: impl Fn() + 'static) -> UnsyncCallback<()> {
    UnsyncCallback::new(move |()| run())
}

/// What a menu is about, with the dots that open it. It must be inside a `ContextMenuTrigger`.
#[component]
fn MenuSpot(#[prop(into)] label: String, children: Children) -> impl IntoView {
    let place = ContextMenuPlace::current();
    let dots = NodeRef::new();
    // Below the dots, which are in the same corner of every card.
    let open = move || {
        let (Some(place), Some(bounds)) = (place, dots.window_bounds()) else { return };
        let scale = dots.scale();
        place.open_at(Point::new(
            CssPx(bounds.origin.x.0 / scale),
            CssPx((bounds.origin.y.0 + bounds.size.height.0) / scale + 4.0),
        ));
    };
    view! {
        box(
            class = "menu-spot",
            on:key_down = move |ev| {
                let shift_f10 = ev.key == Key::Named(NamedKey::F10) && ev.modifiers.held().shift();
                if shift_f10 || ev.key == Key::Named(NamedKey::ContextMenu) {
                    open();
                    ev.prevent_default();
                    ev.stop_propagation();
                }
            }
        ) {
            {children.into_view_once()}
            // Out of the Tab and arrow order: the Menu key opens the same menu from the card.
            control(
                class = "menu-dots",
                node_ref = dots,
                tabindex = Focus::Programmatic,
                a11y:role = Role::Button,
                a11y:label = format!("More actions for {label}"),
                on:click = move |_| open()
            ) {
                vector(class = "icon", prop:svg = ICON_MORE)
            }
        }
    }
}

/// The download action of a video's menu, which follows what its download is doing.
fn download_items(ctx: Ctx, video: EmbeddedVideo, what: &'static str) -> AnyView {
    ctx.downloads.notice_saved(&video);
    let video = StoredValue::new(video);
    let state = move || video.with_value(|v| ctx.downloads.state(&v.slug));
    AnyView::new(move || match state() {
        None | Some(Download::Failed(_)) => {
            let label = if state().is_some() { "Retry download".to_owned() } else { format!("Download {what}") };
            AnyView::new(view! {
                MenuItem(on_select = act(move || video.with_value(|v| ctx.downloads.start(ctx.api(), v)))) {
                    Icon(icon = DOWNLOAD, size = IconSize::Sm)
                    text {{label}}
                }
            })
        }
        Some(Download::Done(path)) => AnyView::new(view! {
            MenuItem(on_select = act(move || {
                let folder = path.parent().unwrap_or(&path);
                if let Err(e) = open::that_detached(folder) {
                    ctx.say_error(format!("Could not open {}: {e}", folder.display()));
                }
            })) { Icon(icon = FOLDER_OPEN, size = IconSize::Sm) "Show in folder" }
            MenuItem(destructive = true, on_select = act(move || {
                if let Err(e) = video.with_value(|v| ctx.downloads.remove(&v.slug)) {
                    ctx.say_error(format!("Could not delete the download: {e}"));
                }
            })) { Icon(icon = DELETE, size = IconSize::Sm) "Delete download" }
        }),
        Some(_) => AnyView::new(view! {
            MenuItem(on_select = act(move || video.with_value(|v| ctx.downloads.cancel(&v.slug)))) {
                Icon(icon = CLOSE, size = IconSize::Sm)
                "Cancel download"
            }
        }),
    })
}

/// Puts an episode's or movie's menu on what it holds. `changed` runs once the server has taken
/// a change that affects lists of entries.
#[component]
pub fn EntryMenu(
    entry: Entry,
    place: MenuFor,
    /// Shows a change of the watched state at once, and follows it.
    watched: RwSignal<bool>,
    #[prop(optional)]
    changed: Option<UnsyncCallback<()>>,
    children: Children,
) -> impl IntoView {
    let ctx = use_ctx();
    let show = entry.show.as_deref().cloned();
    let title = match (&show, place) {
        (Some(show), MenuFor::Home | MenuFor::History) => show.name.clone(),
        _ => entry.title(),
    };
    let title = StoredValue::new(title);
    let movie = entry.kind == "movie";
    let what = if movie { "movie" } else { "episode" };
    let route = watch_route(&entry);
    let can_play = route.is_some();
    let route = StoredValue::new_local(route);
    let percent = entry.percent();
    let started = move || !watched.get() && (0.5..95.0).contains(&percent);
    let started = Signal::derive_local(started);
    let play = move |from_start: bool| {
        let Some(route) = route.get_value() else { return };
        if let (true, Route::Watch { slug }) = (from_start, &route) {
            ctx.start_over.set_value(Some(slug.clone()));
        }
        ctx.go(route);
    };

    let details = show
        .as_ref()
        .filter(|_| place != MenuFor::Episode)
        .map(|s| Route::Details { kind: s.kind.clone(), slug: s.slug.clone() });
    let has_details = details.is_some();
    let details = StoredValue::new_local(details);

    let video = entry.videos.first().cloned();
    let mark_target = StoredValue::new((entry.id.clone(), video.as_ref().map(|v| v.id.clone())));
    let mark = move || {
        let want = !watched.get_untracked();
        watched.set(want);
        let (entry, video) = mark_target.get_value();
        fetch_then(
            ctx,
            move |api| api.set_watched(&entry, video.as_deref(), want),
            move |result| match result {
                Load::Ready(()) => if let Some(changed) = changed { changed.run(()) },
                Load::Failed(message) => {
                    let _ = watched.try_set(!want);
                    ctx.say_error(message);
                }
                Load::Loading => {}
            },
        );
    };

    let videos = StoredValue::new(entry.videos.clone());
    let info = RwSignal::new(false);
    let video = StoredValue::new(video);
    let removing = RwSignal::new(false);
    let removable = show.filter(|_| place == MenuFor::Home).map(|s| (s.kind, s.slug, s.name));
    let has_removable = removable.is_some();
    let removable = StoredValue::new(removable);
    let remove = move || {
        let Some((kind, slug, name)) = removable.get_value() else { return };
        removing.set(false);
        fetch_then(
            ctx,
            move |api| api.change_watch_status(&kind, &slug, None),
            move |result| match result {
                Load::Ready(_) => {
                    ctx.say(format!("Removed {name} from Continue watching"));
                    if let Some(changed) = changed { changed.run(()) }
                }
                Load::Failed(message) => ctx.say_error(message),
                Load::Loading => {}
            },
        );
    };

    view! {
        box(class = "menu-card") {
            ContextMenu {
                ContextMenuTrigger {
                    MenuSpot(label = title.get_value()) { {children.into_view_once()} }
                }
                ContextMenuContent(class = "card-menu") {
                    MenuLabel(class = "card-menu__title") {{title.get_value()}}
                    if move || can_play {
                        MenuItem(on_select = act(move || play(false))) {
                            Icon(icon = PLAY, size = IconSize::Sm)
                            text {{move || if started.get() { "Resume" } else { "Play" }}}
                        }
                        if move || started.get() {
                            MenuItem(on_select = act(move || play(true))) {
                                Icon(icon = REPLAY, size = IconSize::Sm)
                                "Play from the beginning"
                            }
                        }
                    }
                    if move || has_details {
                        MenuItem(on_select = act(move || if let Some(r) = details.get_value() { ctx.go(r) })) {
                            Icon(icon = INFO, size = IconSize::Sm)
                            text {{if movie { "Details" } else { "Go to series" }}}
                        }
                    }
                    MenuSeparator()
                    if move || place != MenuFor::History && ctx.has_account() {
                        MenuItem(on_select = act(mark)) {
                            Icon(icon = VISIBILITY, size = IconSize::Sm)
                            text {{move || if watched.get() { "Mark as unwatched" } else { "Mark as watched" }}}
                        }
                    }
                    {video.get_value().map_or_else(|| AnyView::new(()), |v| download_items(ctx, v, what))}
                    if move || can_play {
                        MenuItem(on_select = act(move || info.set(true))) {
                            Icon(icon = FILE, size = IconSize::Sm)
                            "File info"
                        }
                    }
                    if move || has_removable && ctx.has_account() {
                        MenuSeparator()
                        MenuItem(on_select = act(move || removing.set(true))) {
                            Icon(icon = CLOSE, size = IconSize::Sm)
                            "Remove from Continue watching"
                        }
                    }
                }
            }
            Dialog(open = Binding::controlled(Signal::derive_local(move || info.get()), move |open| info.set(open))) {
                DialogContent(class = "detail-dialog detail-dialog-wide", dismiss_control = false) {
                    {move || if info.get() {
                        AnyView::new(view! { FileInfo(videos = videos.get_value()) })
                    } else {
                        AnyView::new(())
                    }}
                }
            }
            Dialog(open = Binding::controlled(Signal::derive_local(move || removing.get()), move |open| removing.set(open))) {
                DialogContent(class = "detail-dialog", dismiss_control = false) {
                    DialogHeader {
                        DialogTitle {{format!("Remove {}?", removable.get_value().map(|r| r.2).unwrap_or_default())}}
                        DialogDescription {"It leaves Continue watching and your watchlist until you play it again. What you have watched stays marked."}
                    }
                    DialogFooter {
                        DialogClose {"Cancel"}
                        Button(on:click = move |_| remove()) {"Remove"}
                    }
                }
            }
        }
    }
}

/// Puts a title's menu on its poster: play it, open its page, or change its watch status.
#[component]
pub fn ShowMenu(
    show: Show,
    /// The title's watch status, which the poster shows too.
    status: RwSignal<String>,
    children: Children,
) -> impl IntoView {
    let ctx = use_ctx();
    let collection = show.kind == "collection";
    let title = StoredValue::new(show.name.clone());
    let target = StoredValue::new((show.kind, show.slug));
    let details = move || {
        let (kind, slug) = target.get_value();
        ctx.go(Route::Details { kind, slug });
    };
    // Lists of titles come without their videos, so playing one asks for them first.
    let play = move || {
        let (kind, slug) = target.get_value();
        fetch_then(
            ctx,
            move |api| api.show(&kind, &slug),
            move |result| match result {
                Load::Ready(show) => match play_target(&show) {
                    Some(route) => ctx.go(route),
                    None => ctx.say_error(format!("{} has nothing to play yet", show.name)),
                },
                Load::Failed(message) => ctx.say_error(message),
                Load::Loading => {}
            },
        );
    };
    let set_status = move |value: &'static str| {
        let before = status.get_untracked();
        if before == value {
            return;
        }
        status.set(value.to_owned());
        let (kind, slug) = target.get_value();
        fetch_then(
            ctx,
            move |api| api.change_watch_status(&kind, &slug, (!value.is_empty()).then_some(value)),
            move |result| {
                if let Load::Failed(message) = result {
                    let _ = status.try_set(before);
                    ctx.say_error(message);
                }
            },
        );
    };
    view! {
        box(class = "menu-card") {
            ContextMenu {
                ContextMenuTrigger {
                    MenuSpot(label = title.get_value()) { {children.into_view_once()} }
                }
                ContextMenuContent(class = "card-menu") {
                    MenuLabel(class = "card-menu__title") {{title.get_value()}}
                    if move || !collection {
                        MenuItem(on_select = act(play)) { Icon(icon = PLAY, size = IconSize::Sm) "Play" }
                    }
                    MenuItem(on_select = act(details)) { Icon(icon = INFO, size = IconSize::Sm) "Details" }
                    if move || !collection && ctx.has_account() {
                        MenuSeparator()
                        for option in move || WATCH_STATUSES.iter().copied(), key = |o: &(&str, &str)| o.0 {
                            MenuItem(on_select = act(move || set_status(option.0))) {
                                box(class = "card-menu__check") {
                                    if move || status.with(|s| s == option.0) {
                                        vector(class = "icon icon--xs", prop:svg = ICON_CHECK)
                                    }
                                }
                                {option.1}
                            }
                        }
                        if move || !status.with(String::is_empty) {
                            MenuSeparator()
                            MenuItem(on_select = act(move || set_status(""))) {
                                Icon(icon = CLOSE, size = IconSize::Sm)
                                "Remove watch status"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What playing a title starts: the movie, or the serie's next unwatched entry.
fn play_target(show: &Show) -> Option<Route> {
    if show.kind == "movie" {
        let video = show.videos.as_ref()?.first()?;
        return Some(Route::Watch { slug: video.slug.clone() });
    }
    show.next_entry.as_deref().or(show.first_entry.as_deref()).and_then(watch_route)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zgui::view::{ClassName, Dom};
    use zgui_testkit_view::Window;

    fn find(window: &Window, root: NodeId, class: &str) -> Option<NodeId> {
        let class = ClassName::new(class);
        let mut nodes = vec![root];
        while let Some(node) = nodes.pop() {
            if window.dom.tree().classes(node).contains(&class) {
                return Some(node);
            }
            nodes.extend(window.dom.tree().children(node));
        }
        None
    }

    #[test]
    fn the_dots_open_the_menu_of_the_card_and_its_items_run() {
        let window = Window::open();
        window.place(window.root, 0.0, 0.0, 800.0, 600.0);
        let played = window.scope.with(|| RwSignal::new_local(0));
        let opened = window.scope.with(|| RwSignal::new_local(0));
        let mut view = window.scope.with(|| {
            view! {
                ContextMenu {
                    ContextMenuTrigger {
                        MenuSpot(label = "Sintel") {
                            control(class = "the-card", on:click = move |_| opened.update(|n| *n += 1))
                        }
                    }
                    ContextMenuContent {
                        MenuItem(class = "the-item", on_select = act(move || played.update(|n| *n += 1))) {"Play"}
                    }
                }
            }
            .into_view()
            .build(&mut window.cx.cx())
        });
        view.mount(&window.dom_handle, window.root, None);
        window.frame();
        let overlay = window.dom.overlay_root(window.root, OverlayLayer::Popover);
        assert_eq!(find(&window, overlay, "the-item"), None);

        let dots = find(&window, window.root, "menu-dots").unwrap();
        window.place(dots, 200.0, 20.0, 32.0, 32.0);
        assert_eq!(window.click(210.0, 30.0).target, Some(dots));
        window.frame();
        let item = find(&window, overlay, "the-item").expect("the menu is open");
        window.place(item, 200.0, 60.0, 150.0, 30.0);
        window.click(210.0, 70.0);
        window.frame();
        assert_eq!((played.get_untracked(), opened.get_untracked()), (1, 0));
        view.unmount(&window.dom_handle);
    }

    fn video(slug: &str) -> EmbeddedVideo {
        EmbeddedVideo { slug: slug.into(), ..EmbeddedVideo::default() }
    }

    fn entry(slug: &str) -> Option<Box<Entry>> {
        Some(Box::new(Entry { videos: vec![video(slug)], ..Entry::default() }))
    }

    #[test]
    fn plays_the_movie_or_the_next_entry_of_a_serie() {
        let plays = |show: Show| play_target(&show);
        let watch = |slug: &str| Some(Route::Watch { slug: slug.into() });
        let serie = Show { kind: "serie".into(), first_entry: entry("e1"), ..Show::default() };
        assert_eq!(plays(serie.clone()), watch("e1"));
        assert_eq!(plays(Show { next_entry: entry("e3"), ..serie }), watch("e3"));
        let movie = Show { kind: "movie".into(), ..Show::default() };
        assert_eq!(plays(movie.clone()), None);
        assert_eq!(plays(Show { videos: Some(vec![video("m")]), ..movie }), watch("m"));
    }
}
