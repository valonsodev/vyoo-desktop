//! Window-wide keyboard shortcuts and arrow-key focus movement for the browsing screens.
//!
//! The player has its own keys and takes them first; this handler leaves its screen alone.

use crate::shortcuts::Action;
use crate::state::{Ctx, Route, Section, SettingsTab, Spot};
use zgui::prelude::*;
use zgui::geom::DevicePx;
use zgui::view::{HostHandle, NodeId, ScrollBehavior, ScrollTarget, current_host, focus_is_text_entry};

/// Built-in navigation keys that are always active and not remapped.
pub const BUILTIN_SHORTCUTS: [(&str, &str); 5] = [
    ("Arrow keys", "Move between titles, rows and buttons"),
    ("Enter or Space", "Open or press what has focus"),
    ("Menu or Shift+F10", "Open the menu of a title or episode"),
    ("Esc in search", "Clear the search, then go to the results"),
    ("0–9 in player", "Seek to 0–90% of the video"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// What the app's root does with a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// Not a shortcut: the key goes on as usual.
    Ignored,
    /// The shortcut ran.
    Handled,
    /// Focus moves to this node. The caller asks the event for it, so the move counts as a
    /// keyboard move and the focus ring shows.
    Focus(NodeId),
}

/// Handles a key that reached the app's root.
pub fn handle(ctx: Ctx, key: &Key, modifiers: Modifiers) -> Outcome {
    if ctx.capturing_shortcut.get_untracked() {
        return Outcome::Ignored;
    }
    let route = ctx.route.get_untracked();
    if matches!(route, Route::Watch { .. } | Route::Login) {
        return Outcome::Ignored;
    }
    let typing = focus_is_text_entry();
    let in_search = ctx.search_field.get_untracked().is_some_and(|search| {
        current_host()
            .and_then(|host| host.focused().get_untracked())
            .is_some_and(|focused| current_host().is_some_and(|h| h.contains(search, focused)))
    });
    let matched = |action: Action| {
        ctx.shortcuts
            .with_untracked(|s| s.matches_browsing(action, key, modifiers, typing))
    };

    if matched(Action::Search) {
        focus_search(ctx);
        return Outcome::Handled;
    }
    if matched(Action::Home) {
        ctx.open_section(Section::Home);
        return Outcome::Handled;
    }
    if matched(Action::Library) {
        ctx.open_section(Section::Library);
        return Outcome::Handled;
    }
    if matched(Action::Settings) {
        ctx.go(Route::Settings { tab: SettingsTab::Client });
        return Outcome::Handled;
    }

    // The Library is a sub-page too when a search typed on another screen opened it.
    let sub_page = matches!(route, Route::Details { .. } | Route::Settings { .. } | Route::Profile { .. } | Route::Person { .. } | Route::Studio { .. })
        || matches!(route, Route::Library) && ctx.can_go_back();
    if matched(Action::Back) && sub_page {
        ctx.back();
        return Outcome::Handled;
    }
    if matched(Action::Forward) {
        ctx.go_forward();
        return Outcome::Handled;
    }

    let held = modifiers.held();
    if held.alt() || held.control() || held.meta() {
        return Outcome::Ignored;
    }
    let direction = match key {
        Key::Named(NamedKey::ArrowUp) => Direction::Up,
        Key::Named(NamedKey::ArrowDown) => Direction::Down,
        Key::Named(NamedKey::ArrowLeft) => Direction::Left,
        Key::Named(NamedKey::ArrowRight) => Direction::Right,
        _ => return Outcome::Ignored,
    };
    // A text field keeps its arrows for the caret, except Down from the search, which goes to
    // the results.
    if typing && !(in_search && direction == Direction::Down) {
        return Outcome::Ignored;
    }
    let found = if in_search {
        ctx.search_panel.focusables().first().copied().or_else(|| first_in_page(ctx))
    } else {
        move_focus(ctx, direction)
    };
    match found {
        Some(node) => Outcome::Focus(node),
        None => Outcome::Handled,
    }
}

/// Where the current page is scrolled and which of its controls has the keyboard.
pub fn spot(ctx: Ctx) -> Spot {
    let Some(page) = ctx.page_scroll.get_untracked() else { return Spot::default() };
    let scroll = ctx.page_scroll.scroll_offset().y.0;
    let focus = current_host().and_then(|host| {
        let focused = host.focused().get_untracked()?;
        let controls = host.focusables(page);
        let index = controls.iter().position(|n| *n == focused)?;
        Some((index, controls.len()))
    });
    Spot { scroll, focus }
}

/// Puts the pending spot back once the opening page has loaded, for the life of the app.
///
/// The page loads its content after it appears. The effect follows the page's scroll position,
/// which layout updates as the content grows, and acts once the page is tall enough for the
/// saved offset and has as many controls as it had, so the focused one is the same control. A
/// scroll from here runs against the layout that the observation reported.
pub fn restore_spots(ctx: Ctx) -> zgui::reactive::RenderEffect<()> {
    let position = ctx
        .page_scroll
        .observe_scroll_while(move || ctx.pending_spot.with(Option::is_some));
    zgui::reactive::RenderEffect::new(move |_| {
        let Some(spot) = ctx.pending_spot.get() else { return };
        let position = position.get();
        let (Some(host), Some(page)) = (current_host(), ctx.page_scroll.get()) else { return };
        let reach = position.content_size.height.0 - position.scrollport.height.0;
        if position.scrollport.height.0 <= 0.0 || reach < spot.scroll - 1.0 {
            return;
        }
        let controls = host.focusables(page);
        if spot.focus.is_some_and(|(_, count)| controls.len() < count) {
            return;
        }
        ctx.pending_spot.set(None);
        let offset = zgui::geom::Point::new(DevicePx(0.0), DevicePx(spot.scroll));
        host.scroll_to(page, ScrollTarget::Offset(offset), ScrollBehavior::Instant);
        if let Some(node) = spot.focus.and_then(|(index, _)| controls.get(index).copied()) {
            host.focus(node);
            // A card in a row that scrolls sideways comes back into view there.
            host.scroll_to(node, ScrollTarget::IntoView, ScrollBehavior::Instant);
        }
    })
}

/// Puts the keyboard in the header's search field, with its text selected.
pub fn focus_search(ctx: Ctx) {
    if ctx.search_field.get_untracked().is_none() {
        return;
    }
    ctx.search_field.focus();
    ctx.search_field.select_all();
}

/// The first search result, or else the first control below the header other than Back, scrolled
/// into view: where Down from the search goes.
pub fn first_in_page(ctx: Ctx) -> Option<NodeId> {
    let (host, root) = (current_host()?, ctx.app.get_untracked()?);
    let header = ctx.header.get_untracked();
    let back = ctx.back_link.get_untracked();
    let result = ctx.results.focusables().first().copied();
    let target = result.or_else(|| host.focusables(root).into_iter().find(|n| {
        !header.is_some_and(|h| host.contains(h, *n))
            && back != Some(*n)
            && rect(&host, *n).is_some_and(|r| r.w > 0.0)
    }))?;
    reveal(&host, ctx, target, Direction::Down);
    Some(target)
}

/// Finds the nearest focusable control in `direction` and scrolls it into view, for the caller
/// to focus. With nothing focused, the first control below the header is chosen.
pub fn move_focus(ctx: Ctx, direction: Direction) -> Option<NodeId> {
    let (Some(host), Some(root)) = (current_host(), ctx.app.get_untracked()) else {
        return None;
    };
    let focused = host.focused().get_untracked();
    // The search's panel lies over the page, so the arrows stay in it, and Up leads back out to
    // the search field.
    let panel = ctx.search_panel.get_untracked().filter(|p| focused.is_some_and(|f| host.contains(*p, f)));
    let field = ctx.search_field.get_untracked().filter(|_| panel.is_some());
    let boxes: Vec<(NodeId, Rect)> = host
        .focusables(panel.unwrap_or(root))
        .into_iter()
        .filter_map(|node| Some((node, rect(&host, node)?)))
        .filter(|(_, r)| r.w > 0.0 && r.h > 0.0)
        .collect();
    let header = ctx.header.get_untracked();
    let in_header = |node: NodeId| header.is_some_and(|h| host.contains(h, node));
    let current = focused.and_then(|f| boxes.iter().find(|(n, _)| *n == f).copied());

    let target = match current {
        Some((node, from)) => {
            let candidates = boxes.iter().filter(|(n, _)| *n != node).copied();
            let mut best = nearest(from, direction, candidates);
            // From the header, Down goes to the page content rather than along the header.
            if best.is_none() && direction == Direction::Down && in_header(node) {
                best = boxes.iter().find(|(n, _)| !in_header(*n)).map(|(n, _)| *n);
            }
            if direction == Direction::Up {
                best = best.or(field);
            }
            best
        }
        None => boxes.iter().find(|(n, _)| !in_header(*n)).map(|(n, _)| *n),
    };
    let target = target?;
    reveal(&host, ctx, target, direction);
    Some(target)
}

/// Scrolls `target` into view. Its own scroll container (a row of cards) brings it in sideways;
/// the page then brings it in vertically, centred after a move between rows.
fn reveal(host: &HostHandle, ctx: Ctx, target: NodeId, direction: Direction) {
    host.scroll_to(target, ScrollTarget::IntoView, ScrollBehavior::Smooth);
    let page = ctx.page_scroll.get_untracked();
    let (Some(page), Some(to)) = (page, rect(host, target)) else { return };
    if !host.contains(page, target) {
        return;
    }
    let Some(port) = rect(host, page) else { return };
    let vertical = matches!(direction, Direction::Up | Direction::Down);
    let dy = if vertical {
        (to.y + to.h / 2.0) - (port.y + port.h / 2.0)
    } else if to.y < port.y {
        to.y - port.y - 16.0
    } else if to.y + to.h > port.y + port.h {
        (to.y + to.h) - (port.y + port.h) + 16.0
    } else {
        0.0
    };
    if dy.abs() >= 1.0 {
        let by = zgui::geom::Point::new(DevicePx(0.0), DevicePx(dy));
        host.scroll_to(page, ScrollTarget::By(by), ScrollBehavior::Smooth);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

fn rect(host: &HostHandle, node: NodeId) -> Option<Rect> {
    let b = host.window_box(node)?;
    Some(Rect {
        x: b.origin.x.0,
        y: b.origin.y.0,
        w: b.size.width.0,
        h: b.size.height.0,
    })
}

/// Picks the candidate closest to `from` in `direction`. Left and Right only reach candidates
/// level with `from`. Up and Down count the gap along the direction once and the sideways
/// offset three times, so they stay in their column when they can.
pub fn nearest<T: Copy>(
    from: Rect,
    direction: Direction,
    candidates: impl IntoIterator<Item = (T, Rect)>,
) -> Option<T> {
    // How far `to` starts beyond `from` in the direction, and how far apart the two are across it.
    let measure = |to: Rect| -> Option<(f32, f32)> {
        let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
        let slack = 2.0;
        match direction {
            Direction::Right => (to.x >= from.x + from.w - slack && to.x > from.x)
                .then(|| (to.x - (from.x + from.w), gap(from.y, from.y + from.h, to.y, to.y + to.h))),
            Direction::Left => (to.x + to.w <= from.x + slack && to.x < from.x)
                .then(|| (from.x - (to.x + to.w), gap(from.y, from.y + from.h, to.y, to.y + to.h))),
            Direction::Down => (to.y >= from.y + from.h - slack && to.y > from.y)
                .then(|| (to.y - (from.y + from.h), gap(from.x, from.x + from.w, to.x, to.x + to.w))),
            Direction::Up => (to.y + to.h <= from.y + slack && to.y < from.y)
                .then(|| (from.y - (to.y + to.h), gap(from.x, from.x + from.w, to.x, to.x + to.w))),
        }
    };
    let center_offset = |to: Rect| match direction {
        Direction::Left | Direction::Right => ((to.y + to.h / 2.0) - (from.y + from.h / 2.0)).abs(),
        Direction::Up | Direction::Down => ((to.x + to.w / 2.0) - (from.x + from.w / 2.0)).abs(),
    };
    candidates
        .into_iter()
        .filter_map(|(id, to)| {
            let (along, across) = measure(to)?;
            // Left and Right stay in the row: at its end they stop rather than jump rows.
            if matches!(direction, Direction::Left | Direction::Right) && across > 0.0 {
                return None;
            }
            // Ties between overlapping candidates go to the one most nearly in line.
            Some((id, along.max(0.0) + across * 3.0 + center_offset(to) * 0.01))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn arrows_stay_in_the_row_and_drop_to_the_card_below() {
        // Two rows of three posters, and a wide button under the first row's left edge.
        let cards = [
            (1, r(0.0, 0.0, 100.0, 150.0)),
            (2, r(120.0, 0.0, 100.0, 150.0)),
            (3, r(240.0, 0.0, 100.0, 150.0)),
            (4, r(0.0, 200.0, 100.0, 150.0)),
            (5, r(120.0, 200.0, 100.0, 150.0)),
            (6, r(240.0, 200.0, 100.0, 150.0)),
        ];
        let from = |id: usize| cards[id - 1].1;
        let others = |id: usize| cards.iter().copied().filter(move |(n, _)| *n != id);
        assert_eq!(nearest(from(1), Direction::Right, others(1)), Some(2));
        assert_eq!(nearest(from(2), Direction::Right, others(2)), Some(3));
        assert_eq!(nearest(from(3), Direction::Right, others(3)), None);
        assert_eq!(nearest(from(2), Direction::Down, others(2)), Some(5));
        assert_eq!(nearest(from(6), Direction::Up, others(6)), Some(3));
        assert_eq!(nearest(from(4), Direction::Left, others(4)), None);
        // The end of a row is the end: no jump to the row below.
        let row_below = [(7, r(400.0, 200.0, 100.0, 150.0))];
        assert_eq!(nearest(from(3), Direction::Right, row_below), None);
    }

    #[test]
    fn down_from_a_short_button_reaches_a_card_that_is_not_straight_below() {
        let button = r(500.0, 0.0, 80.0, 30.0);
        let cards = [(1, r(0.0, 100.0, 100.0, 150.0)), (2, r(120.0, 100.0, 100.0, 150.0))];
        assert_eq!(nearest(button, Direction::Down, cards), Some(2));
    }
}
