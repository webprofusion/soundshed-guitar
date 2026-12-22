use super::*;

pub(crate) fn build_audio_search_view(s: &AppState, theme: &Theme) -> El {
    let gear_opts = [
        ("all", tr("tone3000.allNamGear")),
        ("amp", tr("common.amps")),
        ("amp-cab", tr("tone3000.fullRigsAmpCab")),
        ("pedal", tr("common.pedalsFx")),
        ("outboard", tr("tone3000.preampsOutboard")),
    ];
    let cur_g = s.client.ext.t3k_audio_gear.as_str();
    let cur_g_label = gear_opts
        .iter()
        .find(|(v, _)| *v == cur_g)
        .map(|(_, l)| *l)
        .unwrap_or(tr("tone3000.allNamGear"));
    let gear_dd = dropdown(
        "t3k/audio-gear",
        s,
        theme,
        cur_g_label,
        Some(170.0),
        28.0,
        gear_opts
            .iter()
            .map(|(v, l)| DropdownItem::new(*l, *v == cur_g))
            .collect(),
        move |s, i| {
            let val = gear_opts.get(i).map(|(v, _)| *v).unwrap_or("all");
            s.client.ext.t3k_audio_gear = val.to_string();

            if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
            }
        },
    );

    let verified_on = s.client.ext.t3k_audio_verified_only;
    let has_seed = s.client.ext.t3k_audio_seed_model.is_some();

    let header_card = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            if let Some((seed_tone, seed_model)) = &s.client.ext.t3k_audio_seed_model {
                row()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(7.0)
                    .fill(theme.accent_tint())
                    .border(1.0, set_alpha(theme.accent(), 0.5))
                    .child(icon_el(&s.assets, "ui-waveform", 14.0, theme.accent()))
                    .child(
                        text(tr_args(
                            "tone3000.matchingA2CapturesSimilarTo",
                            &[("title", &seed_tone.title), ("name", &seed_model.name)],
                        ))
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(skinned_button(
                        "t3k/audio-clear-seed",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        Some(tr("common.clear")),
                        None,
                        24.0,
                        10.0,
                        false,
                        |s| {
                            s.client.ext.t3k_audio_req_seq = s.client.ext.t3k_audio_req_seq.wrapping_add(1);
                            s.client.ext.t3k_audio_loading = false;
                            s.client.ext.t3k_audio_pending_wav.clear();
                            s.client.ext.t3k_audio_seed_model = None;
                            s.client.ext.t3k_audio_results.clear();
                            s.client.ext.t3k_audio_status.clear();
                            s.client.ext.t3k_audio_error.clear();
                        },
                    ))
            } else {
                col()
                    .w_full()
                    .padding(14.0)
                    .gap(6.0)
                    .items_center()
                    .radius(8.0)
                    .fill(set_alpha(theme.text(), 0.03))
                    .border(1.0, theme.border_medium())
                    .child(icon_el(&s.assets, "ui-waveform", 22.0, theme.accent()))
                    .child(
                        text(tr("tone3000.tone2vecSimilaritySearchA2Nam"))
                            .font(theme.title_font(13.5))
                            .color(theme.text()),
                    )
                    .child(
                        text(tr("tone3000.openAnyA2NamCapture"))
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.text_secondary())
                            .w_full()
                            .wrap(),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .pt(4.0)
                            .center_y()
                            .child(
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .h(28.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.border())
                                    .child(
                                        text_input(&s.t3k_audio_file_path, theme.ui_font(11.0, 400.0))
                                            .single_line()
                                            .label(tr("tone3000.audioFilePath"))
                                            .placeholder(tr("tone3000.pathToAudioFileWav"), theme.text_muted())
                                            .color(theme.text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.t3k_audio_file_path)
                                            .on_submit(|s: &mut AppState, _tx| {
                                                let p = s.t3k_audio_file_path.text.trim().to_string();

                                                if !p.is_empty() && std::path::Path::new(&p).exists() {
                                                    let name = std::path::Path::new(&p)
                                                        .file_name()
                                                        .map(|n| n.to_string_lossy().into_owned())
                                                        .unwrap_or_else(|| p.clone());
                                                    s.client.ext.t3k_audio_source_label = format!(
                                                        "{name} ({:.1}s–{:.1}s)",
                                                        s.t3k_audio_start_sec, s.t3k_audio_end_sec
                                                    );
                                                    s.proto.fetch_tone3000_similar_audio_clip(
                                                        &mut s.client,
                                                        &p,
                                                        s.t3k_audio_start_sec,
                                                        s.t3k_audio_end_sec,
                                                    );
                                                } else {
                                                    s.client.set_toast(tr("tone3000.audioFileNotFoundEnter"));
                                                }
                                            }),
                                    ),
                            )
                            .child(skinned_button(
                                "t3k/aud-browse",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                Some("ui-folder"),
                                Some(tr("common.browse")),
                                None,
                                28.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto
                                        .send("browseTone3000AudioFile", json!({ "requestId": "t3k-audio" }));
                                },
                            ))
                            .child(
                                text(tr_args(
                                    "tone3000.snippetSS",
                                    &[
                                        ("start", &format!("{:.1}", s.t3k_audio_start_sec)),
                                        ("end", &format!("{:.1}", s.t3k_audio_end_sec)),
                                    ],
                                ))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                            )
                            .child(skinned_button(
                                "t3k/aud-s-",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.start")),
                                None,
                                24.0,
                                9.5,
                                s.t3k_audio_start_sec <= 0.0,
                                |s| {
                                    s.t3k_audio_start_sec = (s.t3k_audio_start_sec - 1.0).max(0.0);
                                },
                            ))
                            .child(skinned_button(
                                "t3k/aud-s+",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.start2")),
                                None,
                                24.0,
                                9.5,
                                false,
                                |s| {
                                    s.t3k_audio_start_sec =
                                        (s.t3k_audio_start_sec + 1.0).min((s.t3k_audio_end_sec - 1.0).max(0.0));
                                },
                            ))
                            .child(skinned_button(
                                "t3k/aud-e-",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.end")),
                                None,
                                24.0,
                                9.5,
                                s.t3k_audio_end_sec <= s.t3k_audio_start_sec + 1.0,
                                |s| {
                                    s.t3k_audio_end_sec = (s.t3k_audio_end_sec - 1.0).max(s.t3k_audio_start_sec + 1.0);
                                },
                            ))
                            .child(skinned_button(
                                "t3k/aud-e+",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.end2")),
                                None,
                                24.0,
                                9.5,
                                false,
                                |s| {
                                    s.t3k_audio_end_sec = (s.t3k_audio_end_sec + 1.0).min(120.0);
                                },
                            )),
                    )
            },
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    text(tr("common.gear"))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text_secondary()),
                )
                .child(gear_dd)
                .child(skinned_button(
                    "t3k/audio-verified",
                    theme,
                    &s.assets,
                    if verified_on {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some(if verified_on { "ui-check" } else { "ui-verified" }),
                    Some(tr("tone3000.verifiedCreatorsOnly")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.client.ext.t3k_audio_verified_only = !s.client.ext.t3k_audio_verified_only;

                        if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                            s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
                        } else {
                            let p = s.t3k_audio_file_path.text.trim().to_string();

                            if !p.is_empty() && std::path::Path::new(&p).exists() {
                                s.proto.fetch_tone3000_similar_audio_clip(
                                    &mut s.client,
                                    &p,
                                    s.t3k_audio_start_sec,
                                    s.t3k_audio_end_sec,
                                );
                            }
                        }
                    },
                ))
                .child(spacer())
                .child(skinned_button(
                    "t3k/audio-run",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-search"),
                    Some(tr("tone3000.findMatchingTones")),
                    None,
                    28.0,
                    11.0,
                    (!has_seed && s.t3k_audio_file_path.text.trim().is_empty()) || s.client.ext.t3k_audio_loading,
                    |s| {
                        if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                            s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
                        } else {
                            let p = s.t3k_audio_file_path.text.trim().to_string();

                            if !p.is_empty() && std::path::Path::new(&p).exists() {
                                s.proto.fetch_tone3000_similar_audio_clip(
                                    &mut s.client,
                                    &p,
                                    s.t3k_audio_start_sec,
                                    s.t3k_audio_end_sec,
                                );
                            } else {
                                s.client.set_toast(tr("tone3000.audioFileNotFoundEnter"));
                            }
                        }
                    },
                )),
        )
        .child(if !s.client.ext.t3k_audio_error.is_empty() {
            text(s.client.ext.t3k_audio_error.as_str())
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.warning())
        } else if !s.client.ext.t3k_audio_status.is_empty() {
            text(s.client.ext.t3k_audio_status.as_str())
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_secondary())
        } else {
            el()
        });

    let mut results_col = col().w_full().gap(8.0);

    if s.client.ext.t3k_audio_loading {
        results_col = results_col.child(
            el().w_full().py(32.0).center().child(
                text(tr("tone3000.searchingTone2vecIndex"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    } else {
        for (idx, item) in s.client.ext.t3k_audio_results.iter().enumerate() {
            let pct = (item.score * 100.0).clamp(0.0, 100.0).round() as i32;
            let tone_open = item.tone.clone();
            let tone_imp = item.tone.clone();
            let model_imp = crate::model_ext::Tone3000Model {
                id: item.model_id.clone(),
                name: item.model_name.clone(),
                download_url: item.download_url.clone(),
                size_label: item.size_label.clone(),
                architecture: item.architecture.clone(),
            };
            let murl = item.download_url.clone();
            let mname = item.model_name.clone();
            let mid = item.model_id.clone();
            let creator = item.tone.creator.clone();
            let gear = item.tone.gear.clone();
            let keep_as_sim = crate::model_ext::tone3000_preview_keep_as(&item.tone, &model_imp, "nam");
            let thumb = if let Some(px) = s.assets.remote_image(&item.tone.thumbnail_url, 128.0) {
                el().size(48.0, 48.0)
                    .radius(7.0)
                    .clip_rounded(7.0)
                    .child(el().size(48.0, 48.0).pixels_fit(&px, SurfaceFit::Fill))
            } else {
                el().size(48.0, 48.0)
                    .radius(7.0)
                    .center()
                    .fill(set_alpha(theme.text(), 0.07))
                    .child(
                        text(tone_initials(&item.tone.title))
                            .font(theme.ui_font(12.0, 700.0))
                            .color(theme.text_muted()),
                    )
            };
            results_col = results_col.child(
                row()
                    .key(format!("t3k/sim/{idx}/{}", item.model_id))
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(9.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| open_tone_detail(s, tone_open.clone(), false))
                    .child(thumb)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(item.tone.title.as_str())
                                    .font(theme.title_font(13.0))
                                    .color(theme.text())
                                    .truncate(),
                            )
                            .child(
                                text(tr_args(
                                    "tone3000.by2",
                                    &[
                                        ("modelName", &item.model_name),
                                        ("tone", &creator_label(&item.tone)),
                                        ("gear", &describe_t3k_gear(&item.tone.gear)),
                                    ],
                                ))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_muted())
                                .truncate(),
                            ),
                    )
                    .child(
                        el().px(8.0)
                            .py(3.0)
                            .radius(12.0)
                            .fill(theme.accent_tint())
                            .border(1.0, set_alpha(theme.accent(), 0.5))
                            .child(
                                text(tr_args("tone3000.match2", &[("pct", &pct)]))
                                    .font(theme.ui_font(10.0, 700.0))
                                    .color(theme.accent()),
                            ),
                    )
                    .child(skinned_button(
                        &format!("t3k/sim-prev/{}", item.model_id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.preview")),
                        None,
                        26.0,
                        10.5,
                        murl.is_empty(),
                        move |s| {
                            let nid = compat_node_id(s, "nam");

                            if nid.is_empty() {
                                s.client
                                    .set_toast(tr_args("tone3000.addAnAmpNamTo", &[("mname", &mname)]));
                                return;
                            }

                            s.client.ext.t3k_preview_active = true;
                            s.client.ext.t3k_preview_loading = true;
                            s.client.ext.t3k_preview_node_id = nid.clone();
                            s.client.ext.t3k_preview_name = mname.clone();
                            s.proto.send(
                                "previewRemoteResource",
                                json!({
                                    "resourceType": "nam",
                                    "tempResourceId": format!("preview:tone3000:{mid}"),
                                    "nodeId": nid,
                                    "resourceIndex": 0,
                                    "url": murl,
                                    "name": mname,
                                    "source": "tone3000",
                                    "sourceId": mid,
                                    "creator": creator,
                                    "gear": gear,
                                    "keepAs": keep_as_sim,
                                }),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.downloadingPreviewing", &[("mname", &mname)]));
                        },
                    ))
                    .child(skinned_button(
                        &format!("t3k/sim-imp/{}", item.model_id),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-download"),
                        Some(tr("common.import2")),
                        None,
                        26.0,
                        10.5,
                        item.download_url.is_empty(),
                        move |s| {
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(
                                    &tone_imp,
                                    &model_imp,
                                    "nam",
                                    &format!("t3k-imp-{}", model_imp.id),
                                ),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.importing", &[("name", &model_imp.name)]));
                        },
                    )),
            );
        }
    }

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(12.0)
        .child(header_card)
        .child(results_col)
}

// ── Tone Detail Page (`core/ui/ts/tone3000TonePage.ts`) ────────────────────────
