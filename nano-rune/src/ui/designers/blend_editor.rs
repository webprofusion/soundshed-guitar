use super::*;

pub fn build_blend_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.blend_editor.open {
        return el();
    }

    let draft = &s.blend_editor.draft;
    let is_sweep = draft.axis.eq_ignore_ascii_case("sweep");

    let blend_editor_matrix::BlendEditorParts {
        cols,
        axis_row,
        inline_warns,
        voicing_groups,
        can_split_voicing,
        mapped_table,
        try_strip,
        filtered_nams,
        nam_list,
        pack_chips,
    } = blend_editor_matrix::build_blend_editor_parts(s, theme, draft, is_sweep);
    let existing_blend_id = s
        .client
        .ext
        .blends
        .iter()
        .find(|b| b.id == draft.id && !b.factory)
        .map(|b| (b.id.clone(), b.name.clone()));

    let card = col()
        .key("blend-ed/card")
        .w(s.fit_w(780.0))
        .max_h(s.fit_h((s.viewport[1] - 40.0).max(440.0)))
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(9.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(fit_row(s, "be/head", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("app.namBlendEditor"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "be/try-tog",
                    theme,
                    &s.assets,
                    if s.blend_editor.try_active {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-play"),
                    Some(tr("app.tryBlend")),
                    None,
                    24.0,
                    10.0,
                    draft.model_mappings.is_empty(),
                    |s| {
                        s.blend_editor.try_active = !s.blend_editor.try_active;
                    },
                ))
                .child(skinned_button(
                    "be/export-namz",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-save"),
                    Some(tr("app.exportNamz")),
                    None,
                    24.0,
                    10.0,
                    draft.model_mappings.is_empty(),
                    |s| {
                        export_blend_as_namz(s);
                    },
                ))
                .child(skinned_button(
                    "be/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        request_close_blend_editor(s);
                    },
                ))
        }))
        .child(fit_row(s, "be/bar", || {
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(180.0)
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.blend_editor.name, theme.ui_font(12.0, 600.0))
                                .single_line()
                                .label(tr("common.blendName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.blend_editor.name),
                        ),
                )
                .child(skinned_button(
                    "be/axis-p",
                    theme,
                    &s.assets,
                    if !is_sweep {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.parameters")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor.draft.axis = "params".to_string(),
                ))
                .child(skinned_button(
                    "be/axis-s",
                    theme,
                    &s.assets,
                    if is_sweep {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.sweep")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor.draft.axis = "sweep".to_string(),
                ))
                .child(skinned_button(
                    "be/mode-i",
                    theme,
                    &s.assets,
                    if draft.mode == "interpolate" {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.interpolate")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor.draft.mode = "interpolate".to_string(),
                ))
                .child(skinned_button(
                    "be/mode-s",
                    theme,
                    &s.assets,
                    if draft.mode == "snap" {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.snap")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor.draft.mode = "snap".to_string(),
                ))
                .child(skinned_button(
                    "be/match-lvl",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-eq-bars"),
                    Some(tr("common.matchLevels")),
                    None,
                    26.0,
                    10.0,
                    draft.model_mappings.len() < 2,
                    |s| {
                        let models: Vec<serde_json::Value> = s
                            .blend_editor
                            .draft
                            .model_mappings
                            .iter()
                            .map(|m| json!({ "modelId": m.resource_id }))
                            .collect();
                        s.proto
                            .blend_tool_action(json!({ "action": "matchLevels", "models": models }));
                    },
                ))
                .child(skinned_button(
                    "be/validate",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-check"),
                    Some(tr("common.validate")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        let mappings: Vec<serde_json::Value> = s
                            .blend_editor
                            .draft
                            .model_mappings
                            .iter()
                            .map(|m| json!({ "modelId": m.resource_id, "modelName": m.name, "values": m.parameters }))
                            .collect();
                        s.proto
                            .blend_tool_action(json!({ "action": "validate", "blend": { "mappings": mappings } }));
                    },
                ))
                .child(skinned_button(
                    "be/autofill",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-list"),
                    Some(tr("app.autoFill")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        let n = s.blend_editor.draft.model_mappings.len().max(1);

                        for (i, m) in s.blend_editor.draft.model_mappings.iter_mut().enumerate() {
                            let parsed = auto_parse_param_tokens(&m.name);

                            if !parsed.is_empty() {
                                for (k, v) in parsed {
                                    if k == "gain" {
                                        m.parameter_value = v;
                                    }

                                    if !s.blend_editor.columns.contains(&k) {
                                        s.blend_editor.columns.push(k.clone());
                                    }

                                    m.parameters.insert(k, v);
                                }
                            } else {
                                let v = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.5 };
                                m.parameter_value = v;
                                m.parameters.insert("gain".to_string(), v);
                            }
                        }
                    },
                ))
        }))
        .child(axis_row)
        .child(try_strip)
        .child(if !inline_warns.is_empty() || can_split_voicing {
            let mut wrow = row()
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(theme.warning(), 0.14))
                .border(1.0, set_alpha(theme.warning(), 0.45));
            let msg = if !inline_warns.is_empty() {
                inline_warns.join(" · ")
            } else {
                tr_args(
                    "app.detectedVoicingGroupsYouCan",
                    &[
                        ("count", &voicing_groups.len()),
                        ("vec", &(voicing_groups.keys().cloned().collect::<Vec<_>>().join(", "))),
                    ],
                )
            };
            wrow = wrow.child(
                text(msg)
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.warning())
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            );

            if can_split_voicing {
                let groups_c = voicing_groups.clone();
                let base_name = s.blend_editor.name.text.trim().to_string();
                let mode_c = draft.mode.clone();
                let axis_c = draft.axis.clone();
                wrow = wrow.child(skinned_button(
                    "be/split-voice",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("blends.splitByVoicing")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(1);
                        let mut created = 0usize;

                        for (voicing, list) in &groups_c {
                            if list.len() < 2 {
                                continue;
                            }

                            let b = BlendDefinition {
                                id: format!("blend-{ts}-{voicing}"),
                                name: format!(
                                    "{} ({})",
                                    if base_name.is_empty() {
                                        tr("common.blend")
                                    } else {
                                        base_name.as_str()
                                    },
                                    voicing
                                ),
                                mode: mode_c.clone(),
                                axis: axis_c.clone(),
                                model_mappings: list.clone(),
                                factory: false,
                                ..Default::default()
                            };
                            s.proto.save_blend_definition(&b);
                            created += 1;
                        }

                        s.client
                            .set_toast(tr_args("app.splitIntoVoicingBlendS", &[("created", &created)]));
                    },
                ));
            }

            wrow
        } else {
            el()
        })
        .child(if let Some(bt) = &s.client.ext.blend_tool_result {
            let act = bt.get("action").and_then(|v| v.as_str()).unwrap_or("");

            if act == "matchLevels" {
                let matched = bt.get("matchedCount").and_then(|v| v.as_i64()).unwrap_or(0);
                let trims = bt.get("trims").cloned().unwrap_or(serde_json::Value::Null);
                row()
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.accent_tint())
                    .child(
                        text(tr_args("app.matchedLoudnessOnModelS", &[("matched", &matched)]))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent())
                            .grow(1.0),
                    )
                    .child(skinned_button(
                        "be/apply-trims",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("app.applyTrims")),
                        None,
                        22.0,
                        9.5,
                        matched == 0,
                        move |s| {
                            if let Some(obj) = trims.as_object() {
                                for m in &mut s.blend_editor.draft.model_mappings {
                                    if let Some(t) = obj.get(&m.resource_id).and_then(|v| v.as_f64()) {
                                        m.level_trim_db = t;
                                    }
                                }
                            }

                            s.client.ext.blend_tool_result = None;
                        },
                    ))
            } else if act == "validate" {
                let errs: Vec<&str> = bt
                    .get("errors")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                    .unwrap_or_default();
                let warns: Vec<&str> = bt
                    .get("warnings")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                    .unwrap_or_default();
                let msg = if !errs.is_empty() {
                    tr_args("app.errors", &[("errs", &errs.join(" · "))])
                } else if !warns.is_empty() {
                    tr_args("app.warnings", &[("warns", &warns.join(" · "))])
                } else {
                    tr("app.blendLooksGoodNoIssues").to_string()
                };
                let col_t = if !errs.is_empty() {
                    theme.error()
                } else if !warns.is_empty() {
                    theme.warning()
                } else {
                    theme.success()
                };
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(set_alpha(col_t, 0.14))
                    .border(1.0, set_alpha(col_t, 0.45))
                    .child(text(msg).font(theme.ui_font(10.5, 600.0)).color(col_t).wrap())
            } else {
                el()
            }
        } else {
            el()
        })
        .child(
            text(tr_args("app.mappedModels", &[("count", &draft.model_mappings.len())]))
                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                .color(theme.modal_text_muted()),
        )
        .child(
            col()
                .w_full()
                .max_h(190.0)
                .scroll(ScrollSpec::default())
                .child(mapped_table),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(fit_row(s, "be/find", || {
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(160.0)
                        .h(28.0)
                        .px(8.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
                        .child(
                            text_input(&s.blend_editor.search, theme.ui_font(11.5, 400.0))
                                .single_line()
                                .label(tr("app.searchNamModelsToAdd"))
                                .placeholder(tr("app.searchNamLibraryToAdd"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.blend_editor.search),
                        ),
                )
                .child({
                    let to_add = filtered_nams.clone();
                    let ax_all = cols.first().cloned().unwrap_or_else(|| "gain".to_string());
                    skinned_button(
                        "be/add-all",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-plus"),
                        Some(&tr_args("app.selectAll", &[("count", &to_add.len())])),
                        None,
                        26.0,
                        9.5,
                        to_add.is_empty(),
                        move |s| {
                            let base_n = s.blend_editor.draft.model_mappings.len();

                            for (i, (rid, rname)) in to_add.iter().enumerate() {
                                if s.blend_editor
                                    .draft
                                    .model_mappings
                                    .iter()
                                    .any(|m| &m.resource_id == rid)
                                {
                                    continue;
                                }

                                let parsed = auto_parse_param_tokens(rname);
                                let mut params = std::collections::BTreeMap::new();
                                let mut pval = ((base_n + i) as f64 * 0.2).clamp(0.0, 1.0);

                                for (k, v) in parsed {
                                    if k == "gain" {
                                        pval = v;
                                    }

                                    if !s.blend_editor.columns.contains(&k) {
                                        s.blend_editor.columns.push(k.clone());
                                    }

                                    params.insert(k, v);
                                }

                                if params.is_empty() {
                                    params.insert(ax_all.clone(), pval);
                                }

                                s.blend_editor.draft.model_mappings.push(BlendModelMapping {
                                    resource_id: rid.clone(),
                                    name: rname.clone(),
                                    parameter_id: ax_all.clone(),
                                    parameter_value: pval,
                                    parameters: params,
                                    level_trim_db: 0.0,
                                });
                            }
                        },
                    )
                })
                .child(if s.client.ext.feature_enabled("tone3000") {
                    skinned_button(
                        "be/t3k",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-search"),
                        Some("Tone3000…"),
                        None,
                        26.0,
                        9.5,
                        false,
                        |s| {
                            s.blend_editor.open = false;
                            s.page = Page::Tones;
                            s.tones_tab = crate::app_state::TonesTab::Tone3000;
                        },
                    )
                } else {
                    el()
                })
        }))
        .child(pack_chips)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(90.0)
                .scroll(ScrollSpec::default())
                .child(nam_list),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(if let Some((del_id, del_name)) = existing_blend_id {
                    skinned_button(
                        "be/del",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.deleteBlend")),
                        None,
                        28.0,
                        10.5,
                        false,
                        move |s| {
                            s.blend_editor.open = false;
                            s.ask_confirm(
                                tr("app.deleteNamBlend"),
                                tr_args("app.deleteFromYourNamBlends", &[("delName", &del_name)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteBlend(del_id.clone()),
                            );
                        },
                    )
                } else {
                    el()
                })
                .child(spacer())
                .child(skinned_button(
                    "be/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        request_close_blend_editor(s);
                    },
                ))
                .child(skinned_button(
                    "be/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("app.saveBlend")),
                    None,
                    28.0,
                    11.0,
                    s.blend_editor.name.text.trim().is_empty() || draft.model_mappings.is_empty(),
                    |s| {
                        let mut b = s.blend_editor.draft.clone();
                        b.name = s.blend_editor.name.text.trim().to_string();

                        if b.id.is_empty() {
                            b.id = format!(
                                "blend-{}",
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(1)
                            );
                        }

                        s.proto.save_blend_definition(&b);
                        s.blend_editor.open = false;
                        s.client.set_toast(tr_args("app.savedNamBlend", &[("name", &b.name)]));
                    },
                )),
        );

    el().key("blend-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| request_close_blend_editor(s))
        .child(card)
}

// ── 2. Composite Effect Editor Modal ───────────────────────────────────────────
