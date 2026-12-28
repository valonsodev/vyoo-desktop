//! A native desktop client for the Kyoo media server.
#![recursion_limit = "512"]

mod account;
mod admin;
mod api;
mod config;
mod downloads;
mod headers;
mod images;
mod lang;
mod player;
mod proxy;
mod shortcuts;
mod state;
mod subtitle_style;
mod ui;

use state::{Ctx, Route};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use videox_wgpu::wgpu30::{Output, wgpu as w};
use zgui::prelude::*;
use zgui_render_wgpu::{Gpu, PresentPacing, SharedGraphics};
use zgui_ui_tokens::prelude::*;

/// Shares one device between the video decoder and the renderer when the platform allows it.
fn output(adapter: &w::Adapter, mode: config::VideoOutput) -> anyhow::Result<Output> {
    let desc = w::DeviceDescriptor::default();
    if mode == config::VideoOutput::Auto && std::env::var_os("VIDEO_SOFTWARE").is_none() {
        match Output::negotiate(adapter, &desc) {
            Ok(o) => return Ok(o),
            Err(e) => log::warn!("falling back to RGBA upload: {e}"),
        }
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&desc))?;
    Ok(Output::attach(&device, &queue))
}

#[component]
fn Root(ctx: Ctx) -> impl IntoView {
    provide_local_context(ctx);
    ui::theme::install(ui::theme::path());
    config::watch_live(config::path(), ctx.player_config, ctx.shortcuts);
    ui::fonts::apply(ui::fonts::saved());
    let restore = ui::keys::restore_spots(ctx);
    on_cleanup_local(move || drop(restore));
    let route = Memo::new(move |_| ctx.route.get());
    // Shortcuts are heard before anything has focus, as well as from inside the page.
    let app = ctx.app;
    let shortcut = zgui::reactive::RenderEffect::new(move |previous: Option<Option<WindowShortcut>>| {
        drop(previous);
        app.get();
        app.window_shortcut()
    });
    on_cleanup_local(move || drop(shortcut));
    view! {
        ThemeProvider(scheme = ColorScheme::Dark) {
            box(
                class = "app",
                node_ref = app,
                // The mouse's own back and forward buttons.
                on:pointer_down = move |ev| {
                    if matches!(ctx.route.get_untracked(), Route::Login) {
                        return;
                    }
                    match ev.button {
                        Some(PointerButton::Back) => ctx.back(),
                        Some(PointerButton::Forward) => ctx.go_forward(),
                        _ => return,
                    }
                    ev.prevent_default();
                },
                on:key_down = move |ev| {
                    match ui::keys::handle(ctx, &ev.key, ev.modifiers) {
                        ui::keys::Outcome::Ignored => return,
                        ui::keys::Outcome::Handled => {}
                        ui::keys::Outcome::Focus(node) => ev.request_focus(node),
                    }
                    ev.prevent_default();
                    ev.stop_propagation();
                }
            ) {
                {move || {
                    match route.get() {
                        Route::Login => AnyView::new(view! { ui::login::Login() }),
                        Route::Home => AnyView::new(view! { ui::home::Home() }),
                        Route::Library => AnyView::new(view! { ui::library::Library() }),
                        Route::Details { kind, slug } => {
                            AnyView::new(view! { ui::details::Details(kind = kind, slug = slug) })
                        }
                        Route::Watch { slug } => AnyView::new(view! { player::view::Watch(slug = slug) }),
                        Route::Settings { tab } => AnyView::new(view! { ui::settings::Settings(tab = tab) }),
                        Route::Profile { user } => AnyView::new(view! { ui::profile::Profile(user = user) }),
                        Route::Person { slug } => AnyView::new(view! { ui::people::PersonPage(slug = slug) }),
                        Route::Studio { slug } => AnyView::new(view! { ui::people::StudioPage(slug = slug) }),
                    }
                }}
                {move || ctx.message().map_or_else(|| AnyView::new(()), |message| AnyView::new(view! {
                    box(class = "app-message", a11y:live = zgui::vocab::Live::Polite) {
                        text(class = "app-message__text", class:action-error = message.error) {{message.text.clone()}}
                    }
                }))}
            }
        }
    }
}

struct Log;

impl log::Log for Log {
    fn enabled(&self, m: &log::Metadata) -> bool {
        let max = if std::env::var_os("VYOO_DEBUG").is_some() {
            log::Level::Info
        } else {
            log::Level::Warn
        };
        m.level() <= max
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            eprintln!("{}: {}", r.level(), r.args());
        }
    }
    fn flush(&self) {}
}

/// A screen to open first, from `--watch SLUG`, `--show KIND/SLUG` or `--page PATH`.
fn start_route() -> Option<Route> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--watch" => return args.next().map(|slug| Route::Watch { slug }),
            "--show" => {
                let value = args.next()?;
                let (kind, slug) = value.split_once('/')?;
                return Some(Route::Details {
                    kind: kind.to_owned(),
                    slug: slug.to_owned(),
                });
            }
            "--page" => return args.next().and_then(|path| Route::from_path(&path)),
            "-h" | "--help" => {
                println!(
                    "Usage: vyoo [--watch VIDEO_SLUG | --show movie|serie|collection/SLUG | --page PATH]"
                );
                println!(
                    "PATH: library, settings, profile, profiles/NAME, staff/SLUG, studios/SLUG, admin/unmatched|streams|users|apikeys"
                );
                std::process::exit(0);
            }
            _ => {}
        }
    }
    None
}

fn main() -> anyhow::Result<()> {
    let _ = log::set_logger(&Log);
    log::set_max_level(log::LevelFilter::Info);
    proxy::init();

    let config = config::Config::load();
    let api = api::Api::new(config.server.clone(), config.token.clone())
        .with_headers(config.headers.clone());
    zgui::runtime::set_source_loader(Rc::new(images::HttpImages::new(
        api.clone(),
        config.image_disk_cache_bytes(),
    )));

    let instance = w::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let output = output(&adapter, config.video_output)?;
    let gpu = Gpu::from_existing(
        instance,
        adapter,
        output.device().clone(),
        output.queue().clone(),
    );
    let graphics = SharedGraphics::with_gpu(gpu);
    let display = Arc::new(Mutex::new(player::Display::default()));
    let timing = display.clone();

    let app = app();
    ui::fonts::register(app.fonts());
    app.with_application_id("dev.valonso.Vyoo")
        .with_title("Vyoo")
        .with_size(1280.0, 800.0)
        .with_stylesheet(ui::style::SHEET)
        .with_stylesheet(ui::account_style::SHEET)
        .with_renderer(Box::new(move |surface, target| {
            let window = surface.clone().gpu_shared().ok_or_else(|| {
                zgui_platform::PlatformError::Backend("missing native surface".into())
            })?;
            let pacing = match surface.present_pacing() {
                zgui_platform::PresentPacing::Platform => PresentPacing::Platform,
                _ => PresentPacing::Display,
            };
            timing.lock().unwrap().surface = Some(Arc::downgrade(surface));
            let times = timing.clone();
            let notify = surface.clone();
            let mut renderer = graphics.renderer_for_surface(
                target,
                window,
                pacing,
                Some(Box::new(move |t| {
                    times.lock().unwrap().before_present();
                    notify.pre_present_frame(t.size, f64::from(t.scale.get()));
                })),
            )?;
            if pacing == PresentPacing::Platform {
                let gate = surface.clone();
                renderer.set_present_gate(Box::new(move || gate.present_now()));
            }
            renderer.set_crops_buffers(surface.crops_buffers());
            zgui_render_vector_vello::attach(&mut renderer, target.size);
            Ok(Box::new(renderer))
        }))
        .run(move || {
            let ctx = Ctx::new(api.clone(), output.clone(), display.clone(), &config);
            ctx.refresh_account();
            if config.token.is_some()
                && let Some(route) = start_route()
            {
                ctx.go(route);
            }
            view! { Root(ctx = ctx) }
        })?;
    Ok(())
}
