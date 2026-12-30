//! The blend editor's model table (`blendEditor/table.ts`): a row for each model, a column for each
//! parameter, a level trim, and the row's actions.

use super::blend_edit_state::{ModelFacts, param_label, short_number, shown_value};
use super::blend_editor::shown_trim;
use super::blend_editor_run::*;
use super::*;
use crate::app_state::DropdownItem;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::dropdown;
use std::collections::HashMap;

const MODEL_MIN_W: f32 = 170.0;
const PARAM_W: f32 = 92.0;
const ADD_W: f32 = 54.0;
const LEVEL_W: f32 = 76.0;
const GAP: f32 = 8.0;

pub(super) fn build_table(
    s: &AppState,
    theme: &Theme,
    e: &BlendEdit,
    facts: &HashMap<String, ModelFacts>,
    width: f32,
) -> El {
    // On a low page it takes the height there is.
    let low = s.is_low_page();
    let fill = |e: El| if low { e.h(0.0).grow(1.0).min_h(0.0) } else { e };
    let frame = |inside: El| {
        fill(col())
            .w_full()
            .radius(6.0)
            .border(1.0, theme.modal_border())
            .clip_rounded(6.0)
            .child(inside)
    };

    if e.data.rows.is_empty() {
        return frame(
            col().w_full().py(24.0).px(12.0).items_center().child(
                text(tr("blends.noModelsYetAddModels"))
                    .font(theme.ui_font(12.0, 400.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    }

    let params: &[String] = if e.data.sweep { &[] } else { &e.data.params };
    let unused: Vec<&'static str> = ui_shared::BLEND_PARAM_SPECS
        .iter()
        .map(|p| p.id)
        .filter(|id| !e.data.sweep && !e.data.params.iter().any(|p| p == id))
        .collect();
    let actions_w = if e.data.sweep { 78.0 } else { 26.0 };
    let line = || row().w_full().pl(8.0).pr(SCROLL_BAR_W).gap(GAP).center_y();
    let head_words = |words: &str| {
        text(words.to_uppercase())
            .font(theme.ui_font(11.0, 700.0).tracking(0.7))
            .color(theme.modal_text_secondary())
    };

    let mut header = line()
        .h(28.0)
        .fill(theme.modal_bg_raised())
        .child(head_words(tr("common.model")).grow(1.0).min_w(0.0));

    for p in params {
        let words = tr_args("common.remove2", &[("label", &param_label(p))]);
        let gone = p.clone();
        header = header.child(
            row()
                .w(PARAM_W)
                .center_y()
                .gap(2.0)
                .child(head_words(param_label(p)))
                .child(
                    small_button(
                        s,
                        theme,
                        &format!("be/pdel/{p}"),
                        (Some("ui-close"), None),
                        false,
                        move |s| {
                            change_blend(s, |b, _| b.remove_param(&gone));
                        },
                    )
                    .label(words.as_str())
                    .help(words.as_str()),
                ),
        );
    }

    if !unused.is_empty() {
        let items = unused
            .iter()
            .map(|id| DropdownItem::new(param_label(id), false))
            .collect();
        let ids = unused.clone();
        header = header.child(
            dropdown("be/padd", s, theme, "+", Some(ADD_W), 22.0, items, move |s, i| {
                if let Some(id) = ids.get(i) {
                    change_blend(s, |b, library| b.add_param(id, library));
                }
            })
            .label(tr("blends.addAParameter"))
            .help(tr("blends.addAParameter")),
        );
    }

    header = header
        .child(
            head_words(tr("common.level"))
                .w(LEVEL_W)
                .help(tr("blends.levelTrimInDb")),
        )
        .child(el().w(actions_w));

    let count = e.data.rows.len();
    let mut body = col().w_full();

    for (i, r) in e.data.rows.iter().enumerate() {
        let known = facts.get(&r.id);
        let name = known
            .map(|m| m.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| tr_args("blends.missing", &[("row", &r.id)]));
        let arch = known.map_or("", |m| m.arch);
        let mut tr_row = line()
            .key(format!("be/row/{}", r.id))
            .py(3.0)
            .hover_fill(theme.modal_bg_raised())
            .child(
                row()
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(name.as_str())
                            .font(theme.ui_font(12.0, 400.0))
                            .color(if known.is_some() {
                                theme.modal_text()
                            } else {
                                theme.error()
                            })
                            .truncate()
                            .grow(1.0)
                            .w(0.0)
                            .min_w(0.0)
                            .help(name.as_str()),
                    )
                    .children((!arch.is_empty()).then(|| {
                        el().px(5.0).radius(8.0).border(1.0, theme.modal_border()).child(
                            text(arch)
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_muted()),
                        )
                    })),
            );

        for p in params {
            let now = r
                .values
                .get(p)
                .map(|v| short_number(shown_value(p, *v)))
                .unwrap_or_default();
            let words = tr_args("blends.for", &[("label", &param_label(p)), ("name", &name)]);
            tr_row = tr_row.child(cell(
                theme,
                e,
                format!("be/v/{}/{p}", r.id),
                &words,
                &now,
                "",
                PARAM_W,
                BlendCellAt::Value(r.id.clone(), p.clone()),
            ));
        }

        if !unused.is_empty() {
            tr_row = tr_row.child(el().w(ADD_W));
        }

        let words = tr_args("blends.levelTrimInDbFor", &[("name", &name)]);
        let mut actions = row().w(actions_w).justify_end().gap(2.0);

        if e.data.sweep {
            for (key, icon, words, to, off) in [
                ("up", "↑", tr("common.moveUp"), i.wrapping_sub(1), i == 0),
                ("down", "↓", tr("common.moveDown"), i + 1, i + 1 == count),
            ] {
                actions = actions.child(
                    small_button(
                        s,
                        theme,
                        &format!("be/{key}/{}", r.id),
                        (None, Some(icon)),
                        off,
                        move |s| {
                            change_blend(s, |b, _| {
                                if i < b.rows.len() && to < b.rows.len() {
                                    b.rows.swap(i, to);
                                }
                            });
                        },
                    )
                    .label(words)
                    .help(words),
                );
            }
        }

        let gone = r.id.clone();
        actions = actions.child(
            small_button(
                s,
                theme,
                &format!("be/rm/{}", r.id),
                (Some("ui-close"), None),
                false,
                move |s| {
                    change_blend(s, |b, _| b.rows.retain(|r| r.id != gone));
                },
            )
            .label(tr_args("common.remove2", &[("label", &name)]))
            .help(tr("blends.removeFromBlend")),
        );
        tr_row = tr_row
            .child(cell(
                theme,
                e,
                format!("be/t/{}", r.id),
                &words,
                &shown_trim(r.trim_db),
                "0",
                LEVEL_W,
                BlendCellAt::Trim(r.id.clone()),
            ))
            .child(actions);
        body = body
            .child(tr_row)
            .children((i + 1 < count).then(|| el().w_full().h(1.0).fill(set_alpha(theme.modal_border(), 0.5))));
    }

    let add_w = if unused.is_empty() { 0.0 } else { ADD_W + GAP };
    let needed = MODEL_MIN_W
        + 8.0
        + SCROLL_BAR_W
        + params.len() as f32 * (PARAM_W + GAP)
        + add_w
        + LEVEL_W
        + actions_w
        + 2.0 * GAP;
    let rows = col().key("be/rows").w_full().scroll_with_bar(theme).child(body);
    let table = fill(col())
        .child(header)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(if low {
            fill(rows)
        } else {
            rows.max_h((s.viewport[1] * 0.46).min(420.0))
        });

    // Too many knobs for the window: the table scrolls sideways.
    if needed > width {
        frame(if low {
            let table = table.grow(0.0).h_full().w(needed).min_w(needed);
            fill(row()).w_full().min_w(0.0).scroll_x().child(table)
        } else {
            row().w_full().min_w(0.0).scroll_x().child(table.w(needed))
        })
    } else {
        frame(table.w_full())
    }
}

fn small_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    (icon, glyph): (Option<&str>, Option<&str>),
    off: bool,
    press: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Tool,
        icon,
        glyph,
        Some(22.0),
        22.0,
        10.0,
        off,
        press,
    )
}

/// A number typed into the table: taken when it is left or Enter is pressed.
#[allow(clippy::too_many_arguments)]
fn cell(
    theme: &Theme,
    e: &BlendEdit,
    key: String,
    label: &str,
    now: &str,
    placeholder: &str,
    w: f32,
    at: BlendCellAt,
) -> El {
    let open = e.cells.get(&key).filter(|c| c.edit.focused || c.edit.text != c.was);
    let shown = open.map_or_else(|| TextEdit::new(now), |c| c.edit.clone());
    let (id, on_blur, was) = (key.clone(), key.clone(), now.to_string());
    row()
        .w(w)
        .h(24.0)
        .px(6.0)
        .center_y()
        .radius(4.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(
            text_input(&shown, theme.ui_font(11.5, 500.0))
                .key(key)
                .single_line()
                .label(label)
                .help(label)
                .placeholder(placeholder, theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(move |s: &mut AppState| {
                    let e = s
                        .blend_editor
                        .edit
                        .as_mut()
                        .expect("the table is only drawn for an open blend");

                    // One nobody typed in is thrown away when the value has changed under it.
                    if e.cells.get(&id).is_some_and(|c| c.edit.text == c.was && c.was != was) {
                        e.cells.remove(&id);
                    }

                    &mut e
                        .cells
                        .entry(id.clone())
                        .or_insert_with(|| BlendCell {
                            edit: TextEdit::new(was.clone()),
                            was: was.clone(),
                            at: at.clone(),
                        })
                        .edit
                })
                .on_submit(|_: &mut AppState, tx: &mut Tx| tx.blur())
                .on_focus_lost(move |s: &mut AppState, _| commit_cell(s, &on_blur)),
        )
}
