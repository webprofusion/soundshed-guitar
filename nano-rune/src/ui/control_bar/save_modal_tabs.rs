use super::*;
use crate::ui::scroll_bar::ScrollBar;

/// A field with its name over it.
pub(super) fn field(theme: &Theme, label: &str, input: El) -> El {
    col().w_full().gap(4.0).child(field_name(theme, label)).child(
        row()
            .w_full()
            .h(34.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .child(input),
    )
}

pub(super) fn field_name(theme: &Theme, label: &str) -> El {
    text(label)
        .font(theme.ui_font(12.0, 600.0))
        .color(theme.modal_text_secondary())
}

pub(super) fn description_field(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(field_name(theme, tr("common.description")))
        .child(
            el().w_full()
                .h(64.0)
                .padding(8.0)
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.save_preset_desc, theme.ui_font(12.0, 400.0))
                        .label(tr("common.description"))
                        .help(tr("common.description"))
                        .placeholder(tr("common.optionalDescription"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .w_full()
                        .h_full()
                        .on_edit(|s: &mut AppState| &mut s.save_preset_desc),
                ),
        )
}

/// The input level the preset was made for, and checks of what will be stored. For development.
pub(super) fn build_debug_tools(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .gap(12.0)
        .child(build_peak_row(s, theme))
        .child(build_checks(s, theme))
}

fn build_peak_row(s: &AppState, theme: &Theme) -> El {
    let live_peak = s
        .client
        .ext
        .raw_input_peak_hold
        .filter(|(_, t)| t.elapsed().as_secs_f64() < 10.0)
        .map(|(p, _)| p)
        .unwrap_or(s.levels().input.peak_db);
    let shown_peak = if live_peak.is_finite() {
        live_peak.max(-120.0)
    } else {
        -120.0
    };
    row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(tr_upper("presets.inputPeakLevel"))
                        .font(theme.ui_font(11.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr("presets.rawInputPeak10s"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text()),
                        )
                        .child(spacer())
                        .child(
                            text(format!("{shown_peak:.1} dBFS"))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.modal_text()),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr("presets.designedPeak"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text(
                                s.save_preset_designed_peak
                                    .map(|p| format!("{p:.1} dBFS"))
                                    .unwrap_or_else(|| "—".to_string()),
                            )
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.modal_text_secondary()),
                        ),
                ),
        )
        .child(skinned_button(
            "sp/apply-peak",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.applyCurrent")),
            None,
            24.0,
            10.0,
            false,
            move |s| {
                s.save_preset_designed_peak = Some(shown_peak);
            },
        ))
}

fn build_checks(s: &AppState, theme: &Theme) -> El {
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
            "category": s.save_preset_category.trim(),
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
                        .font(theme.ui_font(11.0, 700.0).tracking(0.6))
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
            .key("save-preset/json")
            .scroll_with_bar(theme)
            .child(
                text(json_preview)
                    .font(theme.ui_font(10.5, 400.0))
                    .color(theme.modal_text_secondary()),
            ),
    )
}
