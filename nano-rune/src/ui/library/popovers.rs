//! The toolbar's two panels: Tags, which every other list with a tag filter opens too
//! (`ui/tag_filter.rs`), and Filters, what is rarely needed (`models/popovers.ts`). Both stay open
//! while they are worked.

use rune::{Color, Cursor, El, col, el, row, spacer, text};

use super::actions::ask_save_filter;
use super::chrome::link;
use super::listing::group_packs;
use super::model::{Group, ModelsFilter, Source, origin_label, sort_label, status_label};
use super::{Popover, Surface, clear_filters, effective_filter, list, query_text, set_filter};
use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::tr;
use crate::theme::{Theme, argb};
use crate::ui::page_bar::{self, panel_check, panel_choices};
use crate::ui::presets::new_folder;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::tag_filter;
use crate::ui::widgets::{anchored_popover_pos, icon_el};

pub fn open_filters(s: &mut AppState, on: Surface) {
    s.dropdown = None;
    s.lib_ui.popover = Some(Popover::Filters(on));
}

pub fn filters_key(on: Surface) -> String {
    format!("{}/filters", on.prefix())
}

pub fn build(s: &AppState, theme: &Theme) -> Option<El> {
    let (anchor, w, h, body) = match s.lib_ui.popover? {
        Popover::Tags(of) => (of.anchor_key(), 260.0, 330.0, tag_filter::menu(s, theme, of)),
        Popover::Filters(on) => (filters_key(on), 300.0, 250.0, filters(s, theme, on)),
        Popover::Panel(panel) => {
            let (w, h) = panel.size();
            (panel.key().to_string(), w, h, page_bar::panel_body(s, theme, panel))
        }
        Popover::NewPresetFolder(list) => (new_folder::key(list), 260.0, 80.0, new_folder::flyout(s, theme)),
    };

    let (x, y) = anchored_popover_pos(s, &anchor, w, h, false, 200.0, 160.0);
    Some(
        el().key("lib-pop/backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(|s: &mut AppState| s.lib_ui.popover = None)
            .child(
                col()
                    .key("lib-pop/card")
                    .absolute(x, y)
                    .w(s.fit_w(w))
                    .padding(10.0)
                    .gap(9.0)
                    .radius(8.0)
                    .fill(theme.modal_bg())
                    .border(1.0, theme.modal_border())
                    .shadow(8.0, 24.0, argb(0x88000000))
                    .on_press(|_: &mut AppState| {})
                    .child(in_reach(s, theme, y, body)),
            ),
    )
}

/// A panel taller than the room under its top scrolls; the tag list does so by itself.
fn in_reach(s: &AppState, theme: &Theme, y: f32, body: El) -> El {
    if !s.is_phone() || matches!(s.lib_ui.popover, Some(Popover::Tags(_))) {
        return body;
    }

    col()
        .key("lib-pop/scroll")
        .w_full()
        .max_h((s.bottom_edge() - y - 30.0).max(80.0))
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(body)
}

fn choices(
    theme: &Theme,
    on: Surface,
    name: &'static str,
    legend: &str,
    values: &[(&'static str, &'static str)],
    current: &str,
    set: fn(&mut ModelsFilter, &str),
) -> El {
    let mut buttons = row().w_full().gap(5.0).flex_wrap();

    for (value, label) in values {
        let (picked, value) = (*value == current, *value);
        buttons = buttons.child(
            el().key(format!("lib-pop/{name}/{value}"))
                .role("button")
                .focusable(true)
                .h(24.0)
                .px(9.0)
                .center()
                .radius(5.0)
                .fill(if picked {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(1.0, if picked { theme.accent() } else { theme.modal_border() })
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| set_filter(s, on, |f| set(f, value)))
                .child(text(*label).font(theme.ui_font(11.0, 500.0)).color(theme.modal_text())),
        );
    }

    col()
        .w_full()
        .gap(5.0)
        .child(
            text(legend)
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.modal_text_muted()),
        )
        .child(buttons)
}

fn filters(s: &AppState, theme: &Theme, on: Surface) -> El {
    let f = effective_filter(s, on);
    let group = list(s, on).source.group();
    let library = group == Group::Library;
    let any = tr("common.any");
    let mut body = col().w_full().gap(10.0);

    if super::toolbar::folds_into_filters(s, on) {
        body = body.children(from_the_toolbar(s, theme, on));
    }

    if library && f.kind != "ir" {
        body = body.child(choices(
            theme,
            on,
            "arch",
            tr("common.architecture"),
            &[("all", any), ("A1", "A1"), ("A2", "A2")],
            &f.architecture,
            |f, v| f.architecture = v.to_string(),
        ));
    }

    if library {
        let origins = ["all", "built-in", "local", "tone3000", "imported"].map(|o| (o, origin_label(o)));
        body = body.child(choices(
            theme,
            on,
            "origin",
            tr("common.source"),
            &origins,
            &f.origin,
            |f, v| f.origin = v.to_string(),
        ));
    }

    let statuses: Vec<_> = ModelsFilter::statuses_for(group)
        .iter()
        .map(|v| (*v, status_label(v)))
        .collect();
    body = body.child(choices(
        theme,
        on,
        "status",
        tr("common.status"),
        &statuses,
        &f.status,
        |f, v| f.status = v.to_string(),
    ));

    if library {
        let grouped = group_packs(s);
        body = body.child(
            row()
                .key("lib-pop/packs")
                .role("checkbox")
                .focusable(true)
                .gap(7.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::RESOURCES_LIBRARY_GROUP_PACKS,
                        (!grouped).into(),
                    )
                })
                .child(check_box(s, theme, grouped, theme.modal_border()))
                .child(
                    text(tr("common.groupPacks"))
                        .font(theme.ui_font(12.0, 400.0))
                        .color(theme.modal_text()),
                ),
        );
    }

    let mut foot = row().w_full().center_y();

    if library && on == Surface::Page {
        let can = f.is_active(query_text(s, on));
        let save = link(
            theme,
            "lib-pop/save",
            tr("library.saveTheseFilters2"),
            11.5,
            "",
            ask_save_filter,
        );
        foot = foot.child(if can { save } else { save.disabled(true).opacity(0.45) });
    }

    body.child(
        foot.child(spacer())
            .child(link(theme, "lib-pop/reset", tr("common.reset"), 11.5, "", move |s| {
                clear_filters(s, on)
            })),
    )
}

/// What the toolbar has beside Filters in a window with the room.
fn from_the_toolbar(s: &AppState, theme: &Theme, on: Surface) -> Vec<El> {
    let l = list(s, on);
    let sorts = ModelsFilter::sorts_for(l.source.group());
    let labels: Vec<_> = sorts.iter().map(|sort| sort_label(sort)).collect();
    let picked = sorts.iter().position(|sort| *sort == l.filter.sort);
    let mut top =
        row()
            .w_full()
            .gap(12.0)
            .center_y()
            .child(tag_filter::button(s, theme, tag_filter::TagList::Library(on)));

    if l.source != Source::Favourites {
        top = top.child(
            panel_check(
                s,
                theme,
                "lib-pop/favs",
                tr("common.favouritesOnly"),
                l.filter.favourites_only,
                move |s| set_filter(s, on, |f| f.favourites_only = !f.favourites_only),
            )
            .w(0.0)
            .grow(1.0),
        );
    }

    let sort = panel_choices(
        s,
        theme,
        "lib-pop/sort",
        tr("common.sort"),
        &labels,
        picked,
        move |s, i| set_filter(s, on, |f| f.sort = sorts[i].to_string()),
    );
    vec![top, sort]
}

pub fn check_box(s: &AppState, theme: &Theme, on: bool, border: Color) -> El {
    el().size(15.0, 15.0)
        .center()
        .radius(3.0)
        .fill(if on { theme.accent() } else { theme.input() })
        .border(1.0, if on { theme.accent() } else { border })
        .children(on.then(|| icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())))
}
