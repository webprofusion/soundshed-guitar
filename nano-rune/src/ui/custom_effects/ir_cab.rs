use super::*;

pub(super) fn build_ir_cab_panel(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let blend = node.param("irBlend", node.param("blend", 0.0));
    let lr_split = node.param("lrSplit", node.param("stereoSplit", 0.0)) >= 0.5;
    let mics_on = node.param("micEmulation", node.param("micsEnabled", 0.0)) >= 0.5;
    let inv_a = node.param("slotAPolarity", node.param("invertA", 0.0)) >= 0.5;
    let inv_b = node.param("slotBPolarity", node.param("invertB", 0.0)) >= 0.5;

    let ir_a_ref = node.resource_at(0);
    let ir_b_ref = node.resource_at(1);
    let ir_a = ir_a_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let ir_a_path = ir_a_ref.map(|r| r.file_path.clone()).unwrap_or_default();
    let ir_b = ir_b_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let ir_b_path = ir_b_ref.map(|r| r.file_path.clone()).unwrap_or_default();
    let has_a = !ir_a.is_empty() || !ir_a_path.is_empty();
    let has_b = !ir_b.is_empty() || !ir_b_path.is_empty();
    let mut ir_list: Vec<&LibraryResource> = s
        .client
        .resources
        .get("ir")
        .map(|v| {
            v.iter()
                .filter(|r| !crate::model_ext::in_resource_category(r, "reverb"))
                .collect()
        })
        .unwrap_or_default();
    ir_list.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));

    let share_a = if !has_a {
        tr("common.empty").to_string()
    } else if !has_b {
        tr("common.alone").to_string()
    } else if lr_split {
        tr("common.left").to_string()
    } else {
        format!("{:.0}%", (1.0 - blend.clamp(0.0, 1.0)) * 100.0)
    };
    let share_b = if !has_b {
        tr("common.empty").to_string()
    } else if !has_a {
        tr("common.alone").to_string()
    } else if lr_split {
        tr("common.right").to_string()
    } else {
        format!("{:.0}%", blend.clamp(0.0, 1.0) * 100.0)
    };

    let build_slot_card = |idx: i32,
                           label: &str,
                           share: String,
                           res_id: String,
                           file_path: String,
                           inverted: bool,
                           inv_key: &'static str,
                           lvl_key: &'static str,
                           pan_key: &'static str,
                           rad_key: &'static str,
                           prox_key: &'static str| {
        let has_slot = !res_id.is_empty() || !file_path.is_empty();
        let nid_inv = node.id.clone();
        let cur_pos = ir_list.iter().position(|r| r.id == res_id);
        let prev_ir = if !ir_list.is_empty() {
            let i = cur_pos
                .map(|p| if p == 0 { ir_list.len() - 1 } else { p - 1 })
                .unwrap_or(0);
            Some(ir_list[i].id.clone())
        } else {
            None
        };
        let next_ir = if !ir_list.is_empty() {
            let i = cur_pos.map(|p| (p + 1) % ir_list.len()).unwrap_or(0);
            Some(ir_list[i].id.clone())
        } else {
            None
        };
        let cab_px = s
            .client
            .find_library_resource("ir", &res_id)
            .and_then(|lr| {
                let u = lr.image_url.trim();

                if u.is_empty() {
                    None
                } else if u.starts_with("http://") || u.starts_with("https://") {
                    s.assets.remote_image(u, 256.0)
                } else {
                    s.assets.image(u)
                }
            })
            .or_else(|| s.assets.image("images/equipment/cabs/cab-01.png"));

        let mut card = col()
            .grow(1.0)
            .min_w(0.0)
            .padding(12.0)
            .gap(10.0)
            .radius(10.0)
            .fill(theme.surface())
            .border(
                1.0,
                if has_slot {
                    set_alpha(theme.accent(), 0.4)
                } else {
                    theme.border()
                },
            );
        card = apply_control_box(card, &theme.skin.group, Some(10.0));

        let head = row()
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                el().w(3.0)
                    .h(14.0)
                    .radius(1.5)
                    .fill(if idx == 0 { theme.info_col() } else { theme.accent() }),
            )
            .child(
                text(label)
                    .font(theme.ui_font(11.0, 800.0).tracking(0.8))
                    .color(if idx == 0 { theme.info_col() } else { theme.accent() }),
            )
            .child(spacer())
            .child(
                text(share.to_uppercase())
                    .font(theme.ui_font(9.5, 700.0).tracking(0.5))
                    .color(theme.text_muted()),
            )
            .child(
                skinned_button(
                    &format!("ir/inv/{}/{idx}", node.id),
                    theme,
                    &s.assets,
                    if inverted {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some("Ø"),
                    Some(26.0),
                    24.0,
                    12.0,
                    !has_slot,
                    move |s| {
                        s.proto
                            .set_node_param(&mut s.client, &nid_inv, inv_key, if inverted { 0.0 } else { 1.0 });
                        s.request_response_if_needed();
                    },
                )
                .help(tr("customEffects.invertSlotPolarity180Phase")),
            );

        let picker_row = crate::ui::resource_rows::build_inline_resource_slot(
            s,
            theme,
            &node.id,
            "ir",
            idx,
            "cab".to_string(),
            res_id,
            file_path,
            idx == 1,
            prev_ir,
            next_ir,
        );

        let mut knobs = row().w_full().justify_around().center_y().gap(6.0);

        if let Some(p) = info.find_param(lvl_key) {
            knobs = knobs.child(param_knob(
                s,
                &node.id,
                p,
                tr("common.level"),
                node.param(&p.key, p.default_value),
                theme,
            ));
        }

        if let Some(p) = info.find_param(pan_key) {
            let mut pan_k = param_knob(
                s,
                &node.id,
                p,
                tr("common.pan"),
                node.param(&p.key, p.default_value),
                theme,
            );

            if lr_split {
                pan_k = pan_k.opacity(0.42);
            }

            knobs = knobs.child(pan_k);
        }

        let has_mics_params = info.find_param(rad_key).is_some() || info.find_param(prox_key).is_some();

        if has_mics_params {
            knobs = knobs.child(el().w(1.0).h(44.0).fill(set_alpha(theme.text(), 0.12)));
        }

        if let Some(p) = info.find_param(rad_key) {
            let mut rad_k = param_knob(
                s,
                &node.id,
                p,
                tr("customEffects.radial"),
                node.param(&p.key, p.default_value),
                theme,
            );

            if !mics_on {
                rad_k = rad_k.opacity(0.42);
            }

            knobs = knobs.child(rad_k);
        }

        if let Some(p) = info.find_param(prox_key) {
            let mut prox_k = param_knob(
                s,
                &node.id,
                p,
                tr("customEffects.proximity"),
                node.param(&p.key, p.default_value),
                theme,
            );

            if !mics_on {
                prox_k = prox_k.opacity(0.42);
            }

            knobs = knobs.child(prox_k);
        }

        if !has_slot {
            knobs = knobs.opacity(0.45);
        }

        // Top full-width landscape cab artwork banner (ir-ab.css:69-98), faded when empty
        if let Some(px) = cab_px {
            let mut art = el()
                .w_full()
                .h(72.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .fill(theme.input())
                .center()
                .child(el().w_full().h(72.0).pixels_fit(&px, SurfaceFit::Fill));

            if !has_slot {
                art = art.opacity(0.32);
            }

            card = card.child(art);
        }

        card.child(head).child(picker_row).child(knobs)
    };

    let nid_lr = node.id.clone();
    let nid_mic = node.id.clone();
    let nid_bl = node.id.clone();
    let nid_bl_typed = node.id.clone();
    let blend_dim = lr_split || !(has_a && has_b);

    let blend_val_str = if blend <= 0.005 {
        "A".to_string()
    } else if blend >= 0.995 {
        "B".to_string()
    } else {
        format!("{:.0}/{:.0}", (1.0 - blend) * 100.0, blend * 100.0)
    };
    let mut blend_knob = with_midi_learn(
        rotary_knob_editable(
            s,
            &format!("ir/blend/{}", node.id),
            theme,
            34.0,
            blend.clamp(0.0, 1.0) as f32,
            0.0,
            tr_upper("common.blend"),
            &blend_val_str,
            format!("{:.0}", blend * 100.0),
            None,
            move |s, norm| {
                let v = norm as f64;
                s.proto.set_node_param(&mut s.client, &nid_bl, "irBlend", v);
                s.request_response_if_needed();
            },
            move |s, typed| {
                // The field shows IR B's share as a percent, so "1" is 1 %.
                let v = (typed / 100.0).clamp(0.0, 1.0);
                s.proto.set_node_param(&mut s.client, &nid_bl_typed, "irBlend", v);
                s.request_response_if_needed();
            },
        ),
        crate::ui::widgets::node_param_midi_target(s, &node.id, "irBlend"),
        tr("customEffects.irBlend").to_string(),
    );

    if blend_dim {
        blend_knob = blend_knob.opacity(0.45);
    }

    let lr_row = row()
        .center_y()
        .gap(6.0)
        .child(
            text(tr("effects.lRSplit"))
                .font(theme.ui_font(9.5, 700.0))
                .color(theme.text_secondary()),
        )
        .child(toggle_switch(
            &format!("ir/lr/{}", node.id),
            theme,
            lr_split,
            false,
            move |s| {
                s.proto
                    .set_node_param(&mut s.client, &nid_lr, "lrSplit", if lr_split { 0.0 } else { 1.0 });
            },
        ));
    let lr_row = if !(has_a && has_b) {
        lr_row.opacity(0.45)
    } else {
        lr_row
    };

    let center_card = col()
        .w(128.0)
        .padding(10.0)
        .gap(7.0)
        .items_center()
        .justify_center()
        .radius(10.0)
        .fill(theme.surface())
        .border(1.0, theme.border())
        .child(blend_knob)
        .child(lr_row)
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr("common.mics"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.text_secondary()),
                )
                .child(toggle_switch(
                    &format!("ir/mics/{}", node.id),
                    theme,
                    mics_on,
                    false,
                    move |s| {
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_mic,
                            "micEmulation",
                            if mics_on { 0.0 } else { 1.0 },
                        );
                    },
                )),
        )
        .child(skinned_button(
            "ir/slot-drawer",
            theme,
            &s.assets,
            if s.ir_slot_drawer_open {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(tr("customEffects.irList")),
            None,
            20.0,
            9.0,
            ir_list.is_empty(),
            |s| {
                s.ir_slot_drawer_open = !s.ir_slot_drawer_open;
            },
        ));

    let ab_row = row()
        .w_full()
        .gap(10.0)
        .items_stretch()
        .child(build_slot_card(
            0,
            tr("common.irA"),
            share_a,
            ir_a.clone(),
            ir_a_path.clone(),
            inv_a,
            "slotAPolarity",
            "slotAGain",
            "slotAPan",
            "micRadialA",
            "micProximityA",
        ))
        .child(center_card)
        .child(build_slot_card(
            1,
            tr("common.irB"),
            share_b,
            ir_b.clone(),
            ir_b_path.clone(),
            inv_b,
            "slotBPolarity",
            "slotBGain",
            "slotBPan",
            "micRadialB",
            "micProximityB",
        ));

    let mut out = col().w_full().gap(12.0);

    if has_full_rig_nam_in_path(s, node) {
        out = out.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(6.0)
                .fill(set_alpha(theme.warning(), 0.12))
                .border(1.0, set_alpha(theme.warning(), 0.35))
                .child(
                    text(tr("effects.signalChainAlreadyIncludesA"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.warning()),
                ),
        );
    }

    out = out.child(ab_row);

    // Quick IR Slot List Drawer (assign any library IR directly to Slot A or Slot B, with search)
    if s.ir_slot_drawer_open && !ir_list.is_empty() {
        let ir_q = s.ir_drawer_search.text.trim().to_lowercase();
        let filtered_irs: Vec<_> = ir_list
            .iter()
            .filter(|ir| {
                ir_q.is_empty()
                    || ir.name.to_lowercase().contains(&ir_q)
                    || ir.category.to_lowercase().contains(&ir_q)
                    || ir.creator.to_lowercase().contains(&ir_q)
            })
            .collect();
        let mut rows = col().w_full().max_h(180.0).scroll(rune::ScrollSpec::default()).gap(3.0);

        for ir in &filtered_irs {
            let is_a = ir.id == ir_a;
            let is_b = ir.id == ir_b;
            let nid_a = node.id.clone();
            let nid_b = node.id.clone();
            let rid_a = ir.id.clone();
            let rid_b = ir.id.clone();
            rows = rows.child(
                row()
                    .key(format!("ir-dl/{}", ir.id))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(if is_a || is_b {
                        theme.accent_tint()
                    } else {
                        theme.input()
                    })
                    .child(
                        text(ir.name.as_str())
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        &format!("ir-dl-a/{}", ir.id),
                        theme,
                        &s.assets,
                        if is_a { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some("A"),
                        Some(24.0),
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            s.proto.set_node_resource(&mut s.client, &nid_a, "ir", &rid_a, 0);
                            s.request_response_if_needed();
                        },
                    ))
                    .child(skinned_button(
                        &format!("ir-dl-b/{}", ir.id),
                        theme,
                        &s.assets,
                        if is_b { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some("B"),
                        Some(24.0),
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            s.proto.set_node_resource(&mut s.client, &nid_b, "ir", &rid_b, 1);
                            s.request_response_if_needed();
                        },
                    )),
            );
        }

        if filtered_irs.is_empty() {
            rows = rows.child(
                el().w_full().py(14.0).center().child(
                    text(tr("customEffects.noMatchingIrs"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                ),
            );
        }

        out = out.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(tr_args(
                                "customEffects.quickIrAssign",
                                &[("count", &filtered_irs.len()), ("total", &ir_list.len())],
                            ))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                            .color(theme.text_secondary()),
                        )
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(120.0)
                                .max_w(260.0)
                                .h(24.0)
                                .px(7.0)
                                .gap(5.0)
                                .center_y()
                                .radius(5.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(icon_el(&s.assets, "ui-search", 11.0, theme.text_muted()))
                                .child(
                                    text_input(&s.ir_drawer_search, theme.ui_font(10.5, 400.0))
                                        .single_line()
                                        .label(tr("customEffects.filterIrs"))
                                        .placeholder(tr("customEffects.filterIrs2"), theme.text_muted())
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.ir_drawer_search),
                                ),
                        )
                        .child(spacer())
                        .child(skinned_button(
                            "ir-dl/close",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(20.0),
                            20.0,
                            10.0,
                            false,
                            |s| {
                                s.ir_slot_drawer_open = false;
                            },
                        )),
                )
                .child(rows),
        );
    }

    out
}

/// Post-parameter-groups IR Cabinet section: Dual-IR Alignment (with live offset match score +
pub(super) fn has_full_rig_nam_in_path(s: &AppState, cab_node: &GraphNode) -> bool {
    let Some(preset) = &s.client.active_preset else {
        return false;
    };
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    visited.insert(cab_node.id.as_str());
    queue.push_back(cab_node.id.as_str());

    while let Some(cur) = queue.pop_front() {
        for edge in &preset.graph.edges {
            let next = if edge.from == cur {
                Some(edge.to.as_str())
            } else if edge.to == cur {
                Some(edge.from.as_str())
            } else {
                None
            };

            if let Some(nid) = next
                && visited.insert(nid)
            {
                if let Some(cand) = preset.graph.find_node(nid) {
                    let is_nam = cand.node_type.eq_ignore_ascii_case(GUID_NAM_AMP)
                        || cand.node_type.eq_ignore_ascii_case(GUID_NAM_PEDAL)
                        || cand.node_type.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND);

                    if is_nam
                        && let Some(res) = cand.resource_at(0)
                        && let Some(lr) = s.client.find_library_resource(&res.resource_type, &res.resource_id)
                    {
                        let cat_lc = lr.category.to_lowercase();
                        let gear_lc = lr.gear.to_lowercase();

                        if cat_lc.contains("full") || gear_lc.contains("full") || cat_lc == "full-rig" {
                            return true;
                        }
                    }
                }

                queue.push_back(nid);
            }
        }
    }

    false
}

// ── 2. Graphic EQ Vertical Slider Rack (`paramsPanel/panel.ts`, `eq.ts`) ───────
