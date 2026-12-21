use super::*;

pub fn build_composite_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.composite_editor.open {
        return el();
    }

    let cats = [
        "channel",
        "amp",
        "drive",
        "eq",
        "modulation",
        "delay",
        "reverb",
        "dynamics",
        "utility",
    ];
    let mut cat_row = row().w_full().gap(4.0).flex_wrap();

    for c in cats {
        let active = s.composite_editor.category == c;
        cat_row = cat_row.child(skinned_button(
            &format!("ce/cat/{c}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(c),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.composite_editor.category = c.to_string();
            },
        ));
    }

    // Duplicate ID validation
    let mut dup_err: Option<String> = None;
    let mut seen_pids = std::collections::HashSet::new();

    for ep in &s.composite_editor.params {
        let id = ep.param_id.trim().to_lowercase();

        if id.is_empty() || !seen_pids.insert(id.clone()) {
            dup_err = Some(tr_args(
                "app.duplicateOrEmptyExposedParameter",
                &[("paramId", &ep.param_id)],
            ));
            break;
        }
    }

    if dup_err.is_none() {
        let mut seen_rids = std::collections::HashSet::new();

        for er in &s.composite_editor.resources {
            let id = er.resource_id.trim().to_lowercase();

            if id.is_empty() || !seen_rids.insert(id.clone()) {
                dup_err = Some(tr_args(
                    "app.duplicateOrEmptyExposedResource",
                    &[("resourceId", &er.resource_id)],
                ));
                break;
            }
        }
    }

    // Available chain parameters & resources to expose (including optional advanced params + IR Cab slot B)
    let mut params_list = col().w_full().gap(4.0);
    let mut res_list = col().w_full().gap(4.0);

    if let Some(p) = &s.client.active_preset {
        for node in &p.graph.nodes {
            if node.node_type == "input"
                || node.node_type == "output"
                || node.node_type == "splitter"
                || node.node_type == "mixer"
            {
                continue;
            }

            let dname = s.client.node_display_name(node);

            if let Some(info) = s.client.find_effect_type(&node.node_type) {
                for pr in &info.parameters {
                    if pr.advanced && !s.composite_editor.show_advanced {
                        continue;
                    }

                    let exposed = s
                        .composite_editor
                        .params
                        .iter()
                        .any(|ep| ep.node_id == node.id && ep.node_param_key == pr.key);
                    let nid = node.id.clone();
                    let pk = pr.key.clone();
                    let label = format!("{dname}: {}", pr.name);
                    let min_v = pr.min_value;
                    let max_v = pr.max_value;
                    let def_v = pr.default_value;
                    let unit = pr.unit.clone();
                    let curve = if pr.log_taper { "log" } else { "linear" }.to_string();
                    params_list = params_list.child(
                        row()
                            .key(format!("ce/p/{}/{}", node.id, pr.key))
                            .w_full()
                            .px(8.0)
                            .py(4.0)
                            .gap(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(if exposed { theme.accent_tint() } else { theme.input() })
                            .child(
                                text(if pr.advanced {
                                    tr_args("app.adv", &[("label", &label)])
                                } else {
                                    label.clone()
                                })
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                            )
                            .child(skinned_button(
                                &format!("ce/ptog/{}/{}", node.id, pr.key),
                                theme,
                                &s.assets,
                                if exposed { ButtonLook::Active } else { ButtonLook::Edged },
                                None,
                                Some(if exposed { tr("app.exposed") } else { tr("app.expose") }),
                                None,
                                22.0,
                                9.5,
                                false,
                                move |s| {
                                    if let Some(pos) = s
                                        .composite_editor
                                        .params
                                        .iter()
                                        .position(|ep| ep.node_id == nid && ep.node_param_key == pk)
                                    {
                                        s.composite_editor.params.remove(pos);

                                        if s.composite_editor.selected_param == Some(pos) {
                                            s.composite_editor.selected_param = None;
                                        }
                                    } else {
                                        s.composite_editor.params.push(CompositeExposedParam {
                                            param_id: format!("{}_{}", nid, pk),
                                            display_name: label.clone(),
                                            node_id: nid.clone(),
                                            node_param_key: pk.clone(),
                                            min_value: Some(min_v),
                                            max_value: Some(max_v),
                                            default_value: Some(def_v),
                                            unit: unit.clone(),
                                            curve: curve.clone(),
                                        });
                                        s.composite_editor.selected_param = Some(s.composite_editor.params.len() - 1);
                                    }
                                },
                            )),
                    );
                }

                if info.requires_resource || !info.resource_type.is_empty() {
                    let rtype = if info.resource_type.is_empty() {
                        "nam".to_string()
                    } else {
                        info.resource_type.clone()
                    };
                    let slot_count: i32 = if node.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB) {
                        2
                    } else {
                        1
                    };

                    for slot_i in 0..slot_count {
                        let exposed = s
                            .composite_editor
                            .resources
                            .iter()
                            .any(|er| er.node_id == node.id && er.resource_index == slot_i);
                        let nid = node.id.clone();
                        let rt_c = rtype.clone();
                        let slot_lbl = if slot_count > 1 {
                            tr_args(
                                "app.slot",
                                &[
                                    ("dname", &dname),
                                    ("rtype", &rtype.to_uppercase()),
                                    ("slot", &(if slot_i == 0 { "A" } else { "B" })),
                                ],
                            )
                        } else {
                            format!("{dname} ({})", rtype.to_uppercase())
                        };
                        res_list = res_list.child(
                            row()
                                .key(format!("ce/r/{}/{slot_i}", node.id))
                                .w_full()
                                .px(8.0)
                                .py(4.0)
                                .gap(8.0)
                                .center_y()
                                .radius(5.0)
                                .fill(if exposed { theme.accent_tint() } else { theme.input() })
                                .child(
                                    text(slot_lbl.clone())
                                        .font(theme.ui_font(11.0, 500.0))
                                        .color(theme.modal_text())
                                        .truncate()
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(skinned_button(
                                    &format!("ce/rtog/{}/{slot_i}", node.id),
                                    theme,
                                    &s.assets,
                                    if exposed { ButtonLook::Active } else { ButtonLook::Edged },
                                    None,
                                    Some(if exposed { tr("app.exposed") } else { tr("app.expose") }),
                                    None,
                                    22.0,
                                    9.5,
                                    false,
                                    move |s| {
                                        if let Some(pos) = s
                                            .composite_editor
                                            .resources
                                            .iter()
                                            .position(|er| er.node_id == nid && er.resource_index == slot_i)
                                        {
                                            s.composite_editor.resources.remove(pos);

                                            if s.composite_editor.selected_res == Some(pos) {
                                                s.composite_editor.selected_res = None;
                                            }
                                        } else {
                                            s.composite_editor.resources.push(CompositeExposedResource {
                                                resource_id: if slot_i == 0 {
                                                    format!("res_{nid}")
                                                } else {
                                                    format!("res_{nid}_b")
                                                },
                                                display_name: slot_lbl.clone(),
                                                node_id: nid.clone(),
                                                resource_type: rt_c.clone(),
                                                resource_index: slot_i,
                                                allow_browse_file: true,
                                            });
                                            s.composite_editor.selected_res =
                                                Some(s.composite_editor.resources.len() - 1);
                                        }
                                    },
                                )),
                        );
                    }
                }
            }
        }
    }

    // Exposed parameters editor (reorder, taper curve, range, allowBrowseFile)
    let ep_len = s.composite_editor.params.len();
    let mut exposed_editor = col().w_full().gap(4.0);

    for (ei, ep) in s.composite_editor.params.iter().enumerate() {
        let min_v = ep.min_value.unwrap_or(0.0);
        let max_v = ep.max_value.unwrap_or(1.0);
        let def_v = ep.default_value.unwrap_or((min_v + max_v) * 0.5);
        let cur_curve = ep.curve.clone();
        exposed_editor = exposed_editor.child(
            row()
                .key(format!("ce/ep/{ei}"))
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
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
                        }
                    },
                )),
        );
    }

    for (ri, er) in s.composite_editor.resources.iter().enumerate() {
        let browse = er.allow_browse_file;
        exposed_editor = exposed_editor.child(
            row()
                .key(format!("ce/er/{ri}"))
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    text(tr_args(
                        "app.slot2",
                        &[
                            ("name", &er.display_name),
                            ("resourceId", &er.resource_id),
                            ("resourceIndex", &er.resource_index),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent())
                    .grow(1.0)
                    .truncate(),
                )
                .child(skinned_button(
                    &format!("ce/er-br/{ri}"),
                    theme,
                    &s.assets,
                    if browse { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some(if browse {
                        tr("app.browseOn")
                    } else {
                        tr("app.browseOff")
                    }),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        if let Some(r) = s.composite_editor.resources.get_mut(ri) {
                            r.allow_browse_file = !r.allow_browse_file;
                        }
                    },
                ))
                .child(skinned_button(
                    &format!("ce/er-rm/{ri}"),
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
                        if ri < s.composite_editor.resources.len() {
                            s.composite_editor.resources.remove(ri);
                        }
                    },
                )),
        );
    }

    let parse_tags = |raw: &str| -> Vec<String> {
        raw.split(',')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect()
    };

    let card = col()
        .key("comp-ed/card")
        .w(s.fit_w(680.0))
        .max_h(s.fit_h((s.viewport[1] - 40.0).max(440.0)))
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(9.0)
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
                .child(
                    text(tr("app.compositeEffectEditor"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    if !s.composite_editor.id.is_empty() && s.client.ext.feature_enabled("effectLayouts") {
                        let cid = format!("composite:{}", s.composite_editor.id);
                        let cname = tr_args("common.layout2", &[("name", &s.composite_editor.name.text.trim())]);
                        skinned_button(
                            "ce/design-layout",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-theme"),
                            Some(tr("app.designLayout")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                s.composite_editor.open = false;
                                open_layout_designer_for(s, &cid, "", "", &cname);
                            },
                        )
                    } else {
                        el()
                    },
                )
                .child(skinned_button(
                    "ce/x",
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
                        request_close_composite_editor(s);
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .grow(1.5)
                        .min_w(0.0)
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor.name, theme.ui_font(12.0, 600.0))
                                .single_line()
                                .label(tr("app.compositeEffectName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor.name),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor.author, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.author"))
                                .placeholder(tr("app.author"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor.author),
                        ),
                ),
        )
        .child(cat_row)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .grow(1.5)
                        .min_w(0.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor.desc, theme.ui_font(11.5, 400.0))
                                .single_line()
                                .label(tr("common.description"))
                                .placeholder(tr("app.describeThisCompositeEffect"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor.desc),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor.tags, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.commaSeparatedTags"))
                                .placeholder(tr("common.commaSeparatedTags"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor.tags),
                        ),
                ),
        )
        .child(if let Some(err) = &dup_err {
            el().w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, set_alpha(theme.error(), 0.5))
                .child(text(err.as_str()).font(theme.ui_font(10.5, 600.0)).color(theme.error()))
        } else {
            el()
        })
        .child(fit_row(s, "ce/exposed", || {
            row()
                .center_y()
                .child(
                    text(tr_args(
                        "app.exposedParamsResources",
                        &[
                            ("count", &s.composite_editor.params.len()),
                            ("total", &s.composite_editor.resources.len()),
                        ],
                    ))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ce/adv-tog",
                    theme,
                    &s.assets,
                    if s.composite_editor.show_advanced {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Tool
                    },
                    None,
                    Some(tr("app.showAdvancedParams")),
                    None,
                    20.0,
                    9.0,
                    false,
                    |s| {
                        s.composite_editor.show_advanced = !s.composite_editor.show_advanced;
                    },
                ))
        }))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(160.0)
                .gap(6.0)
                .scroll(ScrollSpec::default())
                .child(exposed_editor)
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(params_list)
                .child(res_list),
        )
        .child(fit_row(s, "ce/foot", || {
            row()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "ce/cancel-edit",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        request_close_composite_editor(s);
                    },
                ))
                .child(skinned_button(
                    "ce/save-new",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    icon_or_narrow("ui-save", "ui-copy"),
                    Some(tr("app.saveAsNew")),
                    None,
                    28.0,
                    11.0,
                    s.composite_editor.name.text.trim().is_empty() || dup_err.is_some(),
                    move |s| {
                        let name = s.composite_editor.name.text.trim().to_string();
                        let cat = s.composite_editor.category.clone();
                        let desc = s.composite_editor.desc.text.trim().to_string();
                        let tags = parse_tags(&s.composite_editor.tags.text);
                        s.proto.save_active_as_composite(
                            true,
                            "",
                            &name,
                            &cat,
                            &desc,
                            &tags,
                            &s.composite_editor.params,
                            &s.composite_editor.resources,
                        );
                        s.composite_editor.open = false;
                    },
                ))
                .child(skinned_button(
                    "ce/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveComposite")),
                    None,
                    28.0,
                    11.0,
                    s.composite_editor.name.text.trim().is_empty() || dup_err.is_some(),
                    move |s| {
                        let id = s.composite_editor.id.clone();
                        let name = s.composite_editor.name.text.trim().to_string();
                        let cat = s.composite_editor.category.clone();
                        let desc = s.composite_editor.desc.text.trim().to_string();
                        let tags = parse_tags(&s.composite_editor.tags.text);
                        s.proto.save_active_as_composite(
                            id.is_empty(),
                            &id,
                            &name,
                            &cat,
                            &desc,
                            &tags,
                            &s.composite_editor.params,
                            &s.composite_editor.resources,
                        );
                        s.composite_editor.open = false;
                    },
                ))
        }));

    el().key("comp-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| request_close_composite_editor(s))
        .child(card)
}

// ── 3. Custom Effect Layout Designer Modal ─────────────────────────────────────
