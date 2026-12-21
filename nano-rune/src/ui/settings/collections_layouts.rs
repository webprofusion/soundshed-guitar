use super::*;

pub(super) fn build_layouts_subtab(s: &AppState, theme: &Theme, col_q: &str) -> El {
    let mut list = col().w_full().gap(6.0);

    for (lk, entries) in &s.client.ext.layout_library.by_effect_type {
        for entry in entries {
            if !col_q.is_empty()
                && !entry.layout.name.to_lowercase().contains(col_q)
                && !lk.to_lowercase().contains(col_q)
            {
                continue;
            }

            let et = entry.layout.effect_type.clone();
            let bid = entry.layout.blend_id.clone();
            let lid = entry.layout.layout_id.clone();
            let lid_del = lid.clone();
            let et_del = et.clone();
            let nm = entry.layout.name.clone();
            let is_fac = entry.is_factory;
            let is_def = entry.is_default || s.client.ext.layout_library.defaults.get(lk).is_some_and(|d| d == &lid);
            let effect_label = if let Some(blend_id) = lk.strip_prefix("blend:") {
                s.client
                    .ext
                    .blends
                    .iter()
                    .find(|b| b.id == blend_id)
                    .map(|b| b.name.as_str())
                    .unwrap_or(blend_id)
                    .to_string()
            } else if !bid.is_empty() {
                s.client
                    .ext
                    .blends
                    .iter()
                    .find(|b| b.id == bid)
                    .map(|b| b.name.as_str())
                    .unwrap_or(bid.as_str())
                    .to_string()
            } else {
                s.client
                    .find_effect_type(lk)
                    .or_else(|| s.client.find_effect_type(&et))
                    .map(|e| e.name.clone())
                    .unwrap_or_else(|| lk.clone())
            };
            let ctrl_cnt = entry.layout.controls.len();
            let thumb_px = entry
                .layout
                .backgrounds
                .iter()
                .find(|b| b.bg_type == "image" && !b.value.is_empty())
                .and_then(|b| s.proto.resolve_layout_image(&b.value))
                .and_then(|abs| s.assets.image_abs_sized(&abs, 96.0));
            let thumb = if let Some(px) = thumb_px {
                el().size(44.0, 28.0)
                    .min_w(44.0)
                    .radius(4.0)
                    .clip_rounded(4.0)
                    .border(1.0, theme.border())
                    .pixels_fit(&px, rune::SurfaceFit::Fill)
            } else {
                el().size(44.0, 28.0)
                    .min_w(44.0)
                    .radius(4.0)
                    .center()
                    .fill(theme.elevated())
                    .border(1.0, theme.border())
                    .child(crate::ui::widgets::icon_el(
                        &s.assets,
                        "ui-effect",
                        14.0,
                        theme.text_muted(),
                    ))
            };
            let usage_badge = s.client.ext.collection_usage.get(&format!("layout:{lid}"));
            let in_use = usage_badge.is_some_and(|(u, _, _)| *u);
            let in_use_cnt = usage_badge.map(|(_, c, _)| *c).unwrap_or(0);
            list = list.child(
                row()
                    .key(format!("col/lay/{lk}/{lid}"))
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme.surface())
                    .border(1.0, theme.border())
                    .child(thumb)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                row()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(nm.as_str())
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.text())
                                            .truncate(),
                                    )
                                    .child(if is_def {
                                        el().px(5.0).py(1.0).radius(3.0).fill(theme.accent_tint()).child(
                                            text(tr("common.default"))
                                                .font(theme.ui_font(8.5, 700.0))
                                                .color(theme.accent()),
                                        )
                                    } else {
                                        el()
                                    }),
                            )
                            .child(
                                text(format!(
                                    "{} · {} {} · {:.0}×{:.0} · {}",
                                    effect_label,
                                    ctrl_cnt,
                                    tr("common.controls").to_lowercase(),
                                    entry.layout.width,
                                    entry.layout.height,
                                    if is_fac {
                                        tr("common.factory")
                                    } else {
                                        tr("common.user")
                                    }
                                ))
                                .font(theme.ui_font(10.0, 400.0))
                                .color(theme.text_muted())
                                .truncate(),
                            ),
                    )
                    .child(if in_use {
                        el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                            text(tr_args("settings.inUse", &[("inUseCnt", &in_use_cnt)]))
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.accent()),
                        )
                    } else if s.client.ext.collection_usage_checked {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.text(), 0.08))
                            .child(
                                text(tr("common.unused"))
                                    .font(theme.ui_font(9.0, 600.0))
                                    .color(theme.text_muted()),
                            )
                    } else {
                        el()
                    })
                    .child(skinned_button(
                        &format!("col/ledit/{lk}/{lid}"),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-edit"),
                        Some(if is_fac {
                            tr("settings.cloneEdit")
                        } else {
                            tr("common.edit")
                        }),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            crate::ui::designers::open_layout_designer_for(s, &et, &bid, &lid, &nm);
                        },
                    ))
                    .child(if !is_fac {
                        let bid_del = entry.layout.blend_id.clone();
                        let nm_del = entry.layout.name.clone();
                        skinned_button(
                            &format!("col/ldel/{lk}/{lid_del}"),
                            theme,
                            &s.assets,
                            ButtonLook::Danger,
                            Some("ui-trash"),
                            None,
                            Some(24.0),
                            24.0,
                            10.0,
                            in_use,
                            move |s| {
                                s.ask_confirm(
                                    tr("settings.deleteLayout"),
                                    tr_args("common.deleteLayoutThisCannotBe", &[("name", &nm_del)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteLayout(
                                        et_del.clone(),
                                        lid_del.clone(),
                                        bid_del.clone(),
                                    ),
                                );
                            },
                        )
                    } else {
                        el()
                    }),
            );
        }
    }

    section_card(
        tr_upper("common.effectLayouts"),
        theme,
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .gap(8.0)
                    .child(skinned_button(
                        "col/l-new",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(tr("settings.designNewLayout")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            let (et, bid, nm) = s
                                .client
                                .active_preset
                                .as_ref()
                                .and_then(|p| p.graph.find_node(&s.selected_node_id))
                                .map(|n| {
                                    (
                                        n.node_type.clone(),
                                        n.config.get("blendId").cloned().unwrap_or_default(),
                                        tr_args("common.layout2", &[("name", &s.client.node_display_name(n))]),
                                    )
                                })
                                .unwrap_or_else(|| {
                                    (
                                        crate::model::GUID_PARAMETRIC_EQ.to_string(),
                                        String::new(),
                                        tr("common.customLayout").to_string(),
                                    )
                                });
                            crate::ui::designers::open_layout_designer_for(s, &et, &bid, "", &nm);
                        },
                    ))
                    .child(skinned_button(
                        "col/l-imp",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("settings.importLayout")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            s.proto.import_effect_layout("import-col-layout");
                        },
                    )),
            )
            .child(list),
    )
}

pub(super) fn build_custom_effects_subtab(s: &AppState, theme: &Theme, col_q: &str) -> El {
    let mut list = col().w_full().gap(6.0);
    let mut shown_wasm = 0usize;

    for ce in &s.client.ext.custom_effects {
        if !col_q.is_empty() && !ce.name.to_lowercase().contains(col_q) && !ce.category.to_lowercase().contains(col_q) {
            continue;
        }

        shown_wasm += 1;

        let id_del = ce.id.clone();
        list = list.child(
            row()
                .key(format!("col/wasm/{}", ce.id))
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(ce.name.as_str())
                                .font(theme.ui_font(12.0, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .child(
                            text(format!("{} · {}", ce.category, ce.description))
                                .font(theme.ui_font(10.0, 400.0))
                                .color(theme.text_muted())
                                .truncate(),
                        ),
                )
                .child({
                    let cname = ce.name.clone();
                    skinned_button(
                        &format!("col/wdel/{}", ce.id),
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("settings.deleteCustomWasmEffect"),
                                tr_args("settings.deleteCustomEffectThisCannot", &[("cname", &cname)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteCustomEffect(id_del.clone()),
                            );
                        },
                    )
                }),
        );
    }

    if shown_wasm == 0 {
        list = list.child(
            text(if s.client.ext.custom_effects.is_empty() {
                tr("settings.noCustomWasmEffectsSaved")
            } else {
                tr("app.noMatchWasFound")
            })
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.text_muted()),
        );
    }

    section_card(tr_upper("settings.customWasmEffects"), theme, list)
}
