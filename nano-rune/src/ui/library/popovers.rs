//! The toolbar's two panels: Tags, a list of every tag of which several can be on, and Filters,
//! what is rarely needed (`models/popovers.ts`). Both stay open while they are worked.

use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use rune::{Color, Cursor, El, col, el, row, spacer, text, text_input};

use super::actions::ask_save_filter;
use super::chrome::{Ink, link};
use super::listing::group_packs;
use super::model::{Group, ModelsFilter, grouped, origin_label, same_text, status_label};
use super::{Popover, Surface, clear_filters, effective_filter, known_tags, list, only_type, query_text, set_filter};
use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::tr;
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb};
use crate::ui::widgets::{anchored_popover_pos, icon_el};

pub fn toggle(s: &mut AppState, on: Surface, which: Popover) {
    s.dropdown = None;
    let open = s.lib_ui.popover == Some((on, which));
    s.lib_ui.popover = (!open).then_some((on, which));
    s.lib_ui.tag_find = TextEdit::new("");

    if !open && which == Popover::Tags {
        s.pending_focus_key = Some("lib-pop/find".to_string());
    }
}

pub fn anchor_key(on: Surface, which: Popover) -> String {
    let name = if which == Popover::Tags { "tags" } else { "filters" };
    format!("{}/{name}", on.prefix())
}

pub fn build(s: &AppState, theme: &Theme) -> Option<El> {
    let (on, which) = s.lib_ui.popover?;

    let (w, h, body) = match which {
        Popover::Tags => (260.0, 330.0, tags(s, theme, on)),
        Popover::Filters => (300.0, 250.0, filters(s, theme, on)),
    };

    let (x, y) = anchored_popover_pos(s, &anchor_key(on, which), w, h, false, 200.0, 160.0);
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
                    .child(body),
            ),
    )
}

/// Every tag with its count, those that are on and no longer known first.
fn tag_choices(known: Vec<(String, usize)>, active: &ModelsFilter) -> Vec<(String, usize)> {
    active
        .tags
        .iter()
        .filter(|t| !known.iter().any(|k| same_text(&k.0, t)))
        .map(|t| (t.clone(), 0))
        .chain(known.iter().cloned())
        .collect()
}

fn tags(s: &AppState, theme: &Theme, on: Surface) -> El {
    let filter = &list(s, on).filter;
    let find = s.lib_ui.tag_find.text.trim().to_lowercase();
    let all = tag_choices(known_tags(s, only_type(s, on)), filter);
    let found: Vec<_> = all
        .iter()
        .filter(|t| find.is_empty() || t.0.to_lowercase().contains(&find))
        .collect();
    let mut rows = col().w_full().gap(1.0);

    for (tag, count) in &found {
        let picked = filter.has_tag(tag);
        let toggled = tag.clone();
        rows = rows.child(
            row()
                .key(format!("lib-pop/tag/{tag}"))
                .role("checkbox")
                .focusable(true)
                .w_full()
                .h(26.0)
                .px(6.0)
                .gap(7.0)
                .center_y()
                .radius(5.0)
                .hover_fill(Ink::dialog(theme).hover())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| set_filter(s, on, |f| f.toggle_tag(&toggled)))
                .child(el().w(12.0).child(if picked {
                    icon_el(&s.assets, "ui-check", 11.0, theme.accent())
                } else {
                    el()
                }))
                .child(
                    text(tag)
                        .font(theme.ui_font(12.0, if picked { 600.0 } else { 400.0 }))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .w(0.0)
                        .min_w(0.0),
                )
                .children((*count > 0).then(|| {
                    text(grouped(*count))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_muted())
                })),
        );
    }

    if found.is_empty() {
        rows = rows.child(
            el().py(12.0).px(6.0).child(
                text(if find.is_empty() {
                    tr("library.noTagsYet")
                } else {
                    tr("library.noTagMatches")
                })
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_muted()),
            ),
        );
    }

    col()
        .w_full()
        .gap(9.0)
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.lib_ui.tag_find, theme.ui_font(12.0, 400.0))
                        .key("lib-pop/find")
                        .single_line()
                        .label(tr("library.findATag2"))
                        .placeholder(tr("library.findATag"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.lib_ui.tag_find),
                ),
        )
        .child(
            col()
                .key("lib-pop/list")
                .w_full()
                .max_h(230.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .child(rows),
        )
        .child(link(
            theme,
            "lib-pop/manage",
            tr("common.manageTags"),
            11.5,
            "",
            move |s| super::tag_manager::open(s, on),
        ))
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

pub fn check_box(s: &AppState, theme: &Theme, on: bool, border: Color) -> El {
    el().size(15.0, 15.0)
        .center()
        .radius(3.0)
        .fill(if on { theme.accent() } else { theme.input() })
        .border(1.0, if on { theme.accent() } else { border })
        .children(on.then(|| icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_that_is_on_can_always_be_taken_off() {
        let f = ModelsFilter {
            tags: vec!["Gone".into(), "live".into()],
            ..Default::default()
        };
        let shown = tag_choices(vec![("Clean".into(), 4), ("Live".into(), 2)], &f);
        assert_eq!(
            shown,
            [
                ("Gone".to_string(), 0),
                ("Clean".to_string(), 4),
                ("Live".to_string(), 2)
            ]
        );
    }
}
