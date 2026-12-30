//! The blend editor: one screen with the name, mode and axis on top, the model table, what is wrong
//! and the tools, then the Try knobs. What it does is in `blend_editor_run`.

use super::blend_edit_state::{param_label, param_spec, short_number, shown_value, stored_value};
use super::blend_editor_run::*;
use super::blend_editor_table::build_table;
use super::*;
use crate::ui::dialog::{close_button, hosted};
use crate::ui::fit_row::as_icons;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::{rotary_knob_editable, segmented};

/// What is beside the table on a low page.
const LOW_SIDE_W: f32 = 190.0;

pub fn build_blend_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(e) = s.blend_editor.edit.as_deref().filter(|_| s.blend_editor.open) else {
        return el();
    };
    let facts = row_facts(s, &e.data);
    let library = |id: &str| facts.get(id).cloned();
    let width = s.dialog_w(920.0);
    let title = if e.original.is_some() {
        tr("common.editBlend")
    } else {
        tr("blends.newBlend")
    };
    let close = || close_button(s, theme, "be/x", request_close_blend_editor);
    let hint = text(tr(if e.live {
        "blends.changesPlayOnTheNode"
    } else if e.node_id.is_empty() {
        "blends.theTryKnobsShowWhich"
    } else {
        "blends.saveToHearChangesOn"
    }))
    .font(theme.ui_font(11.0, 400.0))
    .color(theme.modal_text_muted())
    .w_full()
    .wrap();

    if s.is_low_page() {
        // The table has the height, with what is tried and kept beside it.
        let table_w = width - 28.0 - LOW_SIDE_W - 10.0;
        let side = col()
            .key("be/side")
            .w_full()
            .h(0.0)
            .grow(1.0)
            .min_h(0.0)
            .gap(6.0)
            .pr(SCROLL_BAR_W)
            .scroll_with_bar(theme)
            .children(warnings(s, theme, e, &library))
            .child(try_strip(s, theme, e, &facts))
            .child(hint);
        let card = col()
            .key("blend-ed/card")
            .px(14.0)
            .pt(5.0)
            .pb(6.0)
            .gap(6.0)
            .fill(theme.modal_bg())
            .on_press(|_: &mut AppState| {})
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .label(title)
                    .child(head(s, theme, e).w(0.0).grow(1.0))
                    .child(close()),
            )
            .child(
                row()
                    .w_full()
                    .h(0.0)
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(10.0)
                    .child(
                        col()
                            .w(table_w)
                            .h_full()
                            .min_h(0.0)
                            .gap(6.0)
                            .child(build_table(s, theme, e, &facts, table_w))
                            .child(tools(s, theme, e)),
                    )
                    .child(
                        col()
                            .w(LOW_SIDE_W)
                            .h_full()
                            .min_h(0.0)
                            .gap(6.0)
                            .child(side)
                            .child(footer(s, theme, e)),
                    ),
            );
        return hosted(s, "blend-ed", 0xB3000000, card, request_close_blend_editor);
    }

    let card = col()
        .key("blend-ed/card")
        .w(width)
        .max_h(s.fit_h((s.viewport[1] - 40.0).max(440.0)))
        .scroll_with_bar(theme)
        .px(18.0)
        .py(s.dialog_pad(18.0))
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text(title).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(close()),
        )
        .child(head(s, theme, e))
        .child(build_table(s, theme, e, &facts, width - 36.0))
        .children(warnings(s, theme, e, &library))
        .child(tools(s, theme, e))
        .child(try_strip(s, theme, e, &facts))
        .child(hint)
        .child(footer(s, theme, e));

    hosted(s, "blend-ed", 0xB3000000, card, request_close_blend_editor)
}

fn head(s: &AppState, theme: &Theme, e: &BlendEdit) -> El {
    let (snap, sweep) = (e.data.snap, e.data.sweep);
    let name = row()
        .grow(1.0)
        .min_w(if s.is_low_page() { 120.0 } else { 200.0 })
        .h(30.0)
        .px(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(
            text_input(&s.blend_editor.name, theme.ui_font(13.0, 600.0))
                .key("be/name")
                .single_line()
                .label(tr("common.blendName"))
                .help(tr("common.blendName"))
                .placeholder(tr("common.blendName"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.blend_editor.name),
        );
    let mode = segmented(
        "be/mode",
        theme,
        &[tr("common.interpolate").to_string(), tr("common.snap").to_string()],
        Some(usize::from(snap)),
        28.0,
        |s, i| {
            change_blend(s, |b, _| b.snap = i == 1);
        },
    )
    .help(tr(if snap {
        "blends.playTheNearestModel"
    } else {
        "blends.crossfadeBetweenTheTwoNearest"
    }));
    let axis = segmented(
        "be/axis",
        theme,
        &[tr("common.parameters").to_string(), tr("common.sweep").to_string()],
        Some(usize::from(sweep)),
        28.0,
        |s, i| {
            change_blend(s, |b, library| b.set_sweep(i == 1, library));
        },
    )
    .help(tr(if sweep {
        "blends.placeTheModelsInList"
    } else {
        "blends.placeEachModelAtThe"
    }));
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(name)
        .child(mode)
        .child(axis)
}

fn warnings(s: &AppState, theme: &Theme, e: &BlendEdit, library: blend_edit_state::Library) -> Vec<El> {
    let warn = theme.warning();
    e.data
        .warnings(library)
        .into_iter()
        .map(|(words, splits)| {
            row()
                .w_full()
                .px(10.0)
                .py(5.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(warn, 0.10))
                .border(1.0, set_alpha(warn, 0.45))
                .child(
                    text(words)
                        .font(theme.ui_font(11.5, 400.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .children(splits.then(|| {
                    skinned_button(
                        "be/split",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("blends.splitByVoicing2")),
                        None,
                        24.0,
                        10.5,
                        false,
                        ask_split,
                    )
                }))
        })
        .collect()
}

fn tools(s: &AppState, theme: &Theme, e: &BlendEdit) -> El {
    let tool = |key: &str, icon: Option<&str>, words: &str, off: bool, press: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            icon,
            Some(words),
            None,
            28.0,
            11.0,
            off,
            press,
        )
    };
    let export = || {
        tool(
            "be/export-namz",
            Some("ui-save"),
            tr("app.exportNamz"),
            e.data.rows.is_empty(),
            export_blend_as_namz,
        )
    };
    let matching = if e.matching() {
        tr("common.matching")
    } else {
        tr("common.matchLevels")
    };
    row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .child(tool("be/add", None, tr("blends.addModels2"), false, |s| {
            if let Some(e) = s.blend_editor.edit.as_mut() {
                e.pick = Some(BlendModelPick::default());
            }
        }))
        .child(
            tool(
                "be/fill",
                None,
                tr("blends.fillFromNames"),
                e.data.sweep || e.data.rows.is_empty(),
                |s| {
                    change_blend(s, |b, library| {
                        b.fill_from_names(library);
                        b.sort();
                    });
                },
            )
            .help(tr("blends.fillEmptyValuesFromThe")),
        )
        .child(
            tool(
                "be/match",
                None,
                matching,
                e.data.rows.len() < 2 || e.matching(),
                match_levels,
            )
            .help(tr("blends.setEachModelsLevelTrim")),
        )
        .child(if s.is_low_page() { as_icons(export) } else { export() })
}

fn try_strip(
    s: &AppState,
    theme: &Theme,
    e: &BlendEdit,
    facts: &std::collections::HashMap<String, blend_edit_state::ModelFacts>,
) -> El {
    let knobs = try_params(&e.data).into_iter().map(|p| {
        let sweep = p == SWEEP_PARAM;
        let (min, max) = param_spec(&p)
            .filter(|_| !sweep)
            .map_or((0.0, 1.0), |sp| (sp.min, sp.max));
        let value = try_value(s, e, &p);
        let middle = if sweep { 0.0 } else { e.data.median(&p) };
        let shown = if sweep { value } else { shown_value(&p, value) };
        let (label, turned, typed) = (
            if sweep { tr("common.blend") } else { param_label(&p) },
            p.clone(),
            p.clone(),
        );
        rotary_knob_editable(
            s,
            &format!("be/try/{p}"),
            theme,
            40.0,
            value as f32,
            middle as f32,
            label,
            &format!("{shown:.1}"),
            format!("{shown:.2}"),
            None,
            move |s: &mut AppState, norm: f32| {
                // In steps of the shown scale, as the numbers in the table are.
                let at = min + f64::from(norm) * (max - min);
                let step = (max - min) / 100.0;
                let at = (at / step).round() * step;
                set_try(s, &turned, if sweep { at } else { stored_value(&turned, at) });
            },
            move |s: &mut AppState, v: f64| {
                let v = v.clamp(min, max);
                set_try(s, &typed, if sweep { v } else { stored_value(&typed, v) });
            },
        )
    });
    let name = |id: &str| {
        facts
            .get(id)
            .map(|m| m.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.to_string())
    };
    let line = playing_line(s, e, name);
    row()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(14.0)
        .center_y()
        .flex_wrap()
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(
            text(tr_upper("blends.try"))
                .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                .color(theme.modal_text_secondary()),
        )
        .child(row().gap(12.0).flex_wrap().children(knobs))
        .children((!line.is_empty() || !s.is_low_page()).then(|| {
            let words = text(line.as_str())
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_muted())
                .help(line.as_str());

            if s.is_low_page() {
                words.w_full().wrap()
            } else {
                words.truncate().grow(1.0).w(200.0).min_w(0.0)
            }
        }))
}

fn footer(s: &AppState, theme: &Theme, e: &BlendEdit) -> El {
    let button = |key: &str, look: ButtonLook, icon: Option<&str>, words: &str, off: bool, press: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            look,
            icon,
            Some(words),
            None,
            30.0,
            11.0,
            off,
            press,
        )
    };
    row()
        .w_full()
        .gap(8.0)
        .children((e.original.is_some() && !e.factory).then(|| {
            let delete = || {
                button(
                    "be/del",
                    ButtonLook::Danger,
                    Some("ui-trash"),
                    tr("common.delete"),
                    false,
                    delete,
                )
            };

            if s.is_low_page() { as_icons(delete) } else { delete() }
        }))
        .child(spacer())
        .child(button(
            "be/cancel",
            ButtonLook::Edged,
            None,
            tr("common.cancel"),
            false,
            request_close_blend_editor,
        ))
        .child(button(
            "be/save",
            ButtonLook::Primary,
            Some("ui-save"),
            tr("common.save"),
            s.blend_editor.name.text.trim().is_empty() || e.data.rows.is_empty(),
            save,
        ))
}

/// A trim as its field shows it: nothing for none.
pub(super) fn shown_trim(db: f64) -> String {
    if db == 0.0 { String::new() } else { short_number(db) }
}
