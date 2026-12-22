use super::*;

pub(super) fn build_collections_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::{CollectionsSubTab, TonesTab};
    let show_comp = s.client.ext.feature_enabled("compositeEffects");
    let show_blends = s.client.ext.feature_enabled("blendTools");
    let show_layouts = s.client.ext.feature_enabled("effectLayouts");
    let show_wasm = s.client.ext.feature_enabled("customEffects");

    let eff_sub = match s.settings_col_subtab {
        CollectionsSubTab::Composites if show_comp => CollectionsSubTab::Composites,
        CollectionsSubTab::Blends if show_blends => CollectionsSubTab::Blends,
        CollectionsSubTab::Layouts if show_layouts => CollectionsSubTab::Layouts,
        CollectionsSubTab::CustomEffects if show_wasm => CollectionsSubTab::CustomEffects,
        _ => {
            if show_comp {
                CollectionsSubTab::Composites
            } else if show_blends {
                CollectionsSubTab::Blends
            } else if show_layouts {
                CollectionsSubTab::Layouts
            } else {
                CollectionsSubTab::CustomEffects
            }
        }
    };

    let sub_btn = |sub: CollectionsSubTab, lbl: &'static str, count: usize| {
        skinned_button(
            &format!("set/col-sub/{}", sub.as_usize()),
            theme,
            &s.assets,
            if eff_sub == sub {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(&format!("{lbl} ({count})")),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                s.settings_col_subtab = sub;

                match sub {
                    CollectionsSubTab::Composites => s.proto.send("requestCompositeLibrary", json!({})),
                    CollectionsSubTab::Layouts => s.proto.request_layout_images(),
                    CollectionsSubTab::CustomEffects => s.proto.send("requestCustomEffectLibrary", json!({})),
                    CollectionsSubTab::Blends => {}
                }
            },
        )
    };

    let layout_count: usize = s
        .client
        .ext
        .layout_library
        .by_effect_type
        .values()
        .map(|v| v.len())
        .sum();

    let library_banner = row()
        .w_full()
        .max_w(1080.0)
        .px(12.0)
        .py(9.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            text(format!(
                "{} {}.",
                tr("library.modelsIrsTheirTagsAnd"),
                tr("library.tonesLibrary")
            ))
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text_secondary())
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .wrap(),
        )
        .child(skinned_button(
            "set/col-lib",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.openLibrary")),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.page = Page::Tones;
                s.tones_tab = TonesTab::Library;
            },
        ));

    let mut sub_tabs = row().w_full().gap(6.0).center_y().flex_wrap();

    if show_comp {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::Composites,
            tr("common.compositeEffects"),
            s.client.ext.composites.len(),
        ));
    }

    if show_blends {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::Blends,
            tr("settings.namBlends"),
            s.client.ext.blends.len(),
        ));
    }

    if show_layouts {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::Layouts,
            tr("common.effectLayouts"),
            layout_count,
        ));
    }

    if show_wasm {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::CustomEffects,
            tr("settings.customWasmEffects"),
            s.client.ext.custom_effects.len(),
        ));
    }

    let col_q = s.settings_col_search.text.trim().to_lowercase();
    let tools_bar = fit_row(s, "set/col-tools", || {
        row()
            .max_w(1080.0)
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .w(240.0)
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.settings_col_search, theme.ui_font(11.0, 500.0))
                            .single_line()
                            .label(tr("settings.filterCollections"))
                            .placeholder(tr("settings.filterCollections2"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.settings_col_search),
                    ),
            )
            .child(spacer())
            .child(skinned_button(
                "set/col-usage",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-refresh"),
                Some(tr("settings.checkUsage")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.proto.get_collection_usage();
                },
            ))
            .child(skinned_button(
                "set/col-namz",
                theme,
                &s.assets,
                if s.settings_col_namz_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                icon_or_narrow("ui-folder", "ui-sliders"),
                Some(tr("settings.importNamzBlend")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.settings_col_namz_open = !s.settings_col_namz_open;
                },
            ))
            .child(if s.client.ext.feature_enabled("resourceCleanup") {
                skinned_button(
                    "set/col-cleanup",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-trash"),
                    Some(tr("settings.removeUnusedResources")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.ask_cleanup_unused_resources();
                    },
                )
            } else {
                el()
            })
    });

    let body = match eff_sub {
        CollectionsSubTab::Composites => {
            let mut list = col().w_full().gap(6.0);
            let mut shown_comps = 0usize;

            for comp in &s.client.ext.composites {
                if !col_q.is_empty()
                    && !comp.name.to_lowercase().contains(&col_q)
                    && !comp.category.to_lowercase().contains(&col_q)
                {
                    continue;
                }

                shown_comps += 1;

                let cid1 = comp.id.clone();
                let cid2 = comp.id.clone();
                let cid3 = comp.id.clone();
                let usage_badge = s.client.ext.collection_usage.get(&format!("composite:{}", comp.id));
                let in_use = usage_badge.is_some_and(|(u, _, _)| *u);
                let in_use_cnt = usage_badge.map(|(_, c, _)| *c).unwrap_or(0);
                list = list.child(
                    row()
                        .key(format!("col/comp/{}", comp.id))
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
                                    text(comp.name.as_str())
                                        .font(theme.ui_font(12.0, 600.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child({
                                    let res_meta = if comp.exposed_resources.is_empty() {
                                        String::new()
                                    } else {
                                        tr_args("composites.resources", &[("count", &comp.exposed_resources.len())])
                                    };
                                    text(tr_args(
                                        "composites.effectsParams",
                                        &[
                                            ("inUse", &""),
                                            ("category", &comp.category),
                                            ("effectCount", &comp.node_count),
                                            ("count", &comp.exposed_params.len()),
                                            ("resMeta", &res_meta),
                                        ],
                                    ))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted())
                                })
                                .children((!comp.description.trim().is_empty()).then(|| {
                                    text(comp.description.trim())
                                        .font(theme.ui_font(10.0, 400.0))
                                        .color(theme.text_secondary())
                                        .truncate()
                                })),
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
                            &format!("col/cedit/{}", comp.id),
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-edit"),
                            Some(tr("common.edit")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                s.pending_composite_edit_id = Some(cid1.clone());
                                s.proto.open_composite_for_edit(&cid1);
                                s.page = Page::Chain;
                            },
                        ))
                        .child(skinned_button(
                            &format!("col/cclone/{}", comp.id),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-copy"),
                            Some(tr("common.clone")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                s.proto.clone_composite(&cid2);
                                s.page = Page::Chain;
                            },
                        ))
                        .child({
                            let cname = comp.name.clone();
                            skinned_button(
                                &format!("col/cdel/{}", comp.id),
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
                                        tr("settings.deleteCompositeEffect"),
                                        tr_args("composites.deleteCompositeThisCannotBe", &[("name", &cname)]),
                                        tr("common.delete"),
                                        crate::app_state::ConfirmAction::DeleteComposite(cid3.clone()),
                                    );
                                },
                            )
                        }),
                );
            }

            if shown_comps == 0 {
                list = list.child(
                    text(if s.client.ext.composites.is_empty() {
                        tr("settings.noCompositeEffectsSavedYet")
                    } else {
                        tr("app.noMatchWasFound")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_muted()),
                );
            }

            section_card(
                tr_upper("common.compositeEffects"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .child(skinned_button(
                                "col/c-new",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                Some("ui-plus"),
                                Some(tr("settings.newComposite")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.request_preset_action(crate::app_state::PendingPresetAction::NewComposite);
                                },
                            ))
                            .child(skinned_button(
                                "col/c-from-active",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                Some("ui-save"),
                                Some(tr("settings.saveActiveChainAsComposite")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    crate::ui::designers::open_composite_editor_for_active(s, "");
                                },
                            )),
                    )
                    .child(list),
            )
        }
        CollectionsSubTab::Blends => {
            let mut list = col().w_full().gap(6.0);
            let mut shown_blends = 0usize;

            for b in &s.client.ext.blends {
                if !col_q.is_empty() && !b.name.to_lowercase().contains(&col_q) {
                    continue;
                }

                shown_blends += 1;

                let b_edit = b.clone();
                let bid_del = b.id.clone();
                let usage_badge = s.client.ext.collection_usage.get(&format!("blend:{}", b.id));
                let in_use = usage_badge.is_some_and(|(u, _, _)| *u);
                let in_use_cnt = usage_badge.map(|(_, c, _)| *c).unwrap_or(0);
                list = list.child(
                    row()
                        .key(format!("col/bl/{}", b.id))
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
                                    text(b.name.as_str())
                                        .font(theme.ui_font(12.0, 600.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child(
                                    text(tr_args(
                                        "settings.modelsMode",
                                        &[
                                            ("count", &b.model_mappings.len()),
                                            ("mode", &b.mode),
                                            ("factory", &(if b.factory { tr("common.factory3") } else { "" })),
                                        ],
                                    ))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted()),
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
                            &format!("col/bedit/{}", b.id),
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-edit"),
                            Some(tr("common.edit")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                crate::ui::designers::open_blend_editor(s, b_edit.clone());
                            },
                        ))
                        .child(if !b.factory {
                            let bname = b.name.clone();
                            skinned_button(
                                &format!("col/bdel/{}", b.id),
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
                                        tr("app.deleteNamBlend"),
                                        tr_args("settings.deleteNamBlendThisCannot", &[("bname", &bname)]),
                                        tr("common.delete"),
                                        crate::app_state::ConfirmAction::DeleteBlend(bid_del.clone()),
                                    );
                                },
                            )
                        } else {
                            el()
                        }),
                );
            }

            if shown_blends == 0 {
                list = list.child(
                    text(if s.client.ext.blends.is_empty() {
                        tr("settings.noNamBlendsCreatedYet")
                    } else {
                        tr("app.noMatchWasFound")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_muted())
                    .w_full()
                    .wrap(),
                );
            }

            section_card(
                tr_upper("settings.namBlends"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(row().gap(8.0).child(skinned_button(
                        "col/b-new",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(tr("common.newNamBlend")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            let ts = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(1);
                            crate::ui::designers::open_blend_editor(
                                s,
                                crate::model_ext::BlendDefinition {
                                    id: format!("blend-{ts}"),
                                    name: tr("common.newNamBlend").to_string(),
                                    mode: "interpolate".to_string(),
                                    axis: "params".to_string(),
                                    ..Default::default()
                                },
                            );
                        },
                    )))
                    .child(list),
            )
        }

        CollectionsSubTab::Layouts => collections_layouts::build_layouts_subtab(s, theme, &col_q),
        CollectionsSubTab::CustomEffects => collections_layouts::build_custom_effects_subtab(s, theme, &col_q),
    };

    let namz_bar = if s.settings_col_namz_open {
        row()
            .w_full()
            .max_w(1080.0)
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.accent())
            .child(text(".NAMZ FILE").font(theme.ui_font(9.5, 700.0)).color(theme.accent()))
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.settings_col_namz_path, theme.ui_font(11.0, 500.0))
                            .single_line()
                            .label(tr("settings.pathToNamzBlendArchive"))
                            .placeholder(tr("settings.pastePathToNamzFile"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.settings_col_namz_path)
                            .on_submit(|s: &mut AppState, _tx| {
                                let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();

                                if !p.is_empty() {
                                    s.import_blend_archive_path(&p);
                                    s.settings_col_namz_open = false;
                                }
                            }),
                    ),
            )
            .child(skinned_button(
                "set/col-namz-go",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.import2")),
                None,
                26.0,
                10.5,
                s.settings_col_namz_path.text.trim().is_empty(),
                |s| {
                    let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();

                    if !p.is_empty() {
                        s.import_blend_archive_path(&p);
                        s.settings_col_namz_open = false;
                    }
                },
            ))
    } else {
        el()
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.collections"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(library_banner)
        .child(sub_tabs)
        .child(tools_bar)
        .child(namz_bar)
        .child(body)
}

// ── Tab 5: Help ────────────────────────────────────────────────────────────────
