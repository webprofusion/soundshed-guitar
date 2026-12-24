//! A line of the list: a model or IR, a folder, or a pack's header (`resourceBrowser/resourceRow.ts`).

use rune::{Color, Cursor, El, Tx, col, el, row, text};

use super::actions::{self, row_menu};
use super::chrome::{Ink, anchor_of, anchored, icon_button};
use super::listing::{Listing, Pack};
use super::popovers::check_box;
use super::row::{LibRow, RowStatus, is_favourite, kind_name, norm_path, type_label};
use super::{Surface, list, list_mut, open_folder, set_filter, view};
use crate::app_state::{AppState, LibraryResourceDrag};
use crate::i18n::{tr, tr_args};
use crate::theme::{Theme, set_alpha};
use crate::ui::resource_rows::build_resource_thumbnail;
use crate::ui::widgets::icon_el;

const LONGEST_TAG: usize = 24;

/// Moves the keyboard's place to a line, as a press or a right click on it does.
pub fn highlight(s: &mut AppState, on: Surface, key: &str) {
    let l = list_mut(s, on);
    l.highlight = Some(key.to_string());
    l.anchor = Some(key.to_string());
}

/// Ticks or unticks a row; with `range`, every row from the one last touched to it.
pub fn set_checked(s: &mut AppState, key: &str, checked: bool, range: bool) {
    let all = super::listing(s, Surface::Page);
    let order: Vec<String> = all.listed_rows().map(|r| r.key.clone()).collect();
    let l = list_mut(s, Surface::Page);
    let keys = if range {
        super::model::range_keys(&order, l.anchor.as_deref(), key)
    } else {
        vec![key.to_string()]
    };
    l.highlight = Some(key.to_string());

    if !range {
        l.anchor = Some(key.to_string());
    }

    for k in keys {
        if !all.row(&k).is_some_and(can_check) {
            continue;
        }

        if checked {
            s.tones_lib_selected.insert(k);
        } else {
            s.tones_lib_selected.remove(&k);
        }
    }
}

/// Library entries can always be ticked; a file only where it can be reached.
pub fn can_check(r: &LibRow) -> bool {
    r.origin_is_library || r.is_available()
}

fn badge(theme: &Theme, label: &str, color: Color, help: &str) -> El {
    el().h(16.0)
        .px(6.0)
        .center()
        .radius(4.0)
        .fill(set_alpha(color, 0.14))
        .help(help)
        .child(text(label).font(theme.ui_font(9.5, 600.0)).color(color))
}

fn pressable(node: El, key: String, act: impl Fn(&mut AppState) + 'static) -> El {
    node.key(key)
        .role("button")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| act(s))
}

fn badges(theme: &Theme, ink: Ink, on: Surface, r: &LibRow) -> Vec<El> {
    let prefix = on.prefix();
    let mut out = Vec::new();

    if r.copies > 1 {
        let held = r.clone();
        out.push(pressable(
            badge(
                theme,
                &tr_args("library.copyCount", &[("count", &r.copies)]),
                ink.secondary,
                &tr_args("library.showTheCopiesOfThis", &[("copies", &r.copies)]),
            ),
            format!("{prefix}/copies/{}", r.key),
            move |s| actions::show_copies(s, on, &held),
        ));
    }

    let warn = |label: &str, help: &str| badge(theme, label, theme.warning(), help);

    match r.status {
        RowStatus::NotFound => out.push(warn(tr("library.notFound"), tr("library.theFileIsNotWhere"))),
        RowStatus::Moved => out.push(warn(tr("library.moved"), tr("library.theFileIsGoneFrom"))),
        RowStatus::Offline => out.push(warn(
            tr("library.driveNotConnected"),
            tr("library.theDriveOrFolderThis"),
        )),
        RowStatus::Ok => {}
    }

    if r.not_indexed {
        out.push(badge(
            theme,
            tr("library.notIndexed"),
            ink.muted,
            tr("library.notIndexedYetRescanFolders"),
        ));
    }

    if r.in_use {
        let title = if r.live {
            tr("library.loadedInTheChainNow")
        } else {
            tr("library.usedByAPresetOr")
        };
        out.push(if on == Surface::Page {
            let key = r.key.clone();
            pressable(
                badge(
                    theme,
                    tr("common.inUse2"),
                    theme.accent(),
                    &tr_args("library.clickToSeeWhereIt", &[("inUseTitle", &title)]),
                ),
                format!("{prefix}/used/{}", r.key),
                move |s| actions::toggle_details(s, on, &key, true),
            )
        } else {
            badge(theme, tr("common.inUse2"), theme.accent(), title)
        });
    }

    out
}

fn shortened(tag: &str) -> String {
    if tag.chars().count() > LONGEST_TAG {
        format!("{}…", tag.chars().take(LONGEST_TAG - 1).collect::<String>())
    } else {
        tag.to_string()
    }
}

/// A tag that filters the list by itself.
pub fn tag_pill(s: &AppState, theme: &Theme, on: Surface, key: String, tag: &str) -> El {
    let ink = Ink::on(theme, on);
    let picked = list(s, on).filter.has_tag(tag);
    let toggled = tag.to_string();
    pressable(
        el().h(16.0)
            .px(6.0)
            .center()
            .radius(8.0)
            .fill(if picked {
                theme.accent_tint()
            } else {
                set_alpha(ink.text, 0.07)
            })
            .border(1.0, if picked { theme.accent() } else { Color::TRANSPARENT })
            .hover_border(theme.accent())
            .help(tr_args("common.filterBy", &[("tag", &tag)]))
            .child(text(shortened(tag)).font(theme.ui_font(9.5, 500.0)).color(if picked {
                theme.accent()
            } else {
                ink.secondary
            })),
        key,
        move |s| set_filter(s, on, |f| f.toggle_tag(&toggled)),
    )
}

/// The kind and category, as far as the list does not say them itself.
fn kind_text(on: Surface, category_filtered: bool, r: &LibRow) -> String {
    let kind = if on == Surface::Page {
        type_label(&r.resource_type)
    } else {
        ""
    };
    let category = if category_filtered && on == Surface::Picker {
        String::new()
    } else {
        kind_name(&r.category)
    };
    [kind, category.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn meta(s: &AppState, theme: &Theme, on: Surface, r: &LibRow, title: &str) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let plain = |t: &str| text(t).font(theme.ui_font(10.5, 400.0)).color(ink.muted);
    let mut line = row().w_full().h(16.0).gap(7.0).center_y().clip_rounded(0.0);
    let kind = kind_text(on, list(s, on).filter.category != "all", r);

    if !kind.is_empty() {
        line = line.child(plain(&kind));
    }

    if !r.creator.is_empty() {
        let who = r.creator.clone();
        line = line.child(pressable(
            el().help(tr_args("library.showEverythingBy", &[("creator", &r.creator)]))
                .child(plain(&tr_args("common.by", &[("author", &r.creator)])).color(ink.secondary)),
            format!("{prefix}/by/{}", r.key),
            move |s| actions::show_creator(s, on, &who),
        ));
    }

    if !r.architecture.is_empty() {
        line = line.child(badge(
            theme,
            &r.architecture,
            ink.secondary,
            tr("common.modelArchitecture"),
        ));
    }

    if !r.gear.is_empty() && !title.to_lowercase().contains(&r.gear.to_lowercase()) {
        line = line.child(plain(&r.gear));
    }

    if !r.tone_type.is_empty() {
        line = line.child(plain(&r.tone_type));
    }

    for tag in &r.tags {
        line = line.child(tag_pill(s, theme, on, format!("{prefix}/tag/{}/{tag}", r.key), tag));
    }

    if !r.folder_label.is_empty() {
        let leaf = r
            .folder_label
            .rsplit(['/', '\\'])
            .find(|p| !p.is_empty())
            .unwrap_or(&r.folder_label);
        let path = r.folder_path.clone();
        line = line.child(pressable(
            el().help(tr_args("common.open2", &[("folderPath", &r.folder_path)]))
                .child(plain(&tr_args("library.in", &[("folderLabel", &leaf)])).color(ink.secondary)),
            format!("{prefix}/in/{}", r.key),
            move |s| open_folder(s, on, &path),
        ));
    }

    line
}

fn heart(s: &AppState, theme: &Theme, on: Surface, r: &LibRow) -> El {
    let ink = Ink::on(theme, on);

    if !can_check(r) {
        return el().size(28.0, 28.0);
    }

    let lit = is_favourite(s, r);
    let held = r.clone();
    icon_button(
        s,
        &format!("{}/fav/{}", on.prefix(), r.key),
        if lit { "ui-heart-filled" } else { "ui-heart" },
        14.0,
        if lit { theme.accent() } else { ink.muted },
        ink.hover(),
        if lit {
            tr("common.removeFromFavourites")
        } else if r.in_library {
            tr("common.addToFavourites")
        } else {
            tr("library.addToYourLibraryAnd")
        },
        move |s| actions::toggle_favourite(s, &held),
    )
}

fn buttons(s: &AppState, theme: &Theme, on: Surface, r: &LibRow, picked: bool, expanded: bool) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let key = |name: &str| format!("{prefix}/{name}/{}", r.key);
    let mut out = row().gap(1.0).center_y();

    if !r.origin_is_library && r.is_available() {
        out = out.child(if r.in_library {
            el().px(5.0).help(tr("library.thisFileIsInYour")).child(
                text(tr("library.inLibrary"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(ink.muted),
            )
        } else {
            let held = r.clone();
            icon_button(
                s,
                &key("add"),
                "ui-plus",
                12.0,
                ink.secondary,
                ink.hover(),
                tr("library.addToLibrary"),
                move |s| {
                    actions::add_to_library(s, std::slice::from_ref(&held), false, false);
                },
            )
        });
    }

    let fits = super::only_type(s, on).is_none_or(|o| o.eq_ignore_ascii_case(&r.resource_type));
    out = out.child(if r.is_available() && fits {
        let held = r.clone();
        icon_button(
            s,
            &key("listen"),
            "ui-play",
            12.0,
            if picked { theme.accent() } else { ink.secondary },
            ink.hover(),
            if on == Surface::Page {
                tr("library.listenToItInThe")
            } else {
                tr("library.listenToItInThis")
            },
            move |s| view::listen(s, on, &held),
        )
    } else {
        el().size(28.0, 28.0)
    });
    out = out.child(heart(s, theme, on, r));
    let (info, menu_key, held) = (r.key.clone(), key("menu"), r.clone());
    out.child(icon_button(
        s,
        &key("info"),
        "ui-info",
        13.0,
        if expanded { theme.accent() } else { ink.muted },
        ink.hover(),
        if expanded {
            tr("library.hideDetails")
        } else {
            tr("library.showDetails")
        },
        move |s| actions::toggle_details(s, on, &info, false),
    ))
    .child(anchored(
        icon_button(
            s,
            &menu_key,
            "ui-more",
            13.0,
            ink.muted,
            ink.hover(),
            tr("library.moreActions"),
            {
                let menu_key = menu_key.clone();
                move |s| {
                    highlight(s, on, &held.key);
                    let at = anchor_of(s, &menu_key);
                    row_menu(on, &held).open(s, &menu_key, at);
                }
            },
        ),
        &menu_key,
    ))
}

pub fn drag_of(r: &LibRow) -> LibraryResourceDrag {
    LibraryResourceDrag {
        resource_type: r.resource_type.clone(),
        library_id: r.library_id.clone(),
        file_path: r.file_path.clone(),
        name: r.name.clone(),
        category: r.category.clone(),
        indexed_only: r.library_id.is_empty(),
        ..Default::default()
    }
}

/// The ground and edge of a line that is picked, marked by the keyboard, or neither.
fn frame(node: El, theme: &Theme, ink: Ink, picked: bool, marked: bool) -> El {
    node.fill(if picked {
        theme.accent_tint()
    } else {
        Color::TRANSPARENT
    })
    .border(
        1.0,
        if marked {
            theme.accent()
        } else if picked {
            set_alpha(theme.accent(), 0.55)
        } else {
            Color::TRANSPARENT
        },
    )
    .hover_fill(set_alpha(ink.text, 0.06))
}

/// `title` stands in for the name under a pack's header, where the rest of it is said already.
pub fn build_row(s: &AppState, theme: &Theme, on: Surface, r: &LibRow, title: Option<&str>) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let l = list(s, on);
    let expanded = l.expanded.as_deref() == Some(r.key.as_str());
    let checked = on == Surface::Page && s.tones_lib_selected.contains(&r.key);
    let picked = checked || view::is_picked(s, on, r);
    let shown = title.unwrap_or(&r.name);
    let mut line = row()
        .key(format!("{prefix}/row/{}", r.key))
        .role("listitem")
        .w_full()
        .min_h(46.0)
        .px(8.0)
        .py(5.0)
        .gap(9.0)
        .center_y()
        .radius(6.0);

    if on == Surface::Page {
        let (key, ranged) = (r.key.clone(), r.key.clone());
        let tick = el()
            .key(format!("{prefix}/chk/{}", r.key))
            .role("checkbox")
            .focusable(true)
            .size(24.0, 28.0)
            .center()
            .cursor(Cursor::Pointer)
            .help(tr_args("common.select", &[("name", &r.name)]))
            .on_press(move |s: &mut AppState| {
                let now = !s.tones_lib_selected.contains(&key);
                set_checked(s, &key, now, false);
            })
            .on_press_with(
                rune::Mods {
                    shift: true,
                    ..Default::default()
                },
                move |s: &mut AppState| {
                    let now = !s.tones_lib_selected.contains(&ranged);
                    set_checked(s, &ranged, now, true);
                },
            )
            .child(check_box(s, theme, checked, ink.border));
        line = line.child(if can_check(r) {
            tick
        } else {
            tick.disabled(true).opacity(0.35)
        });
    }

    line = if title.is_none() {
        line.child(build_resource_thumbnail(s, theme, &r.resource_type, &r.image_url))
    } else {
        line.child(el().w(18.0))
    };

    let info = col()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(2.0)
        .opacity(if r.is_available() { 1.0 } else { 0.6 })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(shown)
                        .font(theme.ui_font(12.5, 600.0))
                        .color(ink.text)
                        .truncate()
                        .min_w(40.0),
                )
                .children(badges(theme, ink, on, r)),
        )
        .child(meta(s, theme, on, r, shown));
    line = line.child(info).child(buttons(s, theme, on, r, picked, expanded));
    let marked = l.highlight.as_deref() == Some(r.key.as_str());
    line = frame(line, theme, ink, picked, marked);

    let (press, twice, menu) = (r.clone(), r.clone(), r.clone());
    line = line
        .on_press(move |s: &mut AppState| view::press_row(s, on, &press))
        .on_double_press(move |s: &mut AppState, _tx: &mut Tx| view::double_press_row(s, on, &twice))
        .on_secondary_press(move |s: &mut AppState, pt, _tx: &mut Tx| {
            highlight(s, on, &menu.key);
            let key = format!("{prefix}/ctx/{}", menu.key);
            row_menu(on, &menu).open(s, &key, [pt.x, pt.y, 0.0, 0.0]);
        });

    if on == Surface::Page && r.is_available() {
        line = draggable(line, drag_of(r));
    }

    if !expanded {
        return line;
    }

    col().w_full().child(line).child(super::details::build(s, theme, on, r))
}

/// Lets a line be dragged to an effect of the chain, whose drop targets show while it is.
pub fn draggable(line: El, payload: LibraryResourceDrag) -> El {
    let (label, held) = (payload.name.clone(), payload.clone());
    line.drag_payload(payload)
        .drag_preview_label(label)
        .on_payload_drag_start(move |s: &mut AppState, _p, _tx| {
            s.dragging_library = Some(held.clone());
            s.library_drop_hover = None;
        })
        .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
            s.dragging_library = None;
            s.library_drop_hover = None;
        })
}

pub fn build_dir(s: &AppState, theme: &Theme, on: Surface, name: &str, path: &str) -> El {
    let ink = Ink::on(theme, on);
    let l = list(s, on);
    let key = format!("dir:{path}");
    let marked = l.highlight.as_deref() == Some(key.as_str());
    let been = !l.last_folder.is_empty() && norm_path(&l.last_folder) == norm_path(path);
    let to = path.to_string();
    let line = row()
        .key(format!("{}/row/{key}", on.prefix()))
        .role("button")
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(9.0)
        .center_y()
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_folder(s, on, &to))
        .child(icon_el(&s.assets, "ui-folder", 15.0, ink.secondary))
        .child(
            text(name)
                .font(theme.ui_font(12.5, 500.0))
                .color(ink.text)
                .truncate()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0),
        )
        .child(icon_el(&s.assets, "ui-chevron-right", 10.0, ink.muted));
    frame(line, theme, ink, been, marked)
}

/// "12 models by Sam": what a pack's header says under its title.
fn pack_meta(on: Surface, rows: &[&LibRow]) -> String {
    let irs = rows.iter().filter(|r| r.resource_type == "ir").count();
    let key = if irs == rows.len() {
        "tone3000.irs"
    } else if irs == 0 {
        "library.modelCount"
    } else {
        "library.itemCount"
    };
    let count = tr_args(key, &[("count", &rows.len())]);
    let creator = rows.iter().map(|r| r.creator.as_str()).find(|c| !c.is_empty());

    match creator {
        None => count,
        Some(c) => {
            let by = tr_args("common.by", &[("author", &c)]);

            if on == Surface::Picker {
                format!("{by} · {count}")
            } else {
                format!("{count} · {by}")
            }
        }
    }
}

pub fn toggle_pack(s: &mut AppState, on: Surface, key: &str, open: bool) {
    let l = list_mut(s, on);
    l.packs_open.insert(key.to_string(), open);

    if !open {
        l.pack_details.remove(key);
    }
}

pub fn build_pack(s: &AppState, theme: &Theme, on: Surface, all: &Listing, p: &Pack) -> El {
    let ink = Ink::on(theme, on);
    let prefix = on.prefix();
    let rows: Vec<&LibRow> = p.rows.iter().map(|&i| &all.rows[i]).collect();
    let mixed = rows.iter().any(|r| r.resource_type != rows[0].resource_type);
    let kind = if mixed { "nam" } else { rows[0].resource_type.as_str() };
    let image = rows
        .iter()
        .map(|r| r.image_url.as_str())
        .find(|u| !u.is_empty())
        .unwrap_or("");
    let highlight_key = format!("pack:{}", p.key);
    let marked = list(s, on).highlight.as_deref() == Some(highlight_key.as_str());
    let (key, open) = (p.key.clone(), p.open);
    let menu_key = format!("{prefix}/pack-menu/{}", p.key);
    let held: std::rc::Rc<Vec<LibRow>> = std::rc::Rc::new(rows.iter().map(|r| (*r).clone()).collect());
    let (by_button, by_right) = (held.clone(), held);
    let right_key = p.key.clone();
    let more = if actions::pack_menu(&by_button).is_empty() {
        // Its place is kept, so that the arrows of all packs line up.
        el().size(28.0, 28.0)
    } else {
        anchored(
            icon_button(
                s,
                &menu_key,
                "ui-more",
                13.0,
                ink.muted,
                ink.hover(),
                tr("library.moreActions"),
                {
                    let menu_key = menu_key.clone();
                    move |s| {
                        let at = anchor_of(s, &menu_key);
                        actions::pack_menu(&by_button).open(s, &menu_key, at);
                    }
                },
            ),
            &menu_key,
        )
    };
    let mut line = row()
        .key(format!("{prefix}/pack/{}", p.key))
        .role("button")
        .w_full()
        .h(48.0)
        .px(8.0)
        .gap(9.0)
        .center_y()
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            highlight(s, on, &format!("pack:{key}"));
            toggle_pack(s, on, &key, !open);
        })
        .on_secondary_press(move |s: &mut AppState, pt, _tx: &mut Tx| {
            highlight(s, on, &format!("pack:{right_key}"));
            let key = format!("{prefix}/pack-ctx/{right_key}");
            actions::pack_menu(&by_right).open(s, &key, [pt.x, pt.y, 0.0, 0.0]);
        });

    // The place of the rows' tick boxes, so that the pictures line up.
    if on == Surface::Page {
        line = line.child(el().w(24.0));
    }

    let line = line
        .child(build_resource_thumbnail(s, theme, kind, image))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(&p.title)
                        .font(theme.ui_font(12.5, 700.0))
                        .color(ink.text)
                        .truncate(),
                )
                .child(
                    text(pack_meta(on, &rows))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(ink.muted)
                        .truncate(),
                ),
        )
        .child(
            icon_el(
                &s.assets,
                if p.open { "ui-chevron-down" } else { "ui-chevron-right" },
                11.0,
                ink.muted,
            )
            .help(if p.open {
                tr("common.hideModels")
            } else {
                tr("common.showModels")
            }),
        )
        .child(more);
    frame(line, theme, ink, false, marked).fill(ink.raised)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_of(kind: &str, creator: &str) -> LibRow {
        LibRow {
            resource_type: kind.into(),
            creator: creator.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_pack_says_what_it_holds() {
        let (a, b) = (row_of("nam", ""), row_of("nam", "sam"));
        assert_eq!(pack_meta(Surface::Page, &[&a, &b]), "2 models · by sam");
        assert_eq!(pack_meta(Surface::Picker, &[&a, &b]), "by sam · 2 models");
        let ir = row_of("ir", "");
        assert_eq!(
            pack_meta(Surface::Page, &[&a, &ir]),
            tr_args("library.itemCount", &[("count", &2)])
        );
    }

    #[test]
    fn long_tags_are_cut_short() {
        assert_eq!(shortened("live"), "live");
        assert_eq!(shortened(&"x".repeat(30)).chars().count(), 24);
    }
}
