//! Matching unmatched files to a title, in the app: one already in the library, or a series or
//! movie from the server's metadata providers, which the scanner then adds.

use crate::admin::{self, Video};
use crate::api::{MetadataMatch, Show};
use crate::state::{Load, fetch_into, fetch_then, use_ctx};
use zgui::prelude::*;
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;

/// Where the dialog looks for the title.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Library,
    Series,
    Movie,
}

impl Source {
    const ALL: [(Source, &'static str); 3] = [
        (Source::Library, "In the library"),
        (Source::Series, "New series"),
        (Source::Movie, "New movie"),
    ];
}

#[derive(Clone)]
enum Found {
    Library(Box<Show>),
    Provider(MetadataMatch),
}

impl Found {
    fn key(&self) -> String {
        match self {
            Found::Library(show) => format!("library:{}", show.id),
            Found::Provider(item) => format!("provider:{}", item.id),
        }
    }

    fn label(&self) -> String {
        match self {
            Found::Library(show) => {
                let kind = if show.kind == "movie" {
                    "Movie"
                } else {
                    "Series"
                };
                let year = show
                    .air_date
                    .as_ref()
                    .or(show.start_air.as_ref())
                    .and_then(|d| d.get(..4));
                match year {
                    Some(year) => format!("{} ({year})  ·  {kind}", show.name),
                    None => format!("{}  ·  {kind}", show.name),
                }
            }
            Found::Provider(item) => item.year().map_or_else(
                || item.name.clone(),
                |year| format!("{} ({year})", item.name),
            ),
        }
    }
}

fn search(api: &crate::api::Api, source: Source, query: &str) -> anyhow::Result<Vec<Found>> {
    Ok(match source {
        Source::Library => api
            .shows("name", Some(query), None, 30, true)?
            .items
            .into_iter()
            .filter(|show| show.kind != "collection")
            .map(|show| Found::Library(Box::new(show)))
            .collect(),
        Source::Series => api
            .metadata_matches("serie", query)?
            .into_iter()
            .map(Found::Provider)
            .collect(),
        Source::Movie => api
            .metadata_matches("movie", query)?
            .into_iter()
            .map(Found::Provider)
            .collect(),
    })
}

/// The dialog's content for matching `videos`, which share a guessed title. Calls `on_matched`
/// with the ids it matched, once the server took them.
#[component]
pub(super) fn MatchVideos(
    videos: Vec<Video>,
    busy: RwSignal<bool>,
    on_matched: UnsyncCallback<Vec<String>>,
) -> impl IntoView {
    let ctx = use_ctx();
    let guess = videos.first().map(|v| v.guess.clone()).unwrap_or_default();
    let what = match videos.as_slice() {
        [one] => format!("“{}”", one.path.rsplit('/').next().unwrap_or(&one.path)),
        many => format!("{} files", many.len()),
    };
    let videos = StoredValue::new(videos);
    let query = RwSignal::new_local(guess.title.clone());
    let source = RwSignal::new(Source::Library);
    let results = RwSignal::new(Load::<Vec<Found>>::Loading);
    let error = RwSignal::new(None::<String>);
    let run_search = move || {
        let q = query.get_untracked().trim().to_owned();
        if q.is_empty() {
            return;
        }
        let from = source.get_untracked();
        results.set(Load::Loading);
        fetch_into(ctx, results, move |api| search(api, from, &q));
    };
    run_search();
    let pick = move |found: Found| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let list = videos.get_value();
        let ids: Vec<String> = list.iter().map(|v| v.id.clone()).collect();
        let kind = if source.get_untracked() == Source::Movie {
            "movie"
        } else {
            "serie"
        };
        fetch_then(
            ctx,
            move |api| match &found {
                Found::Library(show) => admin::link_videos(api, &list, show),
                Found::Provider(item) => admin::add_from_provider(api, kind, item, &list),
            },
            move |result| {
                if busy.try_set(false).is_some() {
                    return;
                }
                match result {
                    Load::Ready(()) => on_matched.run(ids),
                    Load::Failed(message) => error.set(Some(message)),
                    Load::Loading => {}
                }
            },
        );
    };
    let field = NodeRef::new();
    crate::ui::widgets::caret_at_end(field);
    field.focus();
    // Each file has its own episodes, so they are only worth saying for one file.
    let episodes = if videos.with_value(Vec::len) == 1 {
        guess.episodes_label()
    } else {
        String::new()
    };
    let description = if episodes.is_empty() {
        format!("Pick the title {what} belong to.")
    } else {
        format!("Pick the title {what} belong to. Guessed from the name: {episodes}.")
    };

    view! {
        DialogHeader {
            DialogTitle {"Match"}
            DialogDescription {{description}}
        }
        row(class = "chips", a11y:role = Role::RadioGroup, a11y:label = "Look in") {
            for option in move || Source::ALL.to_vec(), key = |o: &(Source, &str)| o.1 {
                control(
                    class = "chip",
                    class:chip-on = move || source.get() == option.0,
                    tabindex = Focus::Sequential,
                    a11y:role = Role::RadioButton,
                    a11y:toggled_on = move || source.get() == option.0,
                    a11y:label = option.1,
                    on:click = move |_| {
                        if source.get_untracked() != option.0 {
                            source.set(option.0);
                            run_search();
                        }
                    }
                ) {
                    text {{option.1}}
                }
            }
        }
        row(class = "editor-search", on:key_down = move |ev| {
            if ev.key == Key::Named(NamedKey::Enter) {
                ev.prevent_default();
                run_search();
            }
        }) {
            Input(node_ref = field, value = query, label = "Search titles")
            Button(on:click = move |_| run_search()) {"Search"}
        }
        if move || error.get().is_some() {
            text(class = "action-error") {{error.get().unwrap_or_default()}}
        }
        column(class = "detail-file-list") {
            {move || match results.get() {
                Load::Loading => AnyView::new(view! { text(class = "muted") {"Searching…"} }),
                Load::Failed(error) => AnyView::new(view! { text(class = "action-error") {{error}} }),
                Load::Ready(found) if found.is_empty() => AnyView::new(view! {
                    text(class = "muted") {{if source.get_untracked() == Source::Library {
                        "Nothing in the library by that name. Try New series or New movie."
                    } else {
                        "No titles found"
                    }}}
                }),
                Load::Ready(found) => AnyView::new(view! {
                    for item in move || found.clone(), key = |item: &Found| item.key() {
                        Button(
                            variant = ButtonVariant::Secondary,
                            disabled = Signal::derive_local(move || busy.get()),
                            on:click = {
                                let item = item.clone();
                                move |_| pick(item.clone())
                            }
                        ) {{item.label()}}
                    }
                }),
            }}
        }
        DialogFooter {
            if move || busy.get() {
                text(class = "muted") {"Matching…"}
            }
            if move || !busy.get() {
                DialogClose {"Cancel"}
            }
        }
    }
}
