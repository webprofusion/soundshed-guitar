use super::*;

pub(super) struct BlendEditorParts {
    pub(super) cols: Vec<String>,
    pub(super) axis_row: El,
    pub(super) inline_warns: Vec<String>,
    pub(super) voicing_groups: std::collections::BTreeMap<String, Vec<BlendModelMapping>>,
    pub(super) can_split_voicing: bool,
    pub(super) mapped_table: El,
    pub(super) try_strip: El,
    pub(super) filtered_nams: Vec<(String, String)>,
    pub(super) nam_list: El,
    pub(super) pack_chips: El,
}

pub(super) fn build_blend_editor_parts(
    s: &AppState,
    theme: &Theme,
    draft: &BlendDefinition,
    is_sweep: bool,
) -> BlendEditorParts {
    // Columns active in the multi-column matrix table
    let mut cols: Vec<String> = if is_sweep {
        vec!["blend".to_string()]
    } else {
        let mut c = s.blend_editor.columns.clone();

        for m in &draft.model_mappings {
            for k in m.parameters.keys() {
                if !c.contains(k) {
                    c.push(k.clone());
                }
            }
        }

        if c.is_empty() {
            c.push("gain".to_string());
        }

        c
    };

    if cols.len() > 6 {
        cols.truncate(6);
    }

    let mut axis_row = row().w_full().gap(4.0).center_y().flex_wrap().child(
        text(if is_sweep {
            tr("app.sweepOrder")
        } else {
            tr("app.columns")
        })
        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
        .color(theme.modal_text_muted()),
    );

    if !is_sweep {
        for spec in ui_shared::BLEND_PARAM_SPECS {
            let ax = spec.id.to_string();
            let on = cols.contains(&ax);
            let cols_snap = cols.clone();
            axis_row = axis_row.child(skinned_button(
                &format!("be/ax/{ax}"),
                theme,
                &s.assets,
                if on { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(&if on {
                    format!("{} ×", spec.label)
                } else {
                    format!("+ {}", spec.label)
                }),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    if on {
                        if cols_snap.len() > 1 {
                            s.blend_editor.columns = cols_snap.iter().filter(|x| *x != &ax).cloned().collect();

                            for mm in &mut s.blend_editor.draft.model_mappings {
                                mm.parameters.remove(&ax);
                            }
                        }
                    } else {
                        if !s.blend_editor.columns.contains(&ax) {
                            s.blend_editor.columns.push(ax.clone());
                        }

                        for mm in &mut s.blend_editor.draft.model_mappings {
                            mm.parameters.entry(ax.clone()).or_insert(0.5);
                        }
                    }
                },
            ));
        }
    } else {
        axis_row = axis_row.child(
            text(tr("app.modelsAreInterpolatedInTop"))
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap(),
        );
    }

    // Inline live warnings + Split by voicing detection
    let mut inline_warns: Vec<String> = Vec::new();

    if draft.model_mappings.len() < 2 {
        inline_warns.push(tr("app.addAtLeast2Models").to_string());
    }

    if !is_sweep && draft.model_mappings.len() >= 2 {
        let mut seen_coords: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut dup_found = false;

        for m in &draft.model_mappings {
            let key: String = cols
                .iter()
                .map(|c| format!("{:.2}", m.parameters.get(c).copied().unwrap_or(m.parameter_value)))
                .collect::<Vec<_>>()
                .join("|");

            if !seen_coords.insert(key) {
                dup_found = true;
            }
        }

        if dup_found {
            inline_warns.push(tr("app.twoOrMoreModelsShare").to_string());
        }
    }

    let voicing_groups = detect_voicing_groups(&draft.model_mappings);
    let can_split_voicing = voicing_groups.len() >= 2 && voicing_groups.values().filter(|v| v.len() >= 2).count() >= 1;

    // Matrix header + per-model rows
    let mapping_len = draft.model_mappings.len();
    let mut header_r = row().w_full().px(8.0).py(3.0).gap(6.0).center_y().child(
        text(tr_upper("common.model"))
            .font(theme.ui_font(8.5, 700.0))
            .color(theme.modal_text_muted())
            .grow(1.0),
    );

    for c_key in &cols {
        header_r = header_r.child(
            text(c_key.to_uppercase())
                .font(theme.ui_font(8.5, 700.0))
                .color(theme.accent())
                .w(78.0),
        );
    }

    header_r = header_r
        .child(
            text(tr("app.trimDb"))
                .font(theme.ui_font(8.5, 700.0))
                .color(theme.modal_text_muted())
                .w(86.0),
        )
        .child(el().w(24.0));

    // Its columns keep their widths, so where they don't all fit the table scrolls sideways.
    let table_w = 320.0 + cols.len() as f32 * 84.0;
    let mut mapped_col = col().w_full().gap(4.0).child(header_r);

    for (idx, m) in draft.model_mappings.iter().enumerate() {
        let trim_v = m.level_trim_db;
        let mut r_el = row()
            .key(format!("be/m/{idx}"))
            .w_full()
            .px(8.0)
            .py(5.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(skinned_button(
                &format!("be/up/{idx}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some("↑"),
                Some(18.0),
                20.0,
                9.0,
                idx == 0,
                move |s| {
                    if idx > 0 && idx < s.blend_editor.draft.model_mappings.len() {
                        s.blend_editor.draft.model_mappings.swap(idx, idx - 1);
                    }
                },
            ))
            .child(skinned_button(
                &format!("be/dn/{idx}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some("↓"),
                Some(18.0),
                20.0,
                9.0,
                idx + 1 >= mapping_len,
                move |s| {
                    if idx + 1 < s.blend_editor.draft.model_mappings.len() {
                        s.blend_editor.draft.model_mappings.swap(idx, idx + 1);
                    }
                },
            ))
            .child(
                text(m.name.as_str())
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.modal_text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );

        for c_key in &cols {
            let v = if is_sweep {
                if mapping_len > 1 {
                    idx as f64 / (mapping_len - 1) as f64
                } else {
                    0.5
                }
            } else {
                m.parameters
                    .get(c_key)
                    .copied()
                    .unwrap_or(if c_key == "gain" { m.parameter_value } else { 0.5 })
            };
            let ck_d = c_key.clone();
            let ck_u = c_key.clone();
            r_el = r_el.child(row().w(78.0).gap(2.0).center_y().child(if is_sweep {
                text(format!("{:.1}", v * 10.0))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.accent())
            } else {
                row()
                    .gap(2.0)
                    .center_y()
                    .child(skinned_button(
                        &format!("be/v-/{idx}/{c_key}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("-"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor.draft.model_mappings.get_mut(idx) {
                                let cur = mm.parameters.get(&ck_d).copied().unwrap_or(mm.parameter_value);
                                let nv = ((cur - 0.05).clamp(0.0, 1.0) * 100.0).round() / 100.0;

                                if ck_d == "gain" {
                                    mm.parameter_value = nv;
                                }

                                mm.parameters.insert(ck_d.clone(), nv);
                            }
                        },
                    ))
                    .child(
                        text(format!("{:.1}", v * 10.0))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.accent())
                            .w(26.0),
                    )
                    .child(skinned_button(
                        &format!("be/v+/{idx}/{c_key}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("+"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor.draft.model_mappings.get_mut(idx) {
                                let cur = mm.parameters.get(&ck_u).copied().unwrap_or(mm.parameter_value);
                                let nv = ((cur + 0.05).clamp(0.0, 1.0) * 100.0).round() / 100.0;

                                if ck_u == "gain" {
                                    mm.parameter_value = nv;
                                }

                                mm.parameters.insert(ck_u.clone(), nv);
                            }
                        },
                    ))
            }));
        }

        r_el = r_el
            .child(
                row()
                    .w(86.0)
                    .gap(2.0)
                    .center_y()
                    .child(skinned_button(
                        &format!("be/t-/{idx}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("-"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor.draft.model_mappings.get_mut(idx) {
                                mm.level_trim_db = (mm.level_trim_db - 0.5).clamp(-24.0, 24.0);
                            }
                        },
                    ))
                    .child(
                        text(format!("{trim_v:+.1}"))
                            .font(theme.ui_font(9.5, 500.0))
                            .color(theme.modal_text_secondary())
                            .w(36.0),
                    )
                    .child(skinned_button(
                        &format!("be/t+/{idx}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("+"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor.draft.model_mappings.get_mut(idx) {
                                mm.level_trim_db = (mm.level_trim_db + 0.5).clamp(-24.0, 24.0);
                            }
                        },
                    )),
            )
            .child(skinned_button(
                &format!("be/rm/{idx}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(20.0),
                20.0,
                10.0,
                false,
                move |s| {
                    if idx < s.blend_editor.draft.model_mappings.len() {
                        s.blend_editor.draft.model_mappings.remove(idx);
                    }
                },
            ));
        mapped_col = mapped_col.child(r_el);
    }

    if draft.model_mappings.is_empty() {
        mapped_col = mapped_col.child(
            text(tr("app.noModelsAddedYetPick"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap(),
        );
    }

    let table_scrolls = !draft.model_mappings.is_empty() && table_w > s.fit_w(780.0) - 36.0;
    let mapped_table = if table_scrolls {
        row()
            .key("be/table")
            .w_full()
            .min_w(0.0)
            .scroll_x()
            .child(mapped_col.w(table_w))
    } else {
        mapped_col
    };

    // Live Try Audition Strip (preview blend weights & send live node params if active node uses this blend)
    let try_strip = if s.blend_editor.try_active && !draft.model_mappings.is_empty() {
        let mut sliders = row().w_full().gap(10.0).flex_wrap().center_y();

        for c_key in &cols {
            let tv = s.blend_editor.try_values.get(c_key).copied().unwrap_or(0.5);
            let ck = c_key.clone();
            sliders = sliders.child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(format!("{}: {:.1}", c_key.to_uppercase(), tv * 10.0))
                            .font(theme.ui_font(9.5, 700.0))
                            .color(theme.accent()),
                    )
                    .child(h_slider(
                        &format!("be/try/{c_key}"),
                        theme,
                        110.0,
                        tv.clamp(0.0, 1.0) as f32,
                        0.5,
                        move |s, n| {
                            s.blend_editor.try_values.insert(ck.clone(), n as f64);

                            if let Some(p) = &s.client.active_preset
                                && let Some(node) =
                                    p.graph.nodes.iter().find(|nd| {
                                        nd.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_AMP_NAM_BLEND)
                                    })
                            {
                                let nid = node.id.clone();
                                s.proto.set_node_param(&mut s.client, &nid, &ck, n as f64);
                            }
                        },
                    )),
            );
        }

        // Compute blend weights using the shared engine/WebView `select_blend_mix` algorithm.
        let mut target_map = std::collections::BTreeMap::new();

        if !is_sweep {
            for c in &cols {
                target_map.insert(c.clone(), s.blend_editor.try_values.get(c).copied().unwrap_or(0.5));
            }
        }

        let blend_pos = s.blend_editor.try_values.get("blend").copied().unwrap_or(0.5);
        let picked =
            crate::blend_mix::select_blend_mix(&draft.model_mappings, &target_map, blend_pos, draft.mode == "snap");
        let top_mix: String = picked
            .iter()
            .filter_map(|&(idx, w)| {
                draft
                    .model_mappings
                    .get(idx)
                    .map(|m| format!("{}: {:.0}%", m.name, w * 100.0))
            })
            .collect::<Vec<_>>()
            .join("  ·  ");
        col()
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(6.0)
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, set_alpha(theme.accent(), 0.45))
            .child(sliders)
            .child(
                text(tr_args("app.activeMix", &[("topMix", &top_mix)]))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(theme.modal_text_secondary())
                    .truncate(),
            )
    } else {
        el()
    };

    // Pack filter options + searchable NAM library list
    let q = s.blend_editor.search.text.trim().to_lowercase();
    let pack_filter = s.blend_editor.pack_filter.clone();
    let mut packs: Vec<String> = Vec::new();
    let mut filtered_nams: Vec<(String, String)> = Vec::new();
    let mut nam_list = col().w_full().gap(3.0);

    if let Some(nams) = s.client.resources.get("nam") {
        for r in nams {
            let folder = if !r.pack_title.trim().is_empty() {
                r.pack_title.trim().to_string()
            } else {
                std::path::Path::new(&r.file_path)
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string()
            };

            if !folder.is_empty() && !packs.contains(&folder) {
                packs.push(folder.clone());
            }

            if !pack_filter.is_empty() && !folder.eq_ignore_ascii_case(&pack_filter) {
                continue;
            }

            if !q.is_empty()
                && !r.name.to_lowercase().contains(&q)
                && !r.gear.to_lowercase().contains(&q)
                && !folder.to_lowercase().contains(&q)
            {
                continue;
            }

            let already = draft.model_mappings.iter().any(|m| m.resource_id == r.id);

            if !already {
                filtered_nams.push((r.id.clone(), r.name.clone()));
            }

            let rid = r.id.clone();
            let rname = r.name.clone();
            let ax_add = cols.first().cloned().unwrap_or_else(|| "gain".to_string());
            nam_list = nam_list.child(
                row()
                    .key(format!("be/add/{}", r.id))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .child(
                        text(r.name.as_str())
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(if !folder.is_empty() {
                        text(folder)
                            .font(theme.ui_font(9.0, 400.0))
                            .color(theme.modal_text_muted())
                    } else {
                        el()
                    })
                    .child(skinned_button(
                        &format!("be/addb/{}", r.id),
                        theme,
                        &s.assets,
                        if already { ButtonLook::Active } else { ButtonLook::Edged },
                        Some("ui-plus"),
                        Some(if already { tr("app.added") } else { tr("common.add") }),
                        None,
                        22.0,
                        9.5,
                        already,
                        move |s| {
                            let parsed = auto_parse_param_tokens(&rname);
                            let mut params = std::collections::BTreeMap::new();
                            let mut pval = (s.blend_editor.draft.model_mappings.len() as f64 * 0.25).clamp(0.0, 1.0);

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
                                params.insert(ax_add.clone(), pval);
                            }

                            s.blend_editor.draft.model_mappings.push(BlendModelMapping {
                                resource_id: rid.clone(),
                                name: rname.clone(),
                                parameter_id: ax_add.clone(),
                                parameter_value: pval,
                                parameters: params,
                                level_trim_db: 0.0,
                            });
                        },
                    )),
            );
        }
    }

    packs.sort();
    let mut pack_chips = row().w_full().gap(4.0).flex_wrap().center_y();

    if !packs.is_empty() {
        pack_chips = pack_chips.child(skinned_button(
            "be/pk/all",
            theme,
            &s.assets,
            if pack_filter.is_empty() {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(tr("common.allFolders")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                s.blend_editor.pack_filter.clear();
            },
        ));

        for pk in packs.iter().take(8) {
            let p_c = pk.clone();
            let active = pack_filter.eq_ignore_ascii_case(pk);
            pack_chips = pack_chips.child(skinned_button(
                &format!("be/pk/{pk}"),
                theme,
                &s.assets,
                if active { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(pk.as_str()),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    s.blend_editor.pack_filter = p_c.clone();
                },
            ));
        }
    }

    BlendEditorParts {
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
    }
}
