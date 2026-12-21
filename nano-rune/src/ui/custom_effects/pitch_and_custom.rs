use super::*;

pub(super) fn build_pitch_shift_range_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let min_st = node.param("minSemitones", -12.0).round().clamp(-12.0, 11.0);
    let max_st = node.param("maxSemitones", 12.0).round().clamp(min_st + 1.0, 12.0);
    let snap = node.param("stepMode", 1.0) >= 0.5;
    let cur_st = node.param("semitones", 0.0).clamp(min_st, max_st);
    let span = (max_st - min_st).max(1.0);
    let norm = ((cur_st - min_st) / span) as f32;

    let nid_k = node.id.clone();
    let nid_kt = node.id.clone();
    let nid_snap = node.id.clone();
    let nid_min_d = node.id.clone();
    let nid_min_u = node.id.clone();
    let nid_max_d = node.id.clone();
    let nid_max_u = node.id.clone();

    let mut card = row()
        .w_full()
        .padding(12.0)
        .gap(14.0)
        .center_y()
        .flex_wrap()
        .child(with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("ps/shift/{}", node.id),
                theme,
                54.0,
                norm,
                ((0.0 - min_st) / span).clamp(0.0, 1.0) as f32,
                tr("customEffects.semitones"),
                &if snap {
                    format!("{:+.0} st", cur_st.round())
                } else {
                    format!("{:+.2} st", cur_st)
                },
                if snap {
                    format!("{:.0}", cur_st.round())
                } else {
                    format!("{cur_st:.2}")
                },
                None,
                move |s, n| {
                    let raw = min_st + (n as f64) * span;
                    let v = if snap {
                        raw.round()
                    } else {
                        (raw * 100.0).round() / 100.0
                    };
                    s.proto
                        .set_node_param(&mut s.client, &nid_k, "semitones", v.clamp(min_st, max_st));
                },
                move |s, typed| {
                    let v = if snap {
                        typed.round()
                    } else {
                        (typed * 100.0).round() / 100.0
                    };
                    s.proto
                        .set_node_param(&mut s.client, &nid_kt, "semitones", v.clamp(min_st, max_st));
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, "semitones"),
            tr("customEffects.pitchShiftSemitones").to_string(),
        ))
        .child(
            col()
                .gap(6.0)
                .child(
                    text(tr("customEffects.rangeQuantise"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr_args("customEffects.min", &[("minSt", &format!("{:+.0}", min_st))]))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text()),
                        )
                        .child(skinned_button(
                            "ps/min-",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("-"),
                            Some(22.0),
                            22.0,
                            11.0,
                            min_st <= -12.0,
                            move |s| {
                                let nv = (min_st - 1.0).clamp(-12.0, 11.0);
                                s.proto.set_node_param(&mut s.client, &nid_min_d, "minSemitones", nv);
                            },
                        ))
                        .child(skinned_button(
                            "ps/min+",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("+"),
                            Some(22.0),
                            22.0,
                            11.0,
                            min_st >= 11.0,
                            move |s| {
                                let nv = (min_st + 1.0).clamp(-12.0, 11.0);
                                s.proto.set_node_param(&mut s.client, &nid_min_u, "minSemitones", nv);

                                if max_st <= nv {
                                    s.proto.set_node_param(
                                        &mut s.client,
                                        &nid_min_u,
                                        "maxSemitones",
                                        (nv + 1.0).min(12.0),
                                    );
                                }

                                if cur_st < nv {
                                    s.proto.set_node_param(&mut s.client, &nid_min_u, "semitones", nv);
                                }
                            },
                        ))
                        .child(
                            text(tr_args("customEffects.max", &[("maxSt", &format!("{:+.0}", max_st))]))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text())
                                .pl(8.0),
                        )
                        .child(skinned_button(
                            "ps/max-",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("-"),
                            Some(22.0),
                            22.0,
                            11.0,
                            max_st <= -11.0,
                            move |s| {
                                let nv = (max_st - 1.0).clamp(-11.0, 12.0);
                                s.proto.set_node_param(&mut s.client, &nid_max_d, "maxSemitones", nv);

                                if min_st >= nv {
                                    s.proto.set_node_param(
                                        &mut s.client,
                                        &nid_max_d,
                                        "minSemitones",
                                        (nv - 1.0).max(-12.0),
                                    );
                                }

                                if cur_st > nv {
                                    s.proto.set_node_param(&mut s.client, &nid_max_d, "semitones", nv);
                                }
                            },
                        ))
                        .child(skinned_button(
                            "ps/max+",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("+"),
                            Some(22.0),
                            22.0,
                            11.0,
                            max_st >= 12.0,
                            move |s| {
                                let nv = (max_st + 1.0).clamp(-11.0, 12.0);
                                s.proto.set_node_param(&mut s.client, &nid_max_u, "maxSemitones", nv);
                            },
                        )),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(toggle_switch(
                            &format!("ps/snap/{}", node.id),
                            theme,
                            snap,
                            false,
                            move |s| {
                                let next = !snap;
                                s.proto.set_node_param(
                                    &mut s.client,
                                    &nid_snap,
                                    "stepMode",
                                    if next { 1.0 } else { 0.0 },
                                );

                                if next {
                                    s.proto.set_node_param(
                                        &mut s.client,
                                        &nid_snap,
                                        "semitones",
                                        cur_st.round().clamp(min_st, max_st),
                                    );
                                }
                            },
                        ))
                        .child(
                            text(tr("customEffects.snapToSemitone"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.text_secondary()),
                        ),
                ),
        );
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 13. Custom WASM Effect Panel (`WasmEffect`) ────────────────────────────────

pub(super) fn build_wasm_effect_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let wasm_ref = node.resource_at(0);
    let mod_name = wasm_ref
        .map(|r| {
            if !r.file_path.is_empty() {
                std::path::Path::new(&r.file_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&r.file_path)
                    .to_string()
            } else if !r.resource_id.is_empty() {
                r.resource_id.clone()
            } else {
                tr("customEffects.noWasmModuleLoaded").to_string()
            }
        })
        .unwrap_or_else(|| tr("customEffects.noWasmModuleLoaded").to_string());
    let desc = node.config.get("wasmGuestDescriptor").cloned().unwrap_or_default();
    let nid_br = node.id.clone();
    let nid_save = node.id.clone();
    let disp = s.client.node_display_name(node);

    let mut card = col().w_full().padding(12.0).gap(8.0).child(
        row()
            .w_full()
            .center_y()
            .gap(8.0)
            .child(
                text(tr_upper("app.customWasmEffect"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.accent()),
            )
            .child(
                text(mod_name)
                    .font(theme.ui_font(11.5, 600.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(skinned_button(
                "wasm/browse",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-folder"),
                Some(tr("customEffects.loadWasm")),
                None,
                24.0,
                10.0,
                false,
                move |s| {
                    s.proto.browse_node_resource(&nid_br, "wasm", 0);
                },
            ))
            .child(skinned_button(
                "wasm/save-lib",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-save"),
                Some(tr("customEffects.saveToLibrary")),
                None,
                24.0,
                10.0,
                wasm_ref.is_none(),
                move |s| {
                    s.wasm_designer.node_id = nid_save.clone();
                    s.wasm_designer.name = crate::text_field::TextEdit::new(&disp);
                    s.wasm_designer.open = true;
                },
            )),
    );

    if !desc.is_empty() {
        let preview: String = desc.lines().take(3).collect::<Vec<_>>().join(" · ");
        card = card.child(
            text(preview)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_muted())
                .truncate(),
        );
    }

    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 14. Composite Effect Banner (`composite:*`) ────────────────────────────────

pub(super) fn build_composite_effect_banner(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let comp_id = node.node_type.strip_prefix("composite:").unwrap_or("").to_string();
    let comp = s.client.ext.composites.iter().find(|c| c.id == comp_id);
    let cid_edit = comp_id.clone();

    let mut card = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .center_y()
        .child(
            el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                text(tr_upper("common.compositeEffect2"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.accent()),
            ),
        )
        .child(
            text(
                comp.map(|c| {
                    tr_args(
                        "customEffects.exposedParams",
                        &[("name", &c.name), ("count", &c.exposed_params.len())],
                    )
                })
                .unwrap_or_else(|| comp_id.clone()),
            )
            .font(theme.ui_font(11.5, 600.0))
            .color(theme.text())
            .truncate()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(if s.client.ext.feature_enabled("compositeEffects") {
            skinned_button(
                "comp/edit-node",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-edit"),
                Some(tr("common.editComposite")),
                None,
                24.0,
                10.0,
                false,
                move |s| {
                    s.proto.open_composite_for_edit(&cid_edit);
                    s.client.set_toast(tr("customEffects.openedCompositeEffectForLive"));
                },
            )
        } else {
            el()
        });
    card = apply_control_box(card, &theme.skin.group, None);
    card
}
