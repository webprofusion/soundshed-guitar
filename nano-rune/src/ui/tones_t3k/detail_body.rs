use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_detail_columns_and_related(
    s: &AppState,
    theme: &Theme,
    tone: &Tone3000Tone,
    is_ir: bool,
    rtype: &'static str,
    owned_index: &T3kOwnedIndex,
    owned_ids: &std::collections::HashSet<String>,
    sel_count: usize,
) -> (El, El) {
    let stack_detail = s.viewport[0] < 840.0;

    // Left column: About this tone + Captured gear + Tags + License
    let desc_raw = tone.description.trim();
    let long_desc = desc_raw.len() > 280;
    let desc_shown = if long_desc && !s.t3k_desc_expanded {
        let mut end = 280;

        while !desc_raw.is_char_boundary(end) && end > 0 {
            end -= 1;
        }

        format!("{}…", &desc_raw[..end])
    } else {
        desc_raw.to_string()
    };

    let mut about_card = col()
        .w(if stack_detail { f32::INFINITY } else { 310.0 })
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            text(tr("tone3000.aboutThisTone"))
                .font(theme.title_font(13.5))
                .color(theme.text()),
        );

    if desc_raw.is_empty() {
        about_card = about_card.child(
            text(tr("tone3000.theCreatorHasNotWritten"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        );
    } else {
        about_card = about_card.child(
            text(desc_shown)
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_secondary())
                .w_full()
                .wrap(),
        );

        if long_desc {
            about_card = about_card.child(
                el().key("t3k/desc-more")
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| s.t3k_desc_expanded = !s.t3k_desc_expanded)
                    .child(
                        text(if s.t3k_desc_expanded {
                            tr("common.showLess")
                        } else {
                            tr("common.showMore")
                        })
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent()),
                    ),
            );
        }
    }

    if !tone.makes.is_empty() {
        about_card = about_card.child(
            text(tr_upper("common.capturedGear"))
                .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                .color(theme.text_muted()),
        );
        let mut chips = row().w_full().gap(5.0).flex_wrap();

        for mk in &tone.makes {
            let q = mk.clone();
            let g = tone.gear.clone();
            chips = chips.child(
                el().key(format!("t3k/mk/{mk}"))
                    .px(8.0)
                    .py(3.0)
                    .radius(12.0)
                    .fill(set_alpha(theme.text(), 0.07))
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| search_for(s, q.clone(), g.clone()))
                    .child(text(mk.as_str()).font(theme.ui_font(10.0, 500.0)).color(theme.text())),
            );
        }

        about_card = about_card.child(chips);
    }

    if !tone.tags.is_empty() {
        about_card = about_card.child(
            text(tr_upper("common.tags"))
                .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                .color(theme.text_muted()),
        );
        let mut chips = row().w_full().gap(5.0).flex_wrap();

        for tg in &tone.tags {
            let q = tg.clone();
            let g = tone.gear.clone();
            chips = chips.child(
                el().key(format!("t3k/tg/{tg}"))
                    .px(8.0)
                    .py(3.0)
                    .radius(12.0)
                    .fill(set_alpha(theme.text(), 0.06))
                    .hover_fill(theme.accent_tint())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| search_for(s, q.clone(), g.clone()))
                    .child(
                        text(format!("#{tg}"))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }

        about_card = about_card.child(chips);
    }

    if !tone.license.is_empty() {
        about_card = about_card.child(
            text(tr_args(
                "tone3000.license",
                &[("license", &tone.license.to_uppercase())],
            ))
            .font(theme.ui_font(10.0, 500.0))
            .color(theme.text_muted()),
        );
    }

    // Right column: Models / IRs list with All / None, checkboxes, owned check, Find similar, Preview, Import
    let all_ids: Vec<String> = tone
        .models
        .iter()
        .filter(|m| !m.download_url.is_empty())
        .map(|m| m.id.clone())
        .collect();
    let models_head = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(if is_ir { tr("common.irs") } else { tr("common.models") })
                .font(theme.title_font(13.5))
                .color(theme.text()),
        )
        .child(if !tone.models.is_empty() {
            text(tr_args(
                "common.ofSelected",
                &[("count", &sel_count), ("total", &tone.models.len())],
            ))
            .font(theme.ui_font(10.5, 500.0))
            .color(theme.text_muted())
        } else {
            el()
        })
        .child(spacer())
        .child(if tone.models.len() > 1 {
            row()
                .gap(6.0)
                .child(skinned_button(
                    "t3k/sel-all",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.all")),
                    None,
                    22.0,
                    10.0,
                    false,
                    move |s| {
                        for id in &all_ids {
                            s.tones_t3k_selected_models.insert(id.clone());
                        }
                    },
                ))
                .child(skinned_button(
                    "t3k/sel-none",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.none")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.tones_t3k_selected_models.clear();
                    },
                ))
        } else {
            el()
        });

    let mut models_list = col().w_full().gap(6.0);

    if tone.models.is_empty() {
        models_list = models_list.child(
            text(if s.client.ext.t3k_models_loading_for == tone.id {
                tr("tone3000.loadingModelsFromTone3000")
            } else {
                tr("tone3000.thisToneHasNoDownloadable")
            })
            .font(theme.ui_font(11.5, 500.0))
            .color(theme.text_muted()),
        );
    } else {
        for m in &tone.models {
            let mname = m.name.clone();
            let mid = m.id.clone();
            let mid_chk = m.id.clone();
            let murl = m.download_url.clone();
            let creator = tone.creator.clone();
            let gear = tone.gear.clone();
            let mname2 = mname.clone();
            let murl2 = murl.clone();
            let mid2 = mid.clone();
            let tone_one = tone.clone();
            let model_one = m.clone();
            let tone_sim = tone.clone();
            let model_sim = m.clone();
            let keep_as_det = crate::model_ext::tone3000_preview_keep_as(tone, m, rtype);
            let checked = s.tones_t3k_selected_models.contains(&m.id);
            let is_owned = owned_ids.contains(&m.id);
            let arch_txt = if !m.architecture.is_empty() {
                m.architecture.clone()
            } else {
                tone.architecture.clone()
            };
            let is_a2 = arch_txt.eq_ignore_ascii_case("A2") || arch_txt == "2";
            let facts_txt = [
                arch_txt.clone(),
                if m.size_label.is_empty() || m.size_label.eq_ignore_ascii_case("custom") {
                    String::new()
                } else {
                    m.size_label.clone()
                },
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

            models_list = models_list.child(
                row()
                    .key(format!("t3k/m/{}", m.id))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(if checked {
                        theme.accent_tint()
                    } else {
                        set_alpha(theme.text(), 0.03)
                    })
                    .border(
                        1.0,
                        if checked {
                            set_alpha(theme.accent(), 0.7)
                        } else {
                            theme.border()
                        },
                    )
                    .child(skinned_button(
                        &format!("t3k/chk/{}", m.id),
                        theme,
                        &s.assets,
                        if checked { ButtonLook::Active } else { ButtonLook::Edged },
                        if checked { Some("ui-check") } else { None },
                        None,
                        Some(20.0),
                        20.0,
                        10.0,
                        murl.is_empty(),
                        move |s| {
                            if s.tones_t3k_selected_models.contains(&mid_chk) {
                                s.tones_t3k_selected_models.remove(&mid_chk);
                            } else {
                                s.tones_t3k_selected_models.insert(mid_chk.clone());
                            }
                        },
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(
                                        text(m.name.as_str())
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.text())
                                            .truncate(),
                                    )
                                    .child(if is_owned {
                                        text("✓")
                                            .font(theme.ui_font(11.0, 700.0))
                                            .color(theme.success())
                                            .help(tr("tone3000.alreadyInYourLibrary"))
                                    } else {
                                        el()
                                    }),
                            )
                            .child(if !facts_txt.is_empty() {
                                text(facts_txt)
                                    .font(theme.ui_font(9.5, 500.0))
                                    .color(theme.text_muted())
                            } else {
                                el()
                            }),
                    )
                    .child(if !is_ir && is_a2 {
                        skinned_button(
                            &format!("t3k/sim-m/{}", m.id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-waveform"),
                            Some(tr("common.findSimilar")),
                            None,
                            24.0,
                            9.5,
                            false,
                            move |s| {
                                s.client.ext.t3k_selected_tone = None;
                                s.client.ext.t3k_tone_stack.clear();
                                s.tones_t3k_mode = crate::app_state::T3kMode::Audio;
                                s.proto
                                    .fetch_tone3000_similar_model(&mut s.client, &tone_sim, &model_sim);
                            },
                        )
                    } else {
                        el()
                    })
                    .child(skinned_button(
                        &format!("t3k/prev/{}", m.id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.preview")),
                        None,
                        24.0,
                        10.0,
                        murl.is_empty(),
                        move |s| {
                            let nid = compat_node_id(s, rtype);

                            if nid.is_empty() {
                                let slot = if rtype.eq_ignore_ascii_case("ir") {
                                    tr("tone3000.aCabIr")
                                } else {
                                    tr("tone3000.anAmpNam")
                                };
                                s.client.set_toast(tr_args(
                                    "tone3000.addToTheChainTo",
                                    &[("slot", &slot), ("mname", &mname)],
                                ));
                                return;
                            }

                            s.client.ext.t3k_preview_active = true;
                            s.client.ext.t3k_preview_loading = true;
                            s.client.ext.t3k_preview_node_id = nid.clone();
                            s.client.ext.t3k_preview_name = mname.clone();
                            s.proto.send(
                                "previewRemoteResource",
                                json!({
                                    "resourceType": rtype,
                                    "tempResourceId": format!("preview:tone3000:{mid}"),
                                    "nodeId": nid,
                                    "resourceIndex": 0,
                                    "url": murl,
                                    "name": mname,
                                    "source": "tone3000",
                                    "sourceId": mid,
                                    "creator": creator,
                                    "gear": gear,
                                    "keepAs": keep_as_det,
                                }),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.downloadingPreviewing", &[("mname", &mname)]));
                        },
                    ))
                    .child(skinned_button(
                        &format!("t3k/imp/{}", m.id),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-download"),
                        Some(tr("common.import2")),
                        None,
                        24.0,
                        10.0,
                        murl2.is_empty(),
                        move |s| {
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(
                                    &tone_one,
                                    &model_one,
                                    rtype,
                                    &format!("t3k-imp-{mid2}"),
                                ),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.downloadingImporting", &[("mname2", &mname2)]));
                        },
                    )),
            );
        }
    }

    let models_card = col()
        .w(if stack_detail { f32::INFINITY } else { 0.0 })
        .grow(if stack_detail { 0.0 } else { 1.0 })
        .min_w(0.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(models_head)
        .child(models_list);

    // Bottom related strips: "More from <creator>" and "Similar tones" (scrollable up to 12 items)
    let mut related_rows = col().w_full().gap(16.0);

    if !s.client.ext.t3k_creator_more_tones.is_empty() {
        let cr_u = tone.creator.clone();
        let cr_l = creator_label(tone);
        let mut strip = row().w_full().gap(10.0).scroll_x();

        for t in s.client.ext.t3k_creator_more_tones.iter().take(12) {
            strip = strip.child(build_result_card(s, theme, t, owned_index, true, "more", true));
        }

        related_rows = related_rows.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(creator_avatar(s, theme, &tone.creator_avatar_url, &cr_l, 22.0))
                        .child(
                            text(tr_args("common.moreFrom", &[("label", &cr_l)]))
                                .font(theme.title_font(14.5))
                                .color(theme.text()),
                        )
                        .child(spacer())
                        .child(
                            el().key("t3k/more-cr-all")
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| browse_creator(s, cr_u.clone(), cr_l.clone()))
                                .child(
                                    text(tr("common.seeAll"))
                                        .font(theme.ui_font(11.0, 600.0))
                                        .color(theme.accent()),
                                ),
                        ),
                )
                .child(strip),
        );
    }

    if !s.client.ext.t3k_similar_tones.is_empty() {
        let sim_q = s.client.ext.t3k_similar_query.clone();
        let sim_g = tone.gear.clone();
        let sim_lbl = s.client.ext.t3k_similar_label.clone();
        let mut strip = row().w_full().gap(10.0).scroll_x();

        for t in s.client.ext.t3k_similar_tones.iter().take(12) {
            strip = strip.child(build_result_card(s, theme, t, owned_index, true, "sim", true));
        }

        related_rows = related_rows.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(tr("common.similarTones"))
                                .font(theme.title_font(14.5))
                                .color(theme.text()),
                        )
                        .child(if !sim_lbl.is_empty() {
                            text(sim_lbl).font(theme.ui_font(11.0, 500.0)).color(theme.text_muted())
                        } else {
                            el()
                        })
                        .child(spacer())
                        .child(
                            el().key("t3k/sim-all")
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| search_for(s, sim_q.clone(), sim_g.clone()))
                                .child(
                                    text(tr("common.seeAll"))
                                        .font(theme.ui_font(11.0, 600.0))
                                        .color(theme.accent()),
                                ),
                        ),
                )
                .child(strip),
        );
    }

    let detail_columns = if stack_detail {
        col().w_full().gap(14.0).child(models_card).child(about_card)
    } else {
        row()
            .w_full()
            .gap(14.0)
            .items_start()
            .child(about_card)
            .child(models_card)
    };

    (detail_columns, related_rows)
}
