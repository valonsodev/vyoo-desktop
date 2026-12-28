//! Server address, then sign-in: a code approved from the web app, a password, or as a guest.

use crate::api::{Api, DeviceLogin, ServerInfo, normalize_server};
use crate::config::Config;
use crate::headers::CustomHeaders;
use crate::state::{Ctx, use_ctx};
use crate::ui::icons::{ACCOUNT_CIRCLE, KEY, LOGIN, OPEN_IN_NEW, SCREEN};
use crate::ui::parts::open_url;
use futures_timer::Delay;
use std::time::{Duration, Instant};
use zgui::prelude::*;
use zgui::reactive::task::Task;
use zgui::reactive::{StoredValue, blocking, spawn_local};
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;
use zgui_ui_icons::prelude::*;

#[derive(Clone, PartialEq)]
enum Device {
    Idle,
    Starting,
    Waiting(DeviceLogin),
}

/// A server that answered, and what it allows.
#[derive(Clone)]
struct Probed {
    address: String,
    headers: CustomHeaders,
    info: ServerInfo,
}

#[component]
pub fn Login() -> impl IntoView {
    let ctx = use_ctx();
    use_window().set_title("Vyoo");
    let config = Config::load();
    let server = RwSignal::new_local(config.server.clone().unwrap_or_default());
    let headers = RwSignal::new_local(config.headers.to_string());
    let show_headers = RwSignal::new(false);
    // Set once the first step succeeds.
    let probed = RwSignal::new(None::<Probed>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let connect = move || {
        if busy.get_untracked() {
            return;
        }
        let input = server.get_untracked();
        if input.trim().is_empty() {
            error.set(Some("Enter the address of your Kyoo server".into()));
            return;
        }
        let address = match normalize_server(&input) {
            Ok(address) => address,
            Err(problem) => {
                error.set(Some(problem.to_string()));
                return;
            }
        };
        let headers = match CustomHeaders::parse(&headers.get_untracked()) {
            Ok(headers) => headers,
            Err(problem) => {
                show_headers.set(true);
                error.set(Some(problem.to_string()));
                return;
            }
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let result = blocking(move || {
                let info = Api::new(Some(address.clone()), None)
                    .with_headers(headers.clone())
                    .probe(&address)?;
                Ok::<_, anyhow::Error>(Probed {
                    address,
                    headers,
                    info,
                })
            })
            .await;
            busy.set(false);
            match result {
                Ok(server) => probed.set(Some(server)),
                Err(problem) => error.set(Some(format!("{problem:#}"))),
            }
        });
    };

    // Skip the first step when the saved server still answers.
    if config.server.is_some() {
        connect();
    }

    let server_label = NodeRef::new();
    let server_field = NodeRef::new();
    let headers_label = NodeRef::new();
    let headers_field = NodeRef::new();

    view! {
        box(class = "login") {
            column(class = "login__card") {
                text(class = "brand brand--large") {"vyoo"}
                {move || match probed.get() {
                    None => AnyView::new(view! {
                        column(
                            class = "login__step",
                            on:key_down = move |ev| {
                                if ev.key == Key::Named(NamedKey::Enter) {
                                    connect();
                                    ev.prevent_default();
                                }
                            }
                        ) {
                            text(class = "login__subtitle") {"Connect to your media server"}
                            column(class = "login__field") {
                                Label(node_ref = server_label, control = server_field) {"Server address"}
                                Input(
                                    node_ref = server_field,
                                    value = server,
                                    labelled_by = server_label,
                                    placeholder = "https://kyoo.example.com"
                                )
                            }
                            if move || show_headers.get() {
                                column(
                                    class = "login__field",
                                    on:key_down = move |ev| {
                                        // Enter starts a new line here instead of connecting.
                                        if ev.key == Key::Named(NamedKey::Enter) {
                                            ev.stop_propagation();
                                        }
                                    }
                                ) {
                                    Label(node_ref = headers_label, control = headers_field) {"Custom headers, one per line"}
                                    Textarea(
                                        node_ref = headers_field,
                                        value = headers,
                                        labelled_by = headers_label,
                                        placeholder = "CF-Access-Client-Id: …\nCF-Access-Client-Secret: …"
                                    )
                                }
                            }
                            if move || error.get().is_some() {
                                text(class = "login__error") {{move || error.get().unwrap_or_default()}}
                            }
                            control(
                                class = "btn btn--primary btn--wide",
                                class:btn-busy = move || busy.get(),
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                a11y:label = move || if busy.get() { "Connecting…" } else { "Continue" },
                                a11y:busy = busy,
                                on:click = move |_| connect()
                            ) {
                                Icon(icon = LOGIN, size = IconSize::Sm)
                                text {{move || if busy.get() { "Connecting…" } else { "Continue" }}}
                            }
                            control(
                                class = "link-btn",
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                a11y:label = move || if show_headers.get() { "Hide custom headers" } else { "Custom headers" },
                                a11y:expanded = move || show_headers.get(),
                                on:click = move |_| show_headers.update(|show| *show = !*show)
                            ) {
                                text {{move || if show_headers.get() { "Hide custom headers" } else { "Custom headers" }}}
                            }
                        }
                    }),
                    Some(server) => AnyView::new(view! {
                        SignIn(ctx = ctx, server = server, probed = probed)
                    }),
                }}
            }
        }
    }
}

#[component]
fn SignIn(
    ctx: Ctx,
    server: Probed,
    probed: RwSignal<Option<Probed>>,
) -> impl IntoView {
    let Probed {
        address,
        headers,
        info,
    } = server;
    let config = Config::load();
    let username = RwSignal::new_local(config.username.unwrap_or_default());
    let password = RwSignal::new_local(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let device = RwSignal::new(Device::Idle);
    let has_sso = !info.oidc.is_empty();
    let allow_guests = info.allow_guests;
    let address = StoredValue::new(address);
    let headers = StoredValue::new(headers);

    let attempt = StoredValue::new_local(None::<Task>);
    let cancel_attempt = move || {
        if let Some(task) = attempt.try_update_value(Option::take).flatten() {
            task.cancel();
        }
    };
    on_cleanup_local(cancel_attempt);

    let start_device = move || {
        if busy.get_untracked() {
            return;
        }
        cancel_attempt();
        error.set(None);
        device.set(Device::Starting);
        let addr = address.get_value();
        let api = Api::new(Some(addr.clone()), None).with_headers(headers.get_value());
        attempt.set_value(Some(spawn_local(async move {
            match device_login(api, device).await {
                Ok((token, name)) => ctx.signed_in(addr, headers.get_value(), Some(token), name),
                Err(problem) => {
                    device.set(Device::Idle);
                    error.set(Some(format!("{problem:#}")));
                }
            }
        })));
    };

    let password_login = move || {
        if busy.get_untracked() {
            return;
        }
        let login = username.get_untracked().trim().to_owned();
        let pass = password.get_untracked();
        if login.is_empty() || pass.is_empty() {
            error.set(Some("Enter your username and password".into()));
            return;
        }
        cancel_attempt();
        device.set(Device::Idle);
        busy.set(true);
        error.set(None);
        let addr = address.get_value();
        let api = Api::new(Some(addr.clone()), None).with_headers(headers.get_value());
        attempt.set_value(Some(spawn_local(async move {
            let result = blocking(move || {
                let token = api.login(&login, &pass)?;
                api.set_token(Some(token.clone()));
                let name = api.me().map(|u| u.username).unwrap_or(login);
                Ok::<_, anyhow::Error>((token, name))
            })
            .await;
            busy.set(false);
            match result {
                Ok((token, name)) => {
                    ctx.signed_in(addr, headers.get_value(), Some(token), Some(name))
                },
                Err(problem) => error.set(Some(format!("{problem:#}"))),
            }
        })));
    };

    let settings_url = StoredValue::new(
        Api::new(Some(address.get_value()), None).url("/settings#:~:text=Login%20a%20TV"),
    );
    let user_label = NodeRef::new();
    let user_field = NodeRef::new();
    let pass_label = NodeRef::new();
    let pass_field = NodeRef::new();

    view! {
        column(class = "login__step") {
            row(class = "login__server") {
                text(class = "login__server-name") {{address.get_value()}}
                control(
                    class = "link-btn",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| {
                        cancel_attempt();
                        probed.set(None);
                    },
                    a11y:label = "Change"
                ) {
                    text {"Change"}
                }
            }

            column(class = "device") {
                {move || match device.get() {
                    Device::Waiting(code) => AnyView::new(view! {
                        column(class = "device__waiting") {
                            text(class = "device__hint") {"Enter this code under Login a TV. Click the code to copy it."}
                            DeviceCode(code = code.user_code)
                            row(class = "device__actions") {
                                control(
                                    class = "btn",
                                    tabindex = Focus::Sequential,
                                    a11y:role = Role::Button,
                                    on:click = move |_| open_url(&settings_url.get_value()),
                                    a11y:label = "Open settings in browser"
                                ) {
                                    Icon(icon = OPEN_IN_NEW, size = IconSize::Sm)
                                    text {"Open settings in browser"}
                                }
                                control(
                                    class = "btn",
                                    tabindex = Focus::Sequential,
                                    a11y:role = Role::Button,
                                    on:click = move |_| {
                                        cancel_attempt();
                                        device.set(Device::Idle);
                                    },
                                    a11y:label = "Cancel"
                                ) {
                                    text {"Cancel"}
                                }
                            }
                            row(class = "device__status") {
                                box(class = "spinner spinner--small")
                                text {"Waiting for approval…"}
                            }
                        }
                    }),
                    state => AnyView::new(view! {
                        column(class = "device__start") {
                            control(
                                class = if has_sso { "btn btn--primary btn--wide" } else { "btn btn--wide" },
                                class:btn-busy = move || device.get() == Device::Starting,
                                tabindex = Focus::Sequential,
                                a11y:role = Role::Button,
                                on:click = move |_| start_device(),
                                a11y:label = if state == Device::Starting { "Getting a code…" } else { "Sign in with the web app" }
                            ) {
                                Icon(icon = SCREEN, size = IconSize::Sm)
                                text {{if state == Device::Starting { "Getting a code…" } else { "Sign in with the web app" }}}
                            }
                            text(class = "device__note") {
                                {if has_sso {
                                    "Use this for single sign-on accounts. You approve the login from a browser where you are signed in."
                                } else {
                                    "Approve the login from a browser where you are signed in."
                                }}
                            }
                        }
                    }),
                }}
            }

            row(class = "divider") {
                box(class = "divider__line")
                text(class = "divider__text") {"or with a password"}
                box(class = "divider__line")
            }

            column(
                class = "login__password",
                on:key_down = move |ev| {
                    if ev.key == Key::Named(NamedKey::Enter) {
                        password_login();
                        ev.prevent_default();
                    }
                }
            ) {
                column(class = "login__field") {
                    Label(node_ref = user_label, control = user_field) {"Username or email"}
                    Input(node_ref = user_field, value = username, labelled_by = user_label)
                }
                column(class = "login__field") {
                    Label(node_ref = pass_label, control = pass_field) {"Password"}
                    Input(node_ref = pass_field, value = password, labelled_by = pass_label, secure = true)
                }
                control(
                    class = if has_sso { "btn btn--wide" } else { "btn btn--primary btn--wide" },
                    class:btn-busy = move || busy.get(),
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    a11y:label = move || if busy.get() { "Signing in…" } else { "Sign in" },
                    a11y:busy = busy,
                    on:click = move |_| password_login()
                ) {
                    Icon(icon = KEY, size = IconSize::Sm)
                    text {{move || if busy.get() { "Signing in…" } else { "Sign in" }}}
                }
            }

            if move || error.get().is_some() {
                text(class = "login__error") {{move || error.get().unwrap_or_default()}}
            }

            if move || allow_guests {
                control(
                    class = "link-btn",
                    tabindex = Focus::Sequential,
                    a11y:role = Role::Button,
                    on:click = move |_| {
                        cancel_attempt();
                        ctx.signed_in(address.get_value(), headers.get_value(), None, None);
                    },
                    a11y:label = "Continue as guest"
                ) {
                    Icon(icon = ACCOUNT_CIRCLE, size = IconSize::Sm)
                    text {"Continue as guest"}
                }
            }
        }
    }
}

async fn device_login(
    api: Api,
    device: RwSignal<Device>,
) -> anyhow::Result<(String, Option<String>)> {
    let request = api.clone();
    let code = blocking(move || request.start_device_login()).await?;
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(code.expires_in))
        .ok_or_else(|| anyhow::anyhow!("The server sent an invalid code expiry"))?;
    let interval = Duration::from_secs(code.interval.max(2));
    let device_code = code.device_code.clone();
    device.set(Device::Waiting(code));

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        Delay::new(remaining.min(interval)).await;
        if Instant::now() >= deadline {
            anyhow::bail!("The code expired. Ask for a new one.");
        }
        let request = api.clone();
        let code = device_code.clone();
        if let Some(token) = blocking(move || request.poll_device_login(&code)).await? {
            api.set_token(Some(token.clone()));
            let name = blocking(move || api.me().ok().map(|user| user.username)).await;
            return Ok((token, name));
        }
    }
}

#[component]
fn DeviceCode(code: String) -> impl IntoView {
    let field = NodeRef::new();
    let clipboard = use_clipboard();
    let displayed = format_code(&code);
    let clipboard_code = displayed.clone();
    let copy = move || {
        field.focus();
        field.select_all();
        clipboard.set_text(ClipboardKind::Standard, clipboard_code.clone());
    };
    let copy_on_click = copy.clone();
    view! {
        field(
            class = "device__code",
            node_ref = field,
            tabindex = Focus::Sequential,
            state:read_only,
            a11y:role = Role::TextInput,
            a11y:label = "TV login code",
            on:click = move |_| copy_on_click(),
            on:key_down = move |ev| {
                if ev.key == Key::Named(NamedKey::Enter) {
                    ev.prevent_default();
                    copy();
                }
            }
        ) {{displayed}}
    }
}

/// `ABCDEFGH` as `ABCD-EFGH`, the way the web app shows it.
fn format_code(code: &str) -> String {
    match (code.get(..4), code.get(4..)) {
        (Some(a), Some(b)) if !b.is_empty() => format!("{a}-{b}"),
        _ => code.to_owned(),
    }
}
