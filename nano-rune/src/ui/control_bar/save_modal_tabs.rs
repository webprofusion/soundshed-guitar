use super::*;

pub(super) fn build_save_preset_tab_body(
    s: &AppState,
    theme: &Theme,
    folder_section: El,
    tags_section: El,
    peak_row: El,
) -> El {
    let field = |label: &str, input: El| {
        col()
            .w_full()
            .gap(4.0)
            .child(
                text(label)
                    .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                    .color(theme.modal_text_secondary()),
            )
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(input),
            )
    };

    if s.save_preset_tab == crate::app_state::SavePresetTab::Details {
        col()
            .w_full()
            .gap(10.0)
            .child(folder_section)
            .child(field(
                tr_upper("common.presetName"),
                text_input(&s.save_preset_name, theme.ui_font(12.0, 500.0))
                    .key("sp/name-input")
                    .single_line()
                    .label(tr("common.presetName"))
                    .placeholder(tr("app.enterPresetName"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .autofocus()
                    .select_all_on_focus(true)
                    .on_layout_tx(|s: &mut AppState, _r, tx: &mut rune::Tx| {
                        if s.pending_focus_key.as_deref() == Some("sp/name-input") {
                            s.pending_focus_key = None;
                            tx.focus("sp/name-input", true);
                        } else {
                            tx.live_only();
                        }
                    })
                    .on_edit(|s: &mut AppState| &mut s.save_preset_name)
                    .on_submit(|s: &mut AppState, _tx| commit_save_preset_modal(s)),
            ))
            .child(field(
                tr_upper("common.category"),
                text_input(&s.save_preset_category, theme.ui_font(12.0, 500.0))
                    .single_line()
                    .label(tr("common.category"))
                    .placeholder(tr("common.category"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.save_preset_category)
                    .on_submit(|s: &mut AppState, _tx| commit_save_preset_modal(s)),
            ))
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(tr_upper("common.description"))
                            .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                            .color(theme.modal_text_secondary()),
                    )
                    .child(
                        el().w_full()
                            .h(64.0)
                            .padding(8.0)
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.save_preset_desc, theme.ui_font(11.5, 400.0))
                                    .label(tr("common.description"))
                                    .placeholder(tr("common.optionalDescription"), theme.modal_text_muted())
                                    .color(theme.modal_text())
                                    .w_full()
                                    .h_full()
                                    .on_edit(|s: &mut AppState| &mut s.save_preset_desc),
                            ),
                    ),
            )
            .child(tags_section)
            .child(peak_row)
    } else {
        let (val_ok, val_errs, backend_json) = s
            .client
            .ext
            .preset_validation
            .as_ref()
            .map(|(ok, errs, js)| (Some(*ok), errs.clone(), js.clone()))
            .unwrap_or((None, Vec::new(), String::new()));
        let json_preview = if !backend_json.is_empty() {
            backend_json
        } else if let Some(p) = &s.client.active_preset {
            let summary = json!({
                "id": p.id,
                "name": s.save_preset_name.text.trim(),
                "category": s.save_preset_category.text.trim(),
                "folderId": s.save_preset_folder_id,
                "tags": s.save_preset_selected_tags.iter().collect::<Vec<_>>(),
                "scenes": p.scenes.len(),
                "nodes": p.graph.nodes.len(),
            });
            serde_json::to_string_pretty(&summary).unwrap_or_default()
        } else {
            "{}".to_string()
        };
        let mut adv = col().w_full().gap(8.0).child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr("presets.presetJsonReadOnly"))
                        .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(skinned_button(
                    "sp/validate",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-check"),
                    Some(tr("common.validate")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.validate_preset(None);
                    },
                ))
                .child(skinned_button(
                    "sp/cleanup",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-refresh"),
                    Some(tr("common.cleanUp")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.cleanup_preset(None);
                    },
                ))
                .child(skinned_button(
                    "sp/measure-lvl",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-gauge"),
                    Some(if s.client.ext.preset_level.loading {
                        tr("app.measuring")
                    } else {
                        tr("app.measureLevel")
                    }),
                    None,
                    24.0,
                    10.0,
                    s.client.ext.preset_level.loading || s.client.active_preset_id.is_empty(),
                    |s| {
                        let pid = s.client.active_preset_id.clone();
                        let sid = s.client.active_scene_id.clone();
                        s.proto.measure_preset_level(&mut s.client, &pid, &sid);
                    },
                )),
        );
        let pl = &s.client.ext.preset_level;

        if !pl.error.is_empty() {
            adv = adv.child(
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(set_alpha(theme.warning(), 0.14))
                    .border(1.0, set_alpha(theme.warning(), 0.45))
                    .child(
                        text(tr_args("app.levelMeasurement", &[("error", &pl.error)]))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.warning())
                            .wrap(),
                    ),
            );
        } else if pl.integrated_lufs.is_some() || pl.peak_dbfs.is_some() {
            let lufs = pl
                .integrated_lufs
                .map(|v| tr_args("common.lufs", &[("value", &format!("{:.1}", v))]))
                .unwrap_or_else(|| "—".into());
            let pk = pl
                .peak_dbfs
                .map(|v| format!("{v:.1} dBFS"))
                .unwrap_or_else(|| "—".into());
            let rms = pl
                .rms_dbfs
                .map(|v| format!("{v:.1} dBFS"))
                .unwrap_or_else(|| "—".into());
            adv = adv.child(
                row()
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(tr("app.measuredLevel"))
                            .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                            .color(theme.modal_text_muted()),
                    )
                    .child(
                        text(tr_args(
                            "app.integratedPeakRms",
                            &[("lufs", &lufs), ("value", &pk), ("rms", &rms)],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent()),
                    ),
            );
        }

        if let Some(ok) = val_ok {
            if ok {
                adv = adv.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(set_alpha(theme.success(), 0.14))
                        .border(1.0, set_alpha(theme.success(), 0.45))
                        .child(icon_el(&s.assets, "ui-check", 11.0, theme.success()))
                        .child(
                            text(tr("presets.noIssuesFound"))
                                .font(theme.ui_font(10.5, 600.0))
                                .color(theme.success()),
                        ),
                );
            } else {
                let mut err_col = col()
                    .w_full()
                    .padding(8.0)
                    .gap(3.0)
                    .radius(6.0)
                    .fill(set_alpha(theme.error(), 0.14))
                    .border(1.0, set_alpha(theme.error(), 0.5));

                for e in &val_errs {
                    err_col = err_col.child(
                        text(format!("• {e}"))
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.error())
                            .wrap(),
                    );
                }

                adv = adv.child(err_col);
            }
        }

        if !s.client.ext.preset_cleanup_report.is_empty() {
            adv = adv.child(
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(s.client.ext.preset_cleanup_report.join(" · "))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.modal_text_secondary())
                            .wrap(),
                    ),
            );
        }

        adv.child(
            col()
                .w_full()
                .h(220.0)
                .padding(10.0)
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .scroll(ScrollSpec::default())
                .child(
                    text(json_preview)
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_secondary()),
                ),
        )
    }
}
