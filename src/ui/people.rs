//! A person from a cast or crew, and a studio: who or what it is, and what it is in.

use crate::api::{Page, Person, Quality, Role as Part, Show, Studio};
use crate::state::{Load, fetch_again, fetch_then, use_ctx};
use crate::ui::parts::page_error;
use zgui::reactive::UnsyncCallback;
use crate::ui::details::{job_label, provider_links};
use crate::ui::library::{KINDS, SORTS, segments};
use crate::ui::widgets::*;
use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::view::view::AnyView;

/// How many titles one request for a studio asks for.
const PAGE: u32 = 60;

#[component]
pub fn PersonPage(slug: String) -> impl IntoView {
    let ctx = use_ctx();
    let (data, again) = fetch_again(ctx, move |api| Ok((api.person(&slug)?, api.roles(&slug)?)));
    view! {
        column(class = "screen") {
            Header()
            column(class = "scroll", node_ref = ctx.page_scroll) {
                {move || match data.get() {
                    Load::Loading => AnyView::new(view! { row(class = "empty") { box(class = "spinner") } }),
                    Load::Failed(e) => AnyView::new(view! {
                        column(class = "library") {
                            {page_error("Could not load this person", e, Some(again))}
                        }
                    }),
                    Load::Ready((person, roles)) => person_body(person, roles),
                }}
            }
        }
    }
}

/// The wide picture a page about someone or something opens on: artwork from the best rated of
/// their titles, with the portrait or logo and the name on it.
pub fn entity_hero(
    backdrop: Option<String>,
    picture: AnyView,
    name: String,
    facts: AnyView,
) -> AnyView {
    let has_backdrop = backdrop.is_some();
    AnyView::new(view! {
        box(class = "backdrop backdrop--entity") {
            if move || has_backdrop {
                image(class = "backdrop__img", src = backdrop.clone())
            }
            box(class = "backdrop__shade")
            box(class = "backdrop__fade")
            row(class = "backdrop__top") { BackLink(on_media = true) }
            row(class = "entity-hero") {
                {picture}
                column(class = "entity-hero__body") {
                    text(class = "page-title entity-hero__name", a11y:role = Role::Heading, a11y:level = 1usize) {{name}}
                    {facts}
                }
            }
        }
    })
}

/// The artwork of the best rated show among `shows` that has some.
pub fn best_backdrop<'a>(shows: impl Iterator<Item = &'a Show>) -> Option<String> {
    let ctx = use_ctx();
    let original = ctx.prefer_original_images();
    shows
        .filter(|s| s.backdrop(original).is_some())
        .max_by(|a, b| {
            a.score()
                .unwrap_or(0.0)
                .total_cmp(&b.score().unwrap_or(0.0))
        })
        .and_then(|s| s.backdrop(original))
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::High)))
}

/// Which of a person's parts the grid shows.
#[derive(Clone, Copy, PartialEq)]
enum Parts {
    All,
    Acting,
    Crew,
}

/// One card a show, with every part they had in it, such as `as Ellie, Writer`.
fn cards(roles: &[Part], parts: Parts) -> Vec<(Show, String)> {
    let mut out: Vec<(Show, Vec<String>)> = Vec::new();
    for role in roles {
        let acting = role.kind == "actor";
        if parts == Parts::Acting && !acting || parts == Parts::Crew && acting {
            continue;
        }
        let part = if acting {
            role.character
                .as_ref()
                .and_then(|c| c.name.as_deref())
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map_or_else(|| "Actor".to_string(), |n| format!("as {n}"))
        } else {
            job_label(&role.kind)
        };
        match out.iter_mut().find(|(show, _)| show.id == role.show.id) {
            Some((_, notes)) if !notes.contains(&part) => notes.push(part),
            Some(_) => {}
            None => out.push((role.show.clone(), vec![part])),
        }
    }
    out.into_iter()
        .map(|(show, notes)| (show, notes.join(", ")))
        .collect()
}

fn titles(n: usize) -> String {
    if n == 1 {
        "1 title".into()
    } else {
        format!("{n} titles")
    }
}

fn person_body(person: Person, mut roles: Vec<Part>) -> AnyView {
    let ctx = use_ctx();
    use_window().set_title(format!("{} — Vyoo", person.name));
    // Newest first, whether the show is a movie or a serie.
    let year = |s: &Show| {
        s.air_date
            .clone()
            .or_else(|| s.start_air.clone())
            .unwrap_or_default()
    };
    roles.sort_by_key(|r| std::cmp::Reverse(year(&r.show)));
    let acts = roles.iter().any(|r| r.kind == "actor");
    let crews = roles.iter().any(|r| r.kind != "actor");
    let both = acts && crews;
    let tab = RwSignal::new(0usize);
    let roles = StoredValue::new(roles);
    let shown = Memo::new(move |_| {
        let parts = match tab.get() {
            1 => Parts::Acting,
            2 => Parts::Crew,
            _ => Parts::All,
        };
        roles.with_value(|roles| cards(roles, parts))
    });
    let total = roles.with_value(|roles| cards(roles, Parts::All).len());
    let src = person
        .image
        .as_ref()
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::Medium)));
    let has_src = src.is_some();
    let initials: String = person
        .name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    let latin = person.latin_name.clone().filter(|l| *l != person.name);
    let has_latin = latin.is_some();
    let links = provider_links(&person.external_id);
    let backdrop = roles.with_value(|roles| best_backdrop(roles.iter().map(|r| &r.show)));
    let picture = AnyView::new(view! {
        box(class = "person__photo entity-hero__photo") {
            text(class = "person__initials") {{initials}}
            if move || has_src {
                image(class = "person__img", src = src.clone())
            }
        }
    });
    let facts = AnyView::new(view! {
        row(class = "entity-hero__facts") {
            if move || has_latin {
                text(class = "entity-hero__fact") {{latin.clone().unwrap_or_default()}}
            }
            text(class = "entity-hero__fact") {{titles(total)}}
            {links}
        }
    });
    let hero = entity_hero(backdrop, picture, person.name.clone(), facts);
    AnyView::new(view! {
        {hero}
        column(class = "library entity-body") {
            if move || both {
                row(class = "filters") { {segments("Show", &["All", "Acting", "Crew"], tab)} }
            }
            if move || total == 0 {
                column(class = "empty") {
                    text(class = "empty__title") {"Nothing of theirs is in your library"}
                }
            }
            box(class = "grid") {
                for card in move || shown.get(), key = |c: &(Show, String)| c.0.id.clone() {
                    PosterCard(show = card.0, note = card.1)
                }
            }
        }
    })
}

#[component]
pub fn StudioPage(slug: String) -> impl IntoView {
    let ctx = use_ctx();
    let (studio, again) = {
        let slug = slug.clone();
        fetch_again(ctx, move |api| {
            let studio = api.studio(&slug)?;
            let best = api
                .studio_shows(&slug, "-rating:themoviedatabase", None, 8)
                .map(|page| page.items)
                .unwrap_or_default();
            Ok((studio, best))
        })
    };
    let slug = StoredValue::new(slug);
    // The Library's kinds, less collections, which no studio makes.
    let kinds = &KINDS[..3];
    let kind = RwSignal::new(0usize);
    let sort = RwSignal::new(0usize);
    let shows = RwSignal::new(Vec::<Show>::new());
    let next_page = RwSignal::new(None::<String>);
    let status = RwSignal::new(Load::<()>::Loading);
    let generation = StoredValue::new(0u64);

    let load_first = move || {
        let order = SORTS[sort.get_untracked()].1;
        let only = KINDS[kind.get_untracked()].1;
        generation.update_value(|g| *g += 1);
        let wanted = generation.get_value();
        status.set(Load::Loading);
        fetch_then(
            ctx,
            move |api| api.studio_shows(&slug.get_value(), order, only, PAGE),
            move |result: Load<Page<Show>>| {
                if generation.try_get_value() != Some(wanted) {
                    return;
                }
                match result {
                    Load::Ready(page) => {
                        shows.set(page.items);
                        next_page.set(page.next);
                        status.set(Load::Ready(()));
                    }
                    Load::Failed(e) => status.set(Load::Failed(e)),
                    Load::Loading => {}
                }
            },
        );
    };
    let load_more = move || {
        let Some(url) = next_page.get_untracked() else {
            return;
        };
        next_page.set(None);
        let wanted = generation.get_value();
        let requested = url.clone();
        fetch_then(
            ctx,
            move |api| api.page::<Show>(&requested),
            move |result: Load<Page<Show>>| {
                if generation.try_get_value() != Some(wanted) {
                    return;
                }
                match result {
                    Load::Ready(page) => {
                        shows.update(|s| s.extend(page.items));
                        next_page.set(page.next);
                    }
                    // The button comes back, to ask for the same page again.
                    Load::Failed(_) => next_page.set(Some(url)),
                    Load::Loading => {}
                }
            },
        );
    };
    let reload = RenderEffect::new(move |_| {
        kind.track();
        sort.track();
        load_first();
    });
    on_cleanup_local(move || drop(reload));

    let kind_picker = segments("Show", &kinds.iter().map(|k| k.0).collect::<Vec<_>>(), kind);
    let sort_picker = segments("Sort by", &SORTS.map(|s| s.0), sort);
    view! {
        column(class = "screen") {
            Header()
            column(class = "scroll", node_ref = ctx.page_scroll) {
                {move || match studio.get() {
                    Load::Ready((studio, best)) => studio_head(studio, best, shows, next_page, status),
                    Load::Failed(e) => AnyView::new(view! {
                        column(class = "library") {
                            {page_error("Could not load this studio", e, Some(again))}
                        }
                    }),
                    Load::Loading => AnyView::new(view! { box(class = "backdrop backdrop--entity") }),
                }}
                column(class = "library entity-body") {
                    row(class = "filters") {
                        {kind_picker}
                        spacer()
                        box { {sort_picker} }
                    }
                    {move || match status.get() {
                        Load::Failed(e) => page_error(
                            "Could not load what this studio made",
                            e,
                            Some(UnsyncCallback::new(move |()| load_first())),
                        ),
                        Load::Loading if shows.with_untracked(Vec::is_empty) => AnyView::new(view! {
                            row(class = "empty") { box(class = "spinner") }
                        }),
                        _ => AnyView::new(view! {
                            column(class = "grid-wrap") {
                                if move || shows.with(Vec::is_empty) {
                                    column(class = "empty") {
                                        text(class = "empty__title") {"Nothing of this kind"}
                                    }
                                }
                                box(class = "grid", class:grid-stale = move || status.get() == Load::Loading) {
                                    for show in move || shows.get(), key = |s: &Show| s.id.clone() {
                                        PosterCard(show = show)
                                    }
                                }
                                if move || next_page.with(Option::is_some) {
                                    row(class = "more") {
                                        control(
                                            class = "btn",
                                            tabindex = Focus::Sequential,
                                            a11y:role = Role::Button,
                                            on:click = move |_| load_more(),
                                            a11y:label = "Load more"
                                        ) {
                                            text {"Load more"}
                                        }
                                    }
                                }
                            }
                        }),
                    }}
                }
            }
        }
    }
}

fn studio_head(
    studio: Studio,
    best: Vec<Show>,
    shows: RwSignal<Vec<Show>>,
    next_page: RwSignal<Option<String>>,
    status: RwSignal<Load<()>>,
) -> AnyView {
    let ctx = use_ctx();
    use_window().set_title(format!("{} — Vyoo", studio.name));
    let src = studio
        .logo
        .as_ref()
        .map(|i| ctx.api.with_value(|a| a.image_url(i, Quality::Medium)));
    let has_src = src.is_some();
    let initial = studio.name.chars().next().unwrap_or('?').to_string();
    let links = provider_links(&studio.external_id);
    let name = studio.name.clone();
    let picture = AnyView::new(view! {
        box(class = "studio-logo") {
            if move || has_src {
                image(class = "studio-logo__img", src = src.clone(), a11y:label = name.clone())
            } else {
                text(class = "studio-logo__initial") {{initial.clone()}}
            }
        }
    });
    let facts = AnyView::new(view! {
        row(class = "entity-hero__facts") {
            text(class = "entity-hero__fact") {
                {move || {
                    let n = shows.with(Vec::len);
                    match (status.get(), next_page.with(Option::is_some)) {
                        (Load::Ready(()), false) => titles(n),
                        (Load::Ready(()), true) => format!("{n}+ titles"),
                        _ => String::new(),
                    }
                }}
            }
            {links}
        }
    });
    entity_hero(
        best_backdrop(best.iter()),
        picture,
        studio.name.clone(),
        facts,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Character;

    fn role(show: &str, kind: &str, character: Option<&str>) -> Part {
        Part {
            id: format!("{show}-{kind}"),
            kind: kind.into(),
            character: character.map(|c| Character {
                name: Some(c.into()),
            }),
            show: Show {
                id: show.into(),
                ..Show::default()
            },
        }
    }

    #[test]
    fn one_card_a_show_with_every_part() {
        let roles = [
            role("a", "actor", Some("Carlos ")),
            role("a", "director", None),
            role("a", "writer", None),
            role("b", "actor", None),
            role("c", "writer", None),
        ];
        let notes = |parts| {
            cards(&roles, parts)
                .into_iter()
                .map(|(s, n)| (s.id, n))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            notes(Parts::All),
            [
                ("a".into(), "as Carlos, Director, Writer".into()),
                ("b".into(), "Actor".into()),
                ("c".into(), "Writer".into()),
            ]
        );
        assert_eq!(
            notes(Parts::Acting),
            [
                ("a".into(), "as Carlos".into()),
                ("b".into(), "Actor".into())
            ]
        );
        assert_eq!(
            notes(Parts::Crew),
            [
                ("a".into(), "Director, Writer".into()),
                ("c".into(), "Writer".into())
            ]
        );
    }
}
