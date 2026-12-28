//! Account and admin entry points in the main header.

use crate::state::{Route, SettingsTab, use_ctx};
use crate::ui::icons::{ACCOUNT_CIRCLE, ICON_LOGOUT, LOGIN, SETTINGS, SHIELD};
use crate::ui::parts::*;
use zgui::prelude::*;
use zgui::reactive::UnsyncCallback;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;
use zgui_ui_icons::set::chevron::CHEVRON_DOWN;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AccountAction {
    Profile,
    Settings,
    Session,
}

#[component]
pub fn AccountNav() -> impl IntoView {
    let ctx = use_ctx();
    let any_admin = Memo::new(move |_| !ctx.admin_tabs().is_empty());
    let signed_in = Signal::derive_local(move || ctx.has_account());
    let on_select = UnsyncCallback::new(move |action| match action {
        AccountAction::Profile => ctx.go(Route::Profile { user: "me".into() }),
        AccountAction::Settings => ctx.go(Route::Settings { tab: SettingsTab::Client }),
        AccountAction::Session => ctx.sign_out(),
    });

    view! {
        row(class = "header-account") {
            if move || any_admin.get() {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Icon,
                    class = "header-admin",
                    class:header-admin-active = move || matches!(ctx.route.get(), Route::Settings { tab: SettingsTab::Admin }),
                    a11y:label = "Server administration",
                    on:click = move |_| ctx.go(Route::Settings { tab: SettingsTab::Admin })
                ) {
                    Icon(icon = SHIELD, size = IconSize::Md)
                }
            }
            AccountMenu(signed_in = signed_in, on_select = on_select) {
                {move || {
                    let name = ctx.username.get().unwrap_or_else(|| "Guest".into());
                    let path = ctx.account.with(|a| a.as_ref().map(|a| a.logo_path()));
                    view! {
                        UserAvatar(name = name.clone(), path = path)
                        text(class = "nav-user__name") {{name}}
                    }
                }}
            }
        }
    }
}

#[component]
fn AccountMenu(
    signed_in: Signal<bool, LocalStorage>,
    on_select: UnsyncCallback<AccountAction>,
    children: Children,
) -> impl IntoView {
    view! {
        DropdownMenu {
            DropdownMenuTrigger(
                variant = ButtonVariant::Ghost,
                class = "nav-user",
                a11y:label = "Account"
            ) {
                {children.into_view_once()}
                Icon(icon = CHEVRON_DOWN, size = IconSize::Sm, class = "nav-user__chevron")
            }
            DropdownMenuContent(class = "account-menu", offset = 6.0) {
                if move || signed_in.get() {
                    MenuItem(class = "account-menu__profile", on_select = UnsyncCallback::new(move |()| on_select.run(AccountAction::Profile))) {
                        Icon(icon = ACCOUNT_CIRCLE, size = IconSize::Sm)
                        "Profile"
                    }
                }
                MenuItem(class = "account-menu__settings", on_select = UnsyncCallback::new(move |()| on_select.run(AccountAction::Settings))) {
                    Icon(icon = SETTINGS, size = IconSize::Sm)
                    "Settings"
                }
                MenuSeparator()
                MenuItem(on_select = UnsyncCallback::new(move |()| on_select.run(AccountAction::Session))) {
                    if move || signed_in.get() {
                        vector(class = "icon icon--sm", prop:svg = ICON_LOGOUT)
                        text {"Sign out"}
                    } else {
                        Icon(icon = LOGIN, size = IconSize::Sm)
                        text {"Sign in"}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zgui::view::{ClassName, Dom};
    use zgui_testkit_view::Window;

    fn find(window: &Window, root: NodeId, class: &str) -> NodeId {
        let class = ClassName::new(class);
        let mut nodes = vec![root];
        while let Some(node) = nodes.pop() {
            if window.dom.tree().classes(node).contains(&class) {
                return node;
            }
            nodes.extend(window.dom.tree().children(node));
        }
        panic!("no element with class {class:?}");
    }

    fn click(window: &Window, node: NodeId, y: f32) {
        window.place(node, 20.0, y, 150.0, 30.0);
        assert_eq!(window.click(30.0, y + 10.0).target, Some(node));
        window.frame();
    }

    #[test]
    fn account_actions_can_be_clicked_in_the_window_overlay() {
        for (class, expected) in [
            ("account-menu__profile", AccountAction::Profile),
            ("account-menu__settings", AccountAction::Settings),
        ] {
            let window = Window::open();
            window.place(window.root, 0.0, 0.0, 800.0, 600.0);
            let chosen = window.scope.with(|| RwSignal::new_local(None));
            let mut view =
                window.scope.with(|| {
                    view! {
                column(class = "header") {
                    AccountMenu(
                        signed_in = Signal::stored_local(true),
                        on_select = UnsyncCallback::new(move |action| chosen.set(Some(action)))
                    ) {"Account"}
                }
            }.into_view().build(&mut window.cx.cx())
                });
            view.mount(&window.dom_handle, window.root, None);
            window.frame();

            click(&window, find(&window, window.root, "nav-user"), 15.0);
            let overlay = window.dom.overlay_root(window.root, OverlayLayer::Popover);
            let item = find(&window, overlay, class);
            click(&window, item, 84.0);
            assert_eq!(chosen.get_untracked(), Some(expected));
            view.unmount(&window.dom_handle);
        }
    }
    #[test]
    fn settings_choice_can_be_picked_from_the_window_overlay() {
        let window = Window::open();
        window.place(window.root, 0.0, 0.0, 800.0, 600.0);
        let value = window.scope.with(|| RwSignal::new_local(String::new()));
        let mut view = window.scope.with(|| {
            picker(
                "Audio language",
                vec![("jpn".into(), "Japanese".into())],
                Signal::derive_local(move || value.get()),
                move |picked| value.set(picked),
            )
            .into_view()
            .build(&mut window.cx.cx())
        });
        view.mount(&window.dom_handle, window.root, None);
        window.frame();

        click(&window, find(&window, window.root, "pref-picker"), 15.0);
        let overlay = window.dom.overlay_root(window.root, OverlayLayer::Popover);
        let option = find(&window, overlay, "zui-select__item");
        click(&window, option, 84.0);
        assert_eq!(value.get_untracked(), "jpn");
        view.unmount(&window.dom_handle);
    }
}
