//! The admin pages, listed only when the account may open them.

mod apikeys;
mod match_dialog;
mod streams;
mod unmatched;
mod users;

use crate::state::{AdminTab, use_ctx};
use crate::ui::parts::gated;
use std::time::Duration;
use zgui::prelude::*;
use zgui::reactive::Owner;
use zgui::view::view::AnyView;

/// Every admin page the account may open, one after another under its own heading.
#[component]
pub fn AdminSections(
    /// One node per [`AdminTab::ALL`] item, for the side rail to scroll to.
    refs: [NodeRef; 4],
) -> impl IntoView {
    let ctx = use_ctx();
    view! {
        column(class = "settings-sections") {
            if move || ctx.admin_tabs().is_empty() && !ctx.account_pending() {
                column(class = "gate") {
                    text(class = "gate__text") {"Your account has no administration permissions on this server."}
                }
            }
            for tab in move || ctx.admin_tabs(), key = |t: &AdminTab| t.slug() {
                column(class = "settings-section settings-section--wide", node_ref = refs[crate::ui::settings::admin_index(tab)]) {
                    row(class = "settings-section__head") {
                        text(class = "settings-section__title", a11y:role = Role::Heading, a11y:level = 2usize) {{tab.label()}}
                        text(class = "settings-section__detail") {{tab_detail(tab)}}
                    }
                    {gated(ctx, Some(tab.permission()), move || match tab {
                        AdminTab::Unmatched => AnyView::new(view! { unmatched::Unmatched() }),
                        AdminTab::Streams => AnyView::new(view! { streams::Streams() }),
                        AdminTab::Users => AnyView::new(view! { users::Users() }),
                        AdminTab::ApiKeys => AnyView::new(view! { apikeys::ApiKeys() }),
                    })}
                }
            }
        }
    }
}

fn tab_detail(tab: AdminTab) -> &'static str {
    match tab {
        AdminTab::Unmatched => "Files the scanner could not match to a title",
        AdminTab::Streams => "Videos being transcoded right now",
        AdminTab::Users => "Accounts on this server and what they may do",
        AdminTab::ApiKeys => "Keys for scripts and other services",
    }
}

/// Runs `tick` every `every` while the calling view is mounted, as the web app refetches these
/// pages.
fn poll(every: Duration, tick: impl Fn() + 'static) {
    let Some((timers, owner)) = Timers::current().zip(Owner::current()) else {
        return;
    };
    let owner = owner.downgrade();
    let timer = timers.set_interval(every, move || {
        if let Some(owner) = owner.upgrade() {
            owner.with(&tick);
        }
    });
    on_cleanup_local(move || drop(timer));
}
