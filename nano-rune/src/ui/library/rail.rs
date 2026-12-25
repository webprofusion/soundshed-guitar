//! The rail of places the list can show, or the menu it folds into (`models/view.ts`).

use crate::ui::scroll_bar::ScrollBar;
use rune::{Color, Cursor, El, Tx, col, el, row, text};

use super::chrome::{Ink, Menu, anchor_of, anchored, icon_button};
use super::model::{Source, grouped};
use super::row::norm_path;
use super::{Surface, active_root, collections, folders, kind_counts, list, only_type, root_label, roots, set_source};
use crate::app_state::{AppState, ConfirmAction};
use crate::i18n::{tr, tr_args};
use crate::theme::{Theme, set_alpha};

/// One place of the rail.
struct Place {
    source: Source,
    label: String,
    count: Option<usize>,
    help: String,
    /// Its drive or folder cannot be reached.
    offline: bool,
}

enum Entry {
    Heading(&'static str),
    Place(Place),
    AddFile,
    AddFolder,
}

fn entries(s: &AppState, on: Surface) -> Vec<Entry> {
    let only = only_type(s, on);
    let of_type = |t: &str| (t == "nam" || t == "ir") && only.is_none_or(|o| o.eq_ignore_ascii_case(t));
    let library: usize = s
        .client
        .resources
        .iter()
        .filter(|(t, _)| of_type(t))
        .map(|(_, l)| l.len())
        .sum();
    let starred = s
        .client
        .resources
        .iter()
        .filter(|(t, _)| of_type(t))
        .flat_map(|(_, l)| l.iter())
        .filter(|r| {
            let fav = &s.client.ext.resource_favorites;
            fav.contains(&r.id) || (!r.file_hash.is_empty() && fav.contains(&format!("idx:{}", r.file_hash)))
        })
        .count();
    let idx = &s.client.ext.local_index;
    let everything = kind_counts(s)
        .iter()
        .filter(|c| of_type(&c.0))
        .map(|c| c.2)
        .sum::<usize>();
    let place = |source, label: &str, count, help: &str| {
        Entry::Place(Place {
            source,
            label: label.to_string(),
            count,
            help: help.to_string(),
            offline: false,
        })
    };
    let mut out = vec![
        place(
            Source::All,
            tr("common.all"),
            Some(everything.max(library)),
            tr("library.everythingInYourLibraryAnd"),
        ),
        Entry::Heading(tr("common.library")),
        place(Source::Library, tr("common.allLibrary"), Some(library), ""),
        place(Source::Favourites, tr("common.favourites"), Some(starred), ""),
    ];

    for f in s.saved_library_filters() {
        // The dialog lists one type, so a filter for the other has nothing to show there.
        if only.is_none_or(|o| f.filter.kind == "all" || f.filter.kind.is_empty() || f.filter.kind == o) {
            out.push(place(
                Source::Saved(f.name.clone()),
                &f.name,
                None,
                tr("library.savedFilter"),
            ));
        }
    }

    if on == Surface::Picker
        && !s.resource_picker_for_cab_match
        && s.resource_picker.as_ref().is_some_and(|p| !p.node_id.is_empty())
    {
        out.push(Entry::AddFile);
    }

    out.push(Entry::Heading(tr("common.folders")));
    out.push(place(
        Source::Folders,
        tr("common.allFolders"),
        Some(idx.total_entries),
        "",
    ));

    for r in roots(s) {
        let failed = idx.listing.error.is_some() && norm_path(&idx.listing.path) == norm_path(&r.path);
        out.push(Entry::Place(Place {
            label: root_label(&r),
            help: r.path.clone(),
            offline: failed || !r.exists,
            source: Source::Root(r.id),
            count: None,
        }));
    }

    out.push(Entry::AddFolder);

    if on == Surface::Page {
        out.push(Entry::Heading(tr("settings.collections")));
        let made = collections::offered(s).into_iter();
        out.extend(made.map(|c| place(Source::Collection(c), c.label(), None, "")));
    }

    out
}

fn add_file(s: &mut AppState) {
    if let Some(rp) = s.resource_picker.clone() {
        s.proto
            .browse_node_resource(&rp.node_id, &rp.resource_type, rp.resource_index);
    }
}

fn ask_delete_filter(s: &mut AppState, name: &str) {
    s.ask_confirm(
        tr("library.deleteSavedFilter"),
        tr_args("library.deleteTheSavedFilter", &[("name", &name)]).replace("//", "\n\n"),
        tr("common.delete"),
        ConfirmAction::DeleteSavedFilter(name.to_string()),
    );
}

/// The name of the place that is open, on the button the rail folds into.
pub fn source_label(s: &AppState, on: Surface) -> String {
    match &list(s, on).source {
        Source::All => tr("common.all").to_string(),
        Source::Library => tr("common.library").to_string(),
        Source::Favourites => tr("common.favourites").to_string(),
        Source::Saved(name) => name.clone(),
        Source::Folders => tr("common.allFolders").to_string(),
        Source::Collection(c) => c.label().to_string(),
        Source::Root(_) => active_root(s, on).map_or_else(|| tr("common.folder").to_string(), |r| root_label(&r)),
    }
}

/// The rail as a menu, where there is no room for it.
pub fn open_places(s: &mut AppState, on: Surface) {
    let key = format!("{}/places", on.prefix());
    let mut m = Menu::default();
    let picked = list(s, on).source.clone();

    for e in entries(s, on) {
        match e {
            Entry::Heading(label) => m.header(label),
            Entry::AddFile => m.item(tr("common.addFile"), add_file),
            Entry::AddFolder => m.item(tr("common.addFolder"), move |s| folders::add(s, on)),
            Entry::Place(p) => {
                let hint = if p.offline {
                    Some(tr("library.driveNotConnected").to_string())
                } else {
                    p.count.map(grouped)
                };
                let source = p.source.clone();
                m.choice(p.label, hint, p.source == picked, move |s| {
                    set_source(s, on, source.clone())
                });
            }
        }
    }

    let at = anchor_of(s, &key);
    m.open(s, &key, at);
}

pub fn build_rail(s: &AppState, theme: &Theme, on: Surface) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let mut rail = col().w_full().gap(1.0).pb(8.0);
    let line = |key: String, active: bool| {
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.55)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(ink.text, 0.06))
            .cursor(Cursor::Pointer)
    };

    for e in entries(s, on) {
        rail = rail.child(match e {
            Entry::Heading(label) => el().w_full().px(8.0).pt(10.0).pb(3.0).child(
                text(label.to_uppercase())
                    .font(theme.ui_font(9.5, 600.0).tracking(0.7))
                    .color(ink.muted),
            ),
            Entry::AddFile => line(format!("{prefix}/add-file"), false)
                .help(tr("library.addAFileFromDisk"))
                .on_press(add_file)
                .child(
                    text(tr("library.addFile"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(ink.muted),
                ),
            Entry::AddFolder => line(format!("{prefix}/add-folder"), false)
                .on_press(move |s: &mut AppState| folders::add(s, on))
                .child(
                    text(tr("library.addFolder"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(ink.muted),
                ),
            Entry::Place(p) => {
                let active = p.source == list(s, on).source;
                let key = format!("{prefix}/src/{}", p.source.key());
                let source = p.source.clone();
                let mut r = line(key, active)
                    .on_press(move |s: &mut AppState| set_source(s, on, source.clone()))
                    .child(
                        text(&p.label)
                            .font(theme.ui_font(12.0, 500.0))
                            .color(if active { ink.text } else { ink.secondary })
                            .truncate()
                            .grow(1.0)
                            .w(0.0)
                            .min_w(0.0),
                    );

                if !p.help.is_empty() {
                    r = r.help(p.help.clone());
                }

                if let Some(n) = p.count {
                    r = r.child(text(grouped(n)).font(theme.ui_font(10.0, 500.0)).color(ink.muted));
                }

                if p.offline {
                    r = r.child(
                        el().help(tr("library.driveNotConnected"))
                            .child(text("⚠").font(theme.ui_font(11.0, 500.0)).color(theme.warning())),
                    );
                }

                match &p.source {
                    Source::Saved(name) => {
                        let name = name.clone();
                        r.child(
                            icon_button(
                                s,
                                &format!("{prefix}/filter-del/{name}"),
                                "ui-close",
                                8.0,
                                ink.muted,
                                ink.hover(),
                                tr("library.deleteThisSavedFilter"),
                                move |s| ask_delete_filter(s, &name),
                            )
                            .size(20.0, 20.0),
                        )
                    }
                    Source::Root(id) => {
                        let root = roots(s).into_iter().find(|r| r.id == *id);
                        let menu_key = format!("{prefix}/root-menu/{id}");
                        let (held, right) = (root.clone(), root);
                        r = r.on_secondary_press(move |s: &mut AppState, pt, _tx: &mut Tx| {
                            if let Some(root) = &right {
                                folders::open_menu(s, on, root, Some([pt.x, pt.y, 0.0, 0.0]));
                            }
                        });
                        r.child(anchored(
                            icon_button(
                                s,
                                &menu_key,
                                "ui-more",
                                12.0,
                                ink.muted,
                                ink.hover(),
                                tr("library.folderActions"),
                                move |s| {
                                    if let Some(root) = &held {
                                        folders::open_menu(s, on, root, None);
                                    }
                                },
                            )
                            .size(20.0, 20.0),
                            &menu_key,
                        ))
                    }
                    _ => r,
                }
            }
        });
    }

    col()
        .key(format!("{prefix}/rail"))
        .w(if on == Surface::Page { 208.0 } else { 192.0 })
        .h_full()
        .pl(if on == Surface::Page { 16.0 } else { 10.0 })
        .pr(10.0)
        .pt(8.0)
        .scroll_with_bar(theme)
        .child(rail)
}
