use crate::api::{Entry, MappingVideo, MetadataMatch, Show};
use crate::state::{Load, fetch, fetch_into, fetch_then, use_ctx};
use std::collections::BTreeSet;
use zgui::prelude::*;
use zgui::view::view::AnyView;
use zgui_ui::prelude::*;

#[component]
pub(super) fn RemapShow(
    kind: String,
    slug: String,
    name: String,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let ctx = use_ctx();
    let target = StoredValue::new((kind.clone(), slug));
    let query = RwSignal::new_local(name.clone());
    let matches = fetch(ctx, move |api| api.metadata_matches(&kind, &name));
    let selected = RwSignal::new_local(None::<MetadataMatch>);
    let error = RwSignal::new(None::<String>);
    let search = move || {
        let q = query.get_untracked().trim().to_owned();
        if q.is_empty() || matches!(matches.get_untracked(), Load::Loading) {
            return;
        }
        let (kind, _) = target.get_value();
        matches.set(Load::Loading);
        fetch_into(ctx, matches, move |api| api.metadata_matches(&kind, &q));
    };
    let remap = move || {
        if busy.get_untracked() {
            return;
        }
        let Some(matched) = selected.get_untracked() else {
            return;
        };
        let (kind, slug) = target.get_value();
        busy.set(true);
        error.set(None);
        fetch_then(
            ctx,
            move |api| api.remap_show(&kind, &slug, &matched),
            move |result| {
                if busy.try_set(false).is_some() {
                    return;
                }
                match result {
                    Load::Ready(()) => ctx.back(),
                    Load::Failed(message) => error.set(Some(message)),
                    Load::Loading => {}
                }
            },
        );
    };
    view! {
        DialogHeader { DialogTitle {"Remap title"} }
        {move || if let Some(target) = selected.get() {
            let name = match_title(&target);
            AnyView::new(view! {
                DialogDescription {{format!("Replace the current library entry with {name}? Kyoo will reprocess its videos and remove saved watch history and watch statuses for this title.")}}
                if move || error.get().is_some() {
                    text(class = "action-error") {{error.get().unwrap_or_default()}}
                }
                DialogFooter {
                    Button(
                        variant = ButtonVariant::Secondary,
                        disabled = Signal::derive_local(move || busy.get()),
                        on:click = move |_| { error.set(None); selected.set(None); }
                    ) {"Back"}
                    Button(
                        variant = ButtonVariant::Destructive,
                        disabled = Signal::derive_local(move || busy.get()),
                        on:click = move |_| remap()
                    ) {"Remap title"}
                }
            })
        } else {
            let field = NodeRef::new();
            crate::ui::widgets::caret_at_end(field);
            field.focus();
            AnyView::new(view! {
                row(class = "editor-search", on:key_down = move |ev| {
                    if ev.key == Key::Named(NamedKey::Enter) {
                        ev.prevent_default();
                        search();
                    }
                }) {
                    Input(node_ref = field, value = query, label = "Search metadata")
                    Button(on:click = move |_| search()) {"Search"}
                }
                column(class = "detail-file-list") {
                    {move || match matches.get() {
                        Load::Loading => AnyView::new(view! { text {"Searching metadata…"} }),
                        Load::Failed(error) => AnyView::new(view! { text(class = "action-error") {{error}} }),
                        Load::Ready(matches) if matches.is_empty() =>
                            AnyView::new(view! { text {"No matching titles"} }),
                        Load::Ready(matches) => AnyView::new(view! {
                            for item in move || matches.clone(), key = |item: &MetadataMatch| item.id.clone() {
                                Button(variant = ButtonVariant::Secondary, on:click = {
                                    let item = item.clone();
                                    move |_| selected.set(Some(item.clone()))
                                }) {{match_title(&item)}}
                            }
                        }),
                    }}
                }
                DialogFooter { DialogClose {"Cancel"} }
            })
        }}
    }
}

fn match_title(item: &MetadataMatch) -> String {
    item.year().map_or_else(
        || item.name.clone(),
        |year| format!("{} ({year})", item.name),
    )
}

#[component]
pub(super) fn MapShowVideos(
    kind: String,
    slug: String,
    busy: RwSignal<bool>,
    loaded: RwSignal<Load<Show>>,
) -> impl IntoView {
    let ctx = use_ctx();
    let target = StoredValue::new((kind.clone(), slug.clone()));
    let initial = fetch(ctx, move |api| api.mapped_videos(&kind, &slug));
    let selected = RwSignal::new_local(None::<MappingVideo>);
    let query = RwSignal::new_local(String::new());
    let search_results = RwSignal::new(None::<Load<Vec<MappingVideo>>>);
    let search = move || {
        let q = query.get_untracked().trim().to_owned();
        if matches!(search_results.get_untracked(), Some(Load::Loading)) {
            return;
        }
        if q.is_empty() {
            search_results.set(None);
            return;
        }
        search_results.set(Some(Load::Loading));
        fetch_then(
            ctx,
            move |api| api.find_mapping_videos(&q),
            move |result| {
                let _ = search_results.try_set(Some(result));
            },
        );
    };
    view! {
        DialogHeader { DialogTitle {"Edit video mappings"} }
        {move || if let Some(video) = selected.get() {
            let (kind, slug) = target.get_value();
            AnyView::new(view! {
                EditVideoMapping(video = video, kind = kind, slug = slug, busy = busy, loaded = loaded, selected = selected)
            })
        } else {
            AnyView::new(view! {
                row(class = "editor-search", on:key_down = move |ev| {
                    if ev.key == Key::Named(NamedKey::Enter) {
                        ev.prevent_default();
                        search();
                    }
                }) {
                    Input(value = query, label = "Find a video file", placeholder = "Search by file name")
                    Button(on:click = move |_| search()) {"Search"}
                    if move || matches!(search_results.get(), Some(Load::Ready(_) | Load::Failed(_))) {
                        Button(variant = ButtonVariant::Secondary, on:click = move |_| {
                            query.set(String::new());
                            search_results.set(None);
                        }) {"Clear"}
                    }
                }
                column(class = "detail-file-list") {
                    {move || match search_results.get().unwrap_or_else(|| initial.get()) {
                        Load::Loading => AnyView::new(view! { text {"Loading video files…"} }),
                        Load::Failed(error) => AnyView::new(view! { text(class = "action-error") {{error}} }),
                        Load::Ready(videos) if videos.is_empty() =>
                            AnyView::new(view! { text {"No video files found"} }),
                        Load::Ready(videos) => AnyView::new(view! {
                            for video in move || videos.clone(), key = |video: &MappingVideo| video.id.clone() {
                                Button(variant = ButtonVariant::Secondary, on:click = {
                                    let video = video.clone();
                                    move |_| selected.set(Some(video.clone()))
                                }) {{video.path.clone()}}
                            }
                        }),
                    }}
                }
                DialogFooter { DialogClose {"Close"} }
            })
        }}
    }
}

#[component]
fn EditVideoMapping(
    video: MappingVideo,
    kind: String,
    slug: String,
    busy: RwSignal<bool>,
    loaded: RwSignal<Load<Show>>,
    selected: RwSignal<Option<MappingVideo>, LocalStorage>,
) -> impl IntoView {
    let ctx = use_ctx();
    let id = video.id.clone();
    let wanted = slug.clone();
    let movie = kind == "movie";
    let mappings = fetch(ctx, move |api| {
        let existing = api.mapping_entries(&id)?;
        let entries = if movie {
            Vec::new()
        } else {
            api.series_mapping_entries(&wanted)?
        };
        Ok((existing, entries))
    });
    let target = StoredValue::new((video.id, kind, slug));
    view! {
        text(class = "file-info-value") {{video.path}}
        {move || match mappings.get() {
            Load::Loading => AnyView::new(view! { text {"Loading mappings…"} }),
            Load::Failed(error) => AnyView::new(view! {
                text(class = "action-error") {{error}}
                DialogFooter {
                    Button(variant = ButtonVariant::Secondary, on:click = move |_| selected.set(None)) {"Back"}
                }
            }),
            Load::Ready((existing, entries)) => AnyView::new(view! {
                MappingChoices(target = target, existing = existing, entries = entries, busy = busy, loaded = loaded, selected = selected)
            }),
        }}
    }
}

#[component]
fn MappingChoices(
    target: StoredValue<(String, String, String)>,
    existing: Vec<Entry>,
    entries: Vec<Entry>,
    busy: RwSignal<bool>,
    loaded: RwSignal<Load<Show>>,
    selected: RwSignal<Option<MappingVideo>, LocalStorage>,
) -> impl IntoView {
    let ctx = use_ctx();
    let (_, kind, slug) = target.get_value();
    let movie = kind == "movie";
    let was_mapped = movie && existing.iter().any(|entry| entry.slug == slug);
    let movie_mapped = RwSignal::new_local(if was_mapped {
        Checked::Yes
    } else {
        Checked::No
    });
    let local_slugs: BTreeSet<_> = entries.iter().map(|entry| entry.slug.clone()).collect();
    let initial = StoredValue::new_local(
        existing
            .iter()
            .filter(|entry| local_slugs.contains(&entry.slug))
            .map(|entry| entry.slug.clone())
            .collect::<BTreeSet<_>>(),
    );
    let chosen = RwSignal::new_local(initial.get_value());
    let local_slugs = StoredValue::new(local_slugs);
    let entries = StoredValue::new_local(
        entries
            .into_iter()
            .map(|entry| {
                let label = episode_label(&entry);
                let search = label.to_lowercase();
                (entry.slug, label, search)
            })
            .collect::<Vec<_>>(),
    );
    let filter = RwSignal::new_local(String::new());
    let error = RwSignal::new(None::<String>);
    let changed = move || {
        if movie {
            movie_mapped.get().is_checked() != was_mapped
        } else {
            chosen.with(|chosen| initial.with_value(|initial| chosen != initial))
        }
    };
    let save = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let (id, kind, slug) = target.get_value();
        let local = local_slugs.get_value();
        let mut links = chosen.get_untracked();
        let link_movie = movie && movie_mapped.get_untracked().is_checked();
        fetch_then(
            ctx,
            move |api| {
                // The link endpoint replaces every association for a file. Carry over
                // associations to other titles from the latest server response.
                for entry in api.mapping_entries(&id)? {
                    if !local.contains(&entry.slug) && !(movie && entry.slug == slug) {
                        links.insert(entry.slug);
                    }
                }
                api.replace_video_mapping(
                    &id,
                    &links.into_iter().collect::<Vec<_>>(),
                    link_movie.then_some(&slug),
                )?;
                Ok(api.show(&kind, &slug).ok())
            },
            move |result| {
                if busy.try_set(false).is_some() {
                    return;
                }
                match result {
                    Load::Ready(Some(show)) => {
                        let _ = loaded.try_set(Load::Ready(show));
                    }
                    Load::Ready(None) => error.set(Some(
                        "Mapping saved. Reopen this title to refresh the video list.".into(),
                    )),
                    Load::Failed(message) => error.set(Some(message)),
                    Load::Loading => {}
                }
            },
        );
    };
    let movie_box = NodeRef::new();
    let movie_label = NodeRef::new();
    view! {
        if move || movie {
            row(class = "mapping-choice") {
                Checkbox(
                    node_ref = movie_box,
                    labelled_by = movie_label,
                    checked = movie_mapped,
                    disabled = Signal::derive_local(move || busy.get())
                )
                Label(node_ref = movie_label, control = movie_box) {"Link to this movie"}
            }
        } else {
            Input(value = filter, label = "Filter episodes", placeholder = "Filter episodes")
            column(class = "detail-file-list") {
                for entry in move || {
                    let query = filter.get().trim().to_lowercase();
                    entries.with_value(|entries| entries.iter()
                        .filter(|(_, _, search)| search.contains(&query))
                        .map(|(slug, label, _)| (slug.clone(), label.clone()))
                        .collect::<Vec<_>>())
                }, key = |entry: &(String, String)| entry.0.clone() {
                    MappingEntry(slug = entry.0, label = entry.1, chosen = chosen, busy = busy)
                }
            }
        }
        if move || error.get().is_some() {
            text(class = "action-error") {{error.get().unwrap_or_default()}}
        }
        DialogFooter {
            Button(
                variant = ButtonVariant::Secondary,
                disabled = Signal::derive_local(move || busy.get()),
                on:click = move |_| selected.set(None)
            ) {"Back"}
            Button(disabled = Signal::derive_local(move || busy.get() || !changed()), on:click = move |_| save()) {"Save mappings"}
        }
    }
}

#[component]
fn MappingEntry(
    slug: String,
    label: String,
    chosen: RwSignal<BTreeSet<String>, LocalStorage>,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let slug = StoredValue::new_local(slug);
    let field = NodeRef::new();
    let name = NodeRef::new();
    view! {
        row(class = "mapping-choice") {
            Checkbox(
                node_ref = field,
                labelled_by = name,
                disabled = Signal::derive_local(move || busy.get()),
                checked = Binding::controlled(
                    Signal::derive_local(move || slug.with_value(|slug| {
                        if chosen.with(|set| set.contains(slug)) { Checked::Yes } else { Checked::No }
                    })),
                    move |checked: Checked| {
                        let slug = slug.get_value();
                        chosen.update(|set| {
                            if checked.is_checked() {
                                set.insert(slug);
                            } else {
                                set.remove(&slug);
                            }
                        });
                    }
                )
            )
            Label(node_ref = name, control = field) {{label}}
        }
    }
}

fn episode_label(entry: &Entry) -> String {
    entry.number_label().map_or_else(
        || entry.title(),
        |number| format!("{number} · {}", entry.title()),
    )
}
