use super::*;

pub(super) fn build_tone_detail_page(s: &AppState, theme: &Theme, tone: &Tone3000Tone) -> El {
    let is_ir = is_ir_tone(tone);
    let rtype = if is_ir { "ir" } else { "nam" };
    let owned_index = T3kOwnedIndex::from_state(s);
    let owned_ids = &owned_index.provider_keys;
    let lib_status = owned_index.import_status(tone);
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();
    let favorited = s.client.ext.t3k_favorites_ids.contains(&tone.id);
    let hot_rank = s
        .client
        .ext
        .t3k_discover_tones
        .iter()
        .position(|t| t.id == tone.id)
        .map(|i| i + 1);

    let back_label = if let Some(prev) = s.client.ext.t3k_tone_stack.last() {
        tr_args("common.backTo", &[("cleanCurrent", &prev.title)])
    } else {
        match s.tones_t3k_mode {
            crate::app_state::T3kMode::Discover => tr("tone3000.backToDiscover").to_string(),
            crate::app_state::T3kMode::Audio => tr("tone3000.backToByAudio").to_string(),
            crate::app_state::T3kMode::Favorites => tr("tone3000.backToFavourites").to_string(),
            crate::app_state::T3kMode::Search => tr("tone3000.backToResults").to_string(),
        }
    };

    let sel_count = tone
        .models
        .iter()
        .filter(|m| s.tones_t3k_selected_models.contains(&m.id) && !m.download_url.is_empty())
        .count();
    let importable_count = tone.models.iter().filter(|m| !m.download_url.is_empty()).count();
    let effective_sel = if sel_count > 0 { sel_count } else { importable_count };

    // Hero Banner with cover art + dark scrim
    let banner_h = 200.0;
    let banner_bg = if let Some(px) = s.assets.remote_image(&tone.thumbnail_url, 720.0) {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(banner_h)
            .pixels_fit(&px, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(banner_h)
            .fill(set_alpha(theme.accent(), 0.14))
    };
    let banner_scrim = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h(banner_h)
        .gradient(argb(0x780B0C10), argb(0xF20B0C10));

    let mut facts = row().gap(6.0).center_y().flex_wrap();

    if let Some(rank) = hot_rank {
        facts = facts.child(
            el().px(8.0)
                .py(2.0)
                .radius(10.0)
                .fill(set_alpha(theme.accent(), 0.28))
                .border(1.0, theme.accent())
                .child(
                    text(tr_args("tone3000.onTheHotList", &[("rank", &rank)]))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(argb(0xFFFFFFFF)),
                ),
        );
    }

    facts = facts.child(
        el().px(8.0)
            .py(2.0)
            .radius(10.0)
            .fill(argb(0x880B0C10))
            .border(1.0, argb(0x33FFFFFF))
            .child(
                text(format!(
                    "{} · {}",
                    describe_t3k_contents(tone),
                    describe_t3k_gear(&tone.gear)
                ))
                .font(theme.ui_font(9.5, 600.0))
                .color(argb(0xE8FFFFFF)),
            ),
    );

    if !tone.published_at.is_empty() {
        let date_short = tone.published_at.split('T').next().unwrap_or(&tone.published_at);
        facts = facts.child(
            el().px(8.0).py(2.0).radius(10.0).fill(argb(0x880B0C10)).child(
                text(tr_args("common.published", &[("published", &date_short)]))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(argb(0xCCFFFFFF)),
            ),
        );
    }

    if lib_status != "none" {
        facts = facts.child(
            el().px(8.0)
                .py(2.0)
                .radius(10.0)
                .fill(set_alpha(theme.success(), 0.25))
                .border(1.0, set_alpha(theme.success(), 0.6))
                .child(
                    text(if lib_status == "imported" {
                        format!("✓ {}", tr("library.inYourLibrary"))
                    } else {
                        tr("tone3000.partlyInYourLibrary").to_string()
                    })
                    .font(theme.ui_font(9.5, 700.0))
                    .color(argb(0xFFFFFFFF)),
                ),
        );
    }

    let cr_user = tone.creator.clone();
    let cr_label = creator_label(tone);
    let tone_imp_all = tone.clone();
    let tone_blend = tone.clone();
    let tone_url = tone.url.clone();
    let fav_tid = tone.id.clone();

    let import_btn_lbl = if tone.models.is_empty() {
        tr("common.import2").to_string()
    } else if is_ir {
        tr_args("tone3000.importIrs", &[("count", &effective_sel)])
    } else {
        tr_args("tone3000.importModels", &[("count", &effective_sel)])
    };

    let banner_actions = fit_row(s, "t3k/det-actions", || {
        let mut banner_actions = row().gap(8.0).center_y().child(skinned_button(
            "t3k/det-imp",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-download"),
            Some(&import_btn_lbl),
            None,
            30.0,
            11.0,
            effective_sel == 0,
            move |s| {
                let mut imported = 0usize;
                let any_checked = tone_imp_all
                    .models
                    .iter()
                    .any(|m| s.tones_t3k_selected_models.contains(&m.id));

                for m in &tone_imp_all.models {
                    if (!any_checked || s.tones_t3k_selected_models.contains(&m.id)) && !m.download_url.is_empty() {
                        s.proto.send(
                            "importRemoteResource",
                            crate::model_ext::tone3000_import_request(
                                &tone_imp_all,
                                m,
                                rtype,
                                &format!("t3k-imp-{}", m.id),
                            ),
                        );
                        imported += 1;
                    }
                }

                s.client
                    .set_toast(tr_args("tone3000.queuedTone3000Imports", &[("count", &imported)]));
            },
        ));

        if !is_ir && tone.models.len() > 1 {
            banner_actions = banner_actions.child(skinned_button(
                "t3k/det-blend",
                theme,
                &s.assets,
                ButtonLook::Edged,
                narrow_icon("ui-sliders"),
                Some(tr("tone3000.importCreateBlend")),
                None,
                30.0,
                11.0,
                effective_sel == 0,
                move |s| {
                    let mut expected_reqs = std::collections::HashSet::new();
                    let any_checked = tone_blend
                        .models
                        .iter()
                        .any(|m| s.tones_t3k_selected_models.contains(&m.id));

                    for m in &tone_blend.models {
                        if (!any_checked || s.tones_t3k_selected_models.contains(&m.id)) && !m.download_url.is_empty() {
                            let req_id = format!("t3k-blend-{}", m.id);
                            expected_reqs.insert(req_id.clone());
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(&tone_blend, m, "nam", &req_id),
                            );
                        }
                    }

                    let imported = expected_reqs.len();

                    if imported > 0 {
                        s.client.ext.pending_blend_import = Some(crate::model_ext::PendingBlendImport {
                            title: tone_blend.title.clone(),
                            category: if tone_blend.gear.is_empty() {
                                "amp".to_string()
                            } else {
                                tone_blend.gear.clone()
                            },
                            expected_req_ids: expected_reqs,
                            imported_model_ids: Vec::new(),
                            ready: false,
                        });
                        s.client.set_toast(tr_args(
                            "tone3000.importingModelsBlendEditorWill",
                            &[("imported", &imported)],
                        ));
                    }
                },
            ));
        }

        if signed_in {
            banner_actions = banner_actions.child(skinned_button(
                "t3k/det-fav",
                theme,
                &s.assets,
                if favorited {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some(if favorited { "ui-heart-filled" } else { "ui-heart" }),
                Some(if favorited {
                    tr("common.favourited")
                } else {
                    tr("common.favourite")
                }),
                None,
                30.0,
                11.0,
                s.client.ext.t3k_favorites_pending.contains(&tone.id),
                move |s| s.proto.toggle_tone3000_favorite(&mut s.client, &fav_tid),
            ));
        }

        banner_actions = banner_actions.child(skinned_button(
            "t3k/det-web",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-external"),
            Some("Tone3000"),
            None,
            30.0,
            11.0,
            false,
            move |s| s.proto.open_url(&tone_url),
        ));
        banner_actions
    });

    let show_cover_tile = s.viewport[0] >= 640.0;
    let cover_tile = if show_cover_tile {
        let art = if let Some(px) = s.assets.remote_image(&tone.thumbnail_url, 360.0) {
            el().size(164.0, 164.0).pixels_fit(&px, SurfaceFit::Fill)
        } else {
            el().size(164.0, 164.0)
                .center()
                .fill(set_alpha(theme.accent(), 0.22))
                .child(
                    text(tone_initials(&tone.title))
                        .font(theme.title_font(42.0))
                        .color(argb(0xAAFFFFFF)),
                )
        };
        el().size(164.0, 164.0)
            .radius(10.0)
            .clip_rounded(10.0)
            .border(1.0, argb(0x44FFFFFF))
            .child(art)
    } else {
        el()
    };

    let hero_banner = el()
        .w_full()
        .h(banner_h)
        .radius(12.0)
        .clip_rounded(12.0)
        .border(1.0, theme.border())
        .child(banner_bg)
        .child(banner_scrim)
        .child(
            row()
                .w_full()
                .h(banner_h)
                .padding(18.0)
                .gap(18.0)
                .center_y()
                .child(cover_tile)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .gap(8.0)
                        .child(facts)
                        .child(spacer())
                        .child(
                            text(tone.title.as_str())
                                .font(theme.title_font(20.0))
                                .color(argb(0xFFFFFFFF))
                                .truncate(),
                        )
                        .child(
                            row()
                                .gap(10.0)
                                .center_y()
                                .child(creator_avatar(s, theme, &tone.creator_avatar_url, &cr_label, 22.0))
                                .child(
                                    row()
                                        .key("t3k/det-creator")
                                        .gap(4.0)
                                        .center_y()
                                        .px(6.0)
                                        .py(2.0)
                                        .radius(5.0)
                                        .hover_fill(argb(0x28FFFFFF))
                                        .cursor(Cursor::Pointer)
                                        .on_press(move |s: &mut AppState| {
                                            browse_creator(s, cr_user.clone(), cr_label.clone())
                                        })
                                        .child(
                                            text(creator_label(tone))
                                                .font(theme.ui_font(12.0, 600.0))
                                                .color(argb(0xFFFFFFFF)),
                                        )
                                        .child(if tone.creator_verified {
                                            icon_el(&s.assets, "ui-verified", 12.0, theme.accent())
                                        } else {
                                            el()
                                        }),
                                )
                                .child(
                                    text(tr_args(
                                        "tone3000.downloadsFavourites",
                                        &[
                                            ("downloads", &format_thousands(tone.downloads)),
                                            ("favorites", &format_thousands(tone.favorites)),
                                        ],
                                    ))
                                    .font(theme.ui_font(11.0, 500.0))
                                    .color(argb(0xCCFFFFFF)),
                                ),
                        )
                        .child(banner_actions),
                ),
        );

    let (detail_columns, related_rows) =
        detail_body::build_detail_columns_and_related(s, theme, tone, is_ir, rtype, &owned_index, owned_ids, sel_count);
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(14.0)
        .child(row().w_full().center_y().gap(8.0).child(skinned_button(
            "t3k/back",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-prev"),
            Some(&back_label),
            None,
            28.0,
            11.0,
            false,
            |s| {
                s.tones_t3k_selected_models.clear();
                s.t3k_desc_expanded = false;

                if let Some(prev) = s.client.ext.t3k_tone_stack.pop() {
                    let tid = prev.id.clone();

                    for m in &prev.models {
                        if !m.download_url.is_empty() {
                            s.tones_t3k_selected_models.insert(m.id.clone());
                        }
                    }

                    s.client.ext.t3k_selected_tone = Some(prev.clone());
                    s.proto.fetch_tone3000_tone_rows(&mut s.client, &prev);

                    if prev.models.is_empty() {
                        s.client.ext.t3k_models_loading_for = tid.clone();
                        s.client.ext.t3k_models_pending.insert(tid.clone(), 2);
                        s.proto.fetch_tone3000_models(&tid);
                    }
                } else {
                    s.client.ext.t3k_selected_tone = None;
                }
            },
        )))
        .child(hero_banner)
        .child(detail_columns)
        .child(related_rows)
}
