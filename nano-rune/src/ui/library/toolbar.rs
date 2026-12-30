//! What stands over the list: the toolbar, the row of active filters and the folder path
//! (`models/view.ts`).

use rune::{Color, Cursor, El, col, el, row, spacer, text, text_input};

use super::actions::{toggle_status, tools_menu};
use super::chrome::{Ink, Menu, anchor_of, anchored, icon_button, link};
use super::listing::{Empty, Listing};
use super::model::{
    Group, ModelsFilter, Source, count_label, grouped, kind_is_picked, kind_label_for, kind_options, sort_label,
};
use super::rail::{open_places, source_label};
use super::row::norm_path;
use super::{
    Surface, active_root, clear_filters, current_folder, kind_counts, list, only_type, open_folder, places, popovers,
    root_label, set_filter, set_query,
};
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::theme::{Theme, set_alpha};
use crate::ui::fit_row::fit_row;
use crate::ui::tag_filter::{self, TagList};
use crate::ui::widgets::icon_el;

/// A button of the toolbar: what it says, a count when something is set, and a caret for a menu.
#[allow(clippy::too_many_arguments)]
pub fn tool(
    s: &AppState,
    theme: &Theme,
    ink: Ink,
    key: &str,
    label: &str,
    badge: usize,
    set: bool,
    caret: bool,
    help: &str,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    let lit = set || badge > 0;
    anchored(
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if lit { theme.accent_tint() } else { ink.raised })
            .border(1.0, if lit { theme.accent() } else { ink.border })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .help(help)
            .on_press(move |s: &mut AppState| act(s))
            .child(
                text(label)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(ink.text)
                    .truncate()
                    .max_w(150.0),
            )
            .children((badge > 0).then(|| {
                el().px(5.0).h(15.0).center().radius(8.0).fill(theme.accent()).child(
                    text(badge.to_string())
                        .font(theme.ui_font(11.0, 700.0))
                        .color(theme.on_accent()),
                )
            }))
            .children(caret.then(|| icon_el(&s.assets, "ui-caret", 8.0, ink.muted))),
        key,
    )
}

fn open_kinds(s: &mut AppState, on: Surface, key: &str) {
    let filter = list(s, on).filter.clone();
    let only = only_type(s, on).map(String::from);
    let mut m = Menu::default();

    for o in kind_options(&kind_counts(s), only.as_deref()) {
        let picked = kind_is_picked(&o, &filter);
        let label = if o.indent {
            format!("    {}", o.label)
        } else {
            o.label.clone()
        };
        let whole = only.is_some();
        m.choice(label, Some(grouped(o.count)), picked, move |s| {
            set_filter(s, on, |f| {
                f.category = o.category.clone();

                if !whole {
                    f.kind = o.kind.clone();

                    if o.kind == "ir" {
                        f.architecture = "all".into();
                    }
                }
            })
        });
    }

    let at = anchor_of(s, key);
    m.open(s, key, at);
}

fn open_sorts(s: &mut AppState, on: Surface, key: &str) {
    let l = list(s, on);
    let (group, picked) = (l.source.group(), l.filter.sort.clone());
    let mut m = Menu::default();

    for sort in ModelsFilter::sorts_for(group) {
        m.choice(sort_label(sort), None, *sort == picked, move |s| {
            set_filter(s, on, |f| f.sort = sort.to_string())
        });
    }

    let at = anchor_of(s, key);
    m.open(s, key, at);
}

/// The menu the rail folds into where there is no room for it.
pub fn places_button(s: &AppState, theme: &Theme, on: Surface) -> Option<El> {
    (!s.is_wide()).then(|| {
        tool(
            s,
            theme,
            Ink::on(theme, on),
            &format!("{}/places", on.prefix()),
            &source_label(s, on),
            0,
            false,
            true,
            tr("library.whereToLook"),
            move |s| open_places(s, on),
        )
    })
}

/// The bar over the page in a phone-sized window. The order, the tags and Favourites only are in
/// Filters there; a collection has nothing to filter.
pub fn phone_bar(s: &AppState, theme: &Theme, filters: bool) -> El {
    let on = Surface::Page;
    let find = filters.then(|| {
        [
            search_field(s, theme, on).w(0.0).grow(1.0).min_w(90.0),
            kind_button(s, theme, on),
            filters_button(s, theme, on),
        ]
    });
    crate::ui::tones::tones_bar(s, theme)
        .lead(places_button(s, theme, on))
        .find(find.into_iter().flatten())
        .tail(filters.then(|| more_button(s, theme, on)))
        .build(s, theme)
}

fn search_field(s: &AppState, theme: &Theme, on: Surface) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let k = |name: &str| format!("{prefix}/{name}");

    let placeholder = match only_type(s, on) {
        None => tr("library.searchModelsAndIrs"),
        Some("ir") => tr("library.searchIrs"),
        Some(_) => tr("common.searchModels"),
    };

    let edit = match on {
        Surface::Page => &s.tones_lib_search,
        Surface::Picker => &s.resource_search,
    };

    let has_text = !edit.text.is_empty();
    row()
        .h(30.0)
        .px(9.0)
        .gap(7.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, ink.border)
        .child(icon_el(&s.assets, "ui-search", 13.0, ink.muted))
        .child(
            text_input(edit, theme.ui_font(12.0, 400.0))
                .key(k("search"))
                .single_line()
                .label(tr("common.searchModelsAndIrs"))
                .help(tr("common.searchModelsAndIrs"))
                .placeholder(placeholder, ink.muted)
                .color(ink.text)
                .grow(1.0)
                .min_w(0.0)
                .on_edit(move |s: &mut AppState| match on {
                    Surface::Page => &mut s.tones_lib_search,
                    Surface::Picker => &mut s.resource_search,
                }),
        )
        .children(has_text.then(|| {
            icon_button(
                s,
                &k("search-clear"),
                "ui-close",
                9.0,
                ink.muted,
                ink.hover(),
                tr("common.clear"),
                move |s| set_query(s, on, ""),
            )
            .size(20.0, 20.0)
        }))
}

fn kind_button(s: &AppState, theme: &Theme, on: Surface) -> El {
    let ink = Ink::on(theme, on);
    let l = list(s, on);
    let kind_key = format!("{}/kind", on.prefix());
    tool(
        s,
        theme,
        ink,
        &kind_key,
        &kind_label_for(&l.filter, on == Surface::Picker),
        0,
        l.filter.category != "all" || (on == Surface::Page && l.filter.kind != "all"),
        true,
        if on == Surface::Page {
            tr("common.kind")
        } else {
            tr("common.category")
        },
        {
            let key = kind_key.clone();
            move |s| open_kinds(s, on, &key)
        },
    )
}

/// Whether the tags, the order and the favourites are in the Filters panel, for want of room beside it.
pub(super) fn folds_into_filters(s: &AppState, on: Surface) -> bool {
    match on {
        Surface::Page => s.is_phone(),
        Surface::Picker => s.is_narrow(),
    }
}

fn filters_button(s: &AppState, theme: &Theme, on: Surface) -> El {
    let ink = Ink::on(theme, on);
    let filter = &list(s, on).filter;
    // What has a button of its own beside it in a window with the room.
    let in_filters = if folds_into_filters(s, on) {
        filter.tags.len() + usize::from(filter.favourites_only)
    } else {
        0
    };
    tool(
        s,
        theme,
        ink,
        &popovers::filters_key(on),
        tr("common.filters"),
        list(s, on).filter.popover_count() + in_filters,
        false,
        true,
        tr("library.moreFilters"),
        move |s| popovers::open_filters(s, on),
    )
}

fn more_button(s: &AppState, theme: &Theme, on: Surface) -> El {
    let ink = Ink::on(theme, on);
    let more_key = format!("{}/more", on.prefix());
    anchored(
        icon_button(
            s,
            &more_key,
            "ui-more",
            14.0,
            ink.secondary,
            ink.hover(),
            tr("common.tools"),
            {
                let key = more_key.clone();
                move |s| {
                    let at = anchor_of(s, &key);
                    tools_menu(s, on).open(s, &key, at);
                }
            },
        )
        .size(30.0, 30.0)
        .border(1.0, ink.border),
        &more_key,
    )
}

pub fn build_toolbar(s: &AppState, theme: &Theme, on: Surface, listing: &Listing) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let l = list(s, on);
    let k = |name: &str| format!("{prefix}/{name}");
    let fav = (l.source != Source::Favourites).then(|| {
        let lit = l.filter.favourites_only;
        el().key(k("favs"))
            .role("button")
            .focusable(true)
            .size(30.0, 30.0)
            .center()
            .radius(6.0)
            .fill(if lit { theme.accent_tint() } else { ink.raised })
            .border(1.0, if lit { theme.accent() } else { ink.border })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .help(tr("common.favouritesOnly"))
            .on_press(move |s: &mut AppState| set_filter(s, on, |f| f.favourites_only = !f.favourites_only))
            .child(icon_el(
                &s.assets,
                if lit { "ui-heart-filled" } else { "ui-heart" },
                13.0,
                if lit { theme.accent() } else { ink.muted },
            ))
    });
    let sort_key = k("sort");
    let sort = tool(
        s,
        theme,
        ink,
        &sort_key,
        sort_label(&l.filter.sort),
        0,
        false,
        true,
        tr("common.sort"),
        {
            let key = sort_key.clone();
            move |s| open_sorts(s, on, &key)
        },
    );
    let count = text(if listing.empty == Some(Empty::Loading) {
        String::new()
    } else {
        count_label(listing.shown, listing.total)
    })
    .key(k("count"))
    .font(theme.ui_font(11.0, 500.0))
    .color(ink.muted);
    let places = places_button(s, theme, on);
    let picker = on == Surface::Picker;
    let steps = picker.then(|| {
        let step = |key: &str, icon: &str, help: &str, by: isize| {
            let can = super::view::neighbour(s, listing, by).is_some();
            let b = icon_button(s, &k(key), icon, 12.0, ink.secondary, ink.hover(), help, move |s| {
                super::view::step(s, by)
            })
            .size(26.0, 30.0);

            if can { b } else { b.disabled(true).opacity(0.4) }
        };
        row()
            .gap(2.0)
            .child(step("prev", "ui-chevron-left", tr("library.previousInTheList"), -1))
            .child(step("next", "ui-chevron-right", tr("library.nextInTheList"), 1))
    });

    // The dialog is narrower: what is not a filter goes on a line of its own.
    let folded = folds_into_filters(s, on);

    let (tail, below) = match steps {
        Some(steps) => {
            let below = row()
                .w_full()
                .gap(6.0)
                .center_y()
                .children(folded.then(|| kind_button(s, theme, on)))
                .child(steps)
                .child(more_button(s, theme, on))
                .child(spacer())
                .child(count);
            (Vec::new(), Some(below))
        }
        None => (vec![more_button(s, theme, on), count], None),
    };

    let first = fit_row(s, &k("tools"), || {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .children(places)
            .child(search_field(s, theme, on).grow(1.0).w(0.0).min_w(140.0))
            .children((!folded).then(|| kind_button(s, theme, on)))
            .children(fav.filter(|_| !folded))
            .children((!folded).then(|| tag_filter::button(s, theme, TagList::Library(on))))
            .children((!folded).then_some(sort))
            .child(filters_button(s, theme, on))
            .children(tail)
    });
    col().w_full().gap(6.0).child(first).children(below)
}

pub fn build_chips(s: &AppState, theme: &Theme, on: Surface) -> Option<El> {
    let ink = Ink::on(theme, on);
    let chips = list(s, on).filter.chips();

    if chips.is_empty() {
        return None;
    }

    let mut out = row()
        .key(format!("{}/chips", on.prefix()))
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap();

    for (id, label) in chips {
        let gone = id.clone();
        let key = format!("{}/chip/{id}", on.prefix());
        out = out.child(tag_filter::chip(s, theme, ink, &key, &label, move |s| {
            set_filter(s, on, |f| *f = std::mem::take(f).without_chip(&gone))
        }));
    }

    Some(out.child(link(
        theme,
        &format!("{}/chip/all", on.prefix()),
        tr("common.clearAll"),
        11.0,
        "",
        move |s| clear_filters(s, on),
    )))
}

/// The parts of a folder below the one the user added: each name with its path.
fn crumbs(root: &str, folder: &str) -> Vec<(String, String)> {
    let base = root.trim_end_matches(['/', '\\']);
    let Some(rest) = folder.get(base.len()..).filter(|_| {
        folder
            .get(..base.len())
            .is_some_and(|head| norm_path(head) == norm_path(base))
    }) else {
        return Vec::new();
    };
    let mut at = base.len();
    let mut out = Vec::new();

    for part in rest.split(['/', '\\']) {
        at += part.len();

        if !part.is_empty() {
            out.push((part.to_string(), folder[..at].to_string()));
        }

        at += 1;
    }

    out
}

fn problem(
    theme: &Theme,
    key: String,
    label: String,
    help: &str,
    on: bool,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .h(24.0)
        .px(8.0)
        .center()
        .radius(11.0)
        .fill(if on {
            set_alpha(theme.warning(), 0.2)
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, set_alpha(theme.warning(), 0.7))
        .cursor(Cursor::Pointer)
        .help(help)
        .on_press(move |s: &mut AppState| act(s))
        .child(
            text(format!("⚠ {label}"))
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.warning()),
        )
}

/// The open folder's path with Up, and what is wrong with the files, over the lists of folders.
pub fn build_path(s: &AppState, theme: &Theme, on: Surface, listing: &Listing) -> Option<El> {
    let l = list(s, on);
    let group = l.source.group();

    if group == Group::Library {
        return None;
    }

    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let idx = &s.client.ext.local_index;
    let mut bar = row()
        .key(format!("{prefix}/path"))
        .w_full()
        .min_h(24.0)
        .gap(6.0)
        .center_y();
    let mut any = false;

    if let Some(root) = active_root(s, on) {
        any = true;
        let folder = current_folder(s, on);
        let parts = crumbs(&root.path, &folder);

        let up = match parts.len() {
            0 => None,
            1 => Some(root.path.clone()),
            n => Some(parts[n - 2].1.clone()),
        };

        let at_top = up.is_none();
        let button = row()
            .key(format!("{prefix}/up"))
            .role("button")
            .focusable(true)
            .h(24.0)
            .px(7.0)
            .gap(5.0)
            .center_y()
            .radius(5.0)
            .hover_fill(ink.hover())
            .cursor(Cursor::Pointer)
            .help(tr("library.upOneLevel"))
            .on_press(move |s: &mut AppState| {
                if let Some(path) = &up {
                    open_folder(s, on, path);
                }
            })
            .child(icon_el(&s.assets, "ui-arrow-up", 11.0, ink.secondary))
            .child(
                text(tr("common.up"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(ink.secondary),
            );
        bar = bar.child(if at_top {
            button.disabled(true).opacity(0.45)
        } else {
            button
        });

        if on == Surface::Picker {
            // Where this kind of slot opens: go to it, and make it the folder shown.
            let (go, set) = places::default_help(s, on, &folder);

            if let Some(help) = go {
                bar = bar.child(icon_button(
                    s,
                    "rp/go-default",
                    "ui-home",
                    13.0,
                    ink.secondary,
                    ink.hover(),
                    &help,
                    move |s| places::go_to_default(s, on),
                ));
            }

            let lit = places::is_default(s, on, &folder);
            let here = folder.clone();
            bar = bar.child(icon_button(
                s,
                "rp/set-default",
                if lit { "ui-star-filled" } else { "ui-star" },
                13.0,
                if lit { theme.accent() } else { ink.secondary },
                ink.hover(),
                &set,
                move |s| places::toggle_default(s, on, &here),
            ));
        }

        let last = parts.len();
        let all = std::iter::once((root_label(&root), root.path.clone())).chain(parts);
        let mut trail = row().gap(3.0).center_y().grow(1.0).w(0.0).min_w(0.0).flex_wrap();

        for (i, (name, path)) in all.enumerate() {
            if i > 0 {
                trail = trail.child(text("›").font(theme.ui_font(11.0, 400.0)).color(ink.muted));
            }

            let here = i == last;
            let crumb = text(name)
                .font(theme.ui_font(11.5, if here { 600.0 } else { 400.0 }))
                .color(if here { ink.text } else { ink.secondary });
            trail = trail.child(if here {
                crumb
            } else {
                el().key(format!("{prefix}/crumb/{i}"))
                    .role("button")
                    .focusable(true)
                    .px(3.0)
                    .radius(4.0)
                    .hover_fill(ink.hover())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| open_folder(s, on, &path))
                    .child(crumb)
            });
        }

        if listing.from_index {
            trail = trail.child(
                text(tr("library.andItsSubfolders"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(ink.muted),
            );
        }

        bar = bar.child(trail);
    } else {
        bar = bar.child(spacer());
    }

    for (count, status, label, help) in [
        (
            idx.missing_locations,
            "not-found",
            tr_args("library.notFound3", &[("count", &grouped(idx.missing_locations))]),
            tr("library.showTheEntriesWhoseFile"),
        ),
        (
            idx.offline_locations,
            "offline",
            tr("library.driveNotConnected").to_string(),
            tr("library.showTheEntriesOnA"),
        ),
    ] {
        if count > 0 {
            any = true;
            bar = bar.child(problem(
                theme,
                format!("{prefix}/problem/{status}"),
                label,
                help,
                l.filter.status == status,
                move |s| toggle_status(s, on, status),
            ));
        }
    }

    any.then_some(bar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_the_path_leads_to_its_folder() {
        assert_eq!(
            crumbs("D:\\Tones\\", "D:\\Tones\\Amps\\Plexi"),
            [
                ("Amps".to_string(), "D:\\Tones\\Amps".to_string()),
                ("Plexi".to_string(), "D:\\Tones\\Amps\\Plexi".to_string())
            ]
        );
        assert!(crumbs("D:\\Tones", "d:/tones").is_empty());
        assert!(crumbs("D:\\Tones", "E:\\Other").is_empty());
    }
}
