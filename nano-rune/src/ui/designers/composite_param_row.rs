use super::*;

/// Renders an exposed composite parameter row with inline editable id, label, min, max, default,
/// unit, taper curve, reorder up/down, and remove controls (A2-69).
pub(super) fn build_exposed_param_row(
    s: &AppState,
    theme: &Theme,
    ei: usize,
    ep_len: usize,
    ep: &CompositeExposedParam,
) -> El {
    let min_v = ep.min_value.unwrap_or(0.0);
    let max_v = ep.max_value.unwrap_or(1.0);
    let def_v = ep.default_value.unwrap_or((min_v + max_v) * 0.5);
    let cur_curve = ep.curve.clone();
    let is_editing = s.composite_editor.editing_param_idx == Some(ei);

    let ep_for_open = ep.clone();
    let header = row()
        .w_full()
        .gap(5.0)
        .center_y()
        .child(skinned_button(
            &format!("ce/ep-up/{ei}"),
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("↑"),
            Some(18.0),
            18.0,
            9.0,
            ei == 0,
            move |s| {
                if ei > 0 && ei < s.composite_editor.params.len() {
                    s.composite_editor.params.swap(ei, ei - 1);
                    s.composite_editor.editing_param_idx = None;
                }
            },
        ))
        .child(skinned_button(
            &format!("ce/ep-dn/{ei}"),
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("↓"),
            Some(18.0),
            18.0,
            9.0,
            ei + 1 >= ep_len,
            move |s| {
                if ei + 1 < s.composite_editor.params.len() {
                    s.composite_editor.params.swap(ei, ei + 1);
                    s.composite_editor.editing_param_idx = None;
                }
            },
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(format!("{} [{}]", ep.display_name, ep.param_id))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text())
                        .truncate(),
                )
                .child(
                    text(tr_args(
                        "app.rangeDef",
                        &[
                            ("min", &format!("{:.2}", min_v)),
                            ("max", &format!("{:.2}", max_v)),
                            ("defaultValue", &format!("{:.2}", def_v)),
                            (
                                "unit",
                                &(if ep.unit.is_empty() {
                                    String::new()
                                } else {
                                    format!(" {}", ep.unit)
                                }),
                            ),
                        ],
                    ))
                    .font(theme.ui_font(9.0, 400.0))
                    .color(theme.modal_text_muted()),
                ),
        )
        .child(skinned_button(
            &format!("ce/ep-edit/{ei}"),
            theme,
            &s.assets,
            if is_editing {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-edit"),
            None,
            Some(20.0),
            20.0,
            9.5,
            false,
            move |s| {
                if s.composite_editor.editing_param_idx == Some(ei) {
                    s.composite_editor.editing_param_idx = None;
                } else {
                    s.composite_editor.editing_param_idx = Some(ei);
                    s.composite_editor.ep_id_edit = TextEdit::new(&ep_for_open.param_id);
                    s.composite_editor.ep_label_edit = TextEdit::new(&ep_for_open.display_name);
                    s.composite_editor.ep_min_edit = TextEdit::new(format!("{:.2}", min_v));
                    s.composite_editor.ep_max_edit = TextEdit::new(format!("{:.2}", max_v));
                    s.composite_editor.ep_def_edit = TextEdit::new(format!("{:.2}", def_v));
                    s.composite_editor.ep_unit_edit = TextEdit::new(&ep_for_open.unit);
                }
            },
        ))
        .child(skinned_button(
            &format!("ce/ep-c/{ei}"),
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(&tr_args("app.taper", &[("curCurve", &cur_curve)])),
            None,
            20.0,
            9.0,
            false,
            move |s| {
                if let Some(p) = s.composite_editor.params.get_mut(ei) {
                    p.curve = match p.curve.as_str() {
                        "linear" => "log".to_string(),
                        "log" => "exp".to_string(),
                        _ => "linear".to_string(),
                    };
                }
            },
        ))
        .child(skinned_button(
            &format!("ce/ep-rm/{ei}"),
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-close"),
            None,
            Some(18.0),
            18.0,
            9.0,
            false,
            move |s| {
                if ei < s.composite_editor.params.len() {
                    s.composite_editor.params.remove(ei);
                    s.composite_editor.editing_param_idx = None;
                }
            },
        ));

    let mut box_el = col()
        .key(format!("ce/ep/{ei}"))
        .w_full()
        .px(8.0)
        .py(5.0)
        .gap(5.0)
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(
            1.0,
            if is_editing {
                theme.accent()
            } else {
                theme.modal_border()
            },
        )
        .child(header);

    if is_editing {
        let field = |w: f32, lbl: &'static str, te: &TextEdit, acc: fn(&mut AppState) -> &mut TextEdit| {
            col()
                .w(w)
                .gap(2.0)
                .child(
                    text(lbl)
                        .font(theme.ui_font(8.0, 700.0))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .h(22.0)
                        .px(5.0)
                        .center_y()
                        .radius(4.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(te, theme.ui_font(10.0, 500.0))
                                .single_line()
                                .label(lbl)
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(move |s: &mut AppState| &mut *acc(s)),
                        ),
                )
        };
        box_el = box_el.child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .items_end()
                .child(field(110.0, tr("library.id"), &s.composite_editor.ep_id_edit, |s| {
                    &mut s.composite_editor.ep_id_edit
                }))
                .child(field(
                    120.0,
                    tr("common.name"),
                    &s.composite_editor.ep_label_edit,
                    |s| &mut s.composite_editor.ep_label_edit,
                ))
                .child(field(58.0, tr("common.min"), &s.composite_editor.ep_min_edit, |s| {
                    &mut s.composite_editor.ep_min_edit
                }))
                .child(field(58.0, tr("common.max"), &s.composite_editor.ep_max_edit, |s| {
                    &mut s.composite_editor.ep_max_edit
                }))
                .child(field(
                    58.0,
                    tr("common.default"),
                    &s.composite_editor.ep_def_edit,
                    |s| &mut s.composite_editor.ep_def_edit,
                ))
                .child(field(
                    52.0,
                    tr("composites.unit"),
                    &s.composite_editor.ep_unit_edit,
                    |s| &mut s.composite_editor.ep_unit_edit,
                ))
                .child(skinned_button(
                    &format!("ce/ep-apply/{ei}"),
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-check"),
                    Some(tr("common.apply")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        let new_id = s.composite_editor.ep_id_edit.text.trim().to_string();
                        let new_lbl = s.composite_editor.ep_label_edit.text.trim().to_string();
                        let new_min = s.composite_editor.ep_min_edit.text.trim().parse::<f64>().ok();
                        let new_max = s.composite_editor.ep_max_edit.text.trim().parse::<f64>().ok();
                        let new_def = s.composite_editor.ep_def_edit.text.trim().parse::<f64>().ok();
                        let new_unit = s.composite_editor.ep_unit_edit.text.trim().to_string();

                        if let Some(p) = s.composite_editor.params.get_mut(ei) {
                            if !new_id.is_empty() {
                                p.param_id = new_id;
                            }

                            if !new_lbl.is_empty() {
                                p.display_name = new_lbl;
                            }

                            if let Some(v) = new_min.filter(|v| v.is_finite()) {
                                p.min_value = Some(v);
                            }

                            if let Some(v) = new_max.filter(|v| v.is_finite()) {
                                p.max_value = Some(v);
                            }

                            if let Some(v) = new_def.filter(|v| v.is_finite()) {
                                p.default_value = Some(v);
                            }

                            p.unit = new_unit;
                        }

                        s.composite_editor.editing_param_idx = None;
                    },
                )),
        );
    }

    box_el
}
