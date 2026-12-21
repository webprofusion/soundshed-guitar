use super::*;

/// Publish Active Preset to Community Tone Sharing modal.
pub fn build_ts_publish_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_publish_modal_open {
        return el();
    }

    let pub_st = &s.client.ext.community_publish;
    let busy = matches!(pub_st.step.as_str(), "building" | "uploading" | "publishing");

    let active_summary = s.client.active_preset.as_ref().map(|p| p.name.clone());

    let status_banner = match pub_st.step.as_str() {
        "building" | "uploading" | "publishing" => {
            let msg = match pub_st.step.as_str() {
                "building" => tr("tones.buildingPresetArchiveOnEngine"),
                "uploading" => tr("tones.uploadingPresetArchiveToTone"),
                _ => tr("tones.publishingItem"),
            };

            row()
                .w_full()
                .px(12.0)
                .py(10.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.55))
                .child(icon_el(&s.assets, "ui-upload", 14.0, theme.accent()))
                .child(
                    text(msg)
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.accent())
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
        }
        "done" => row()
            .w_full()
            .px(12.0)
            .py(10.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(set_alpha(theme.success(), 0.14))
            .border(1.0, set_alpha(theme.success(), 0.6))
            .child(icon_el(&s.assets, "ui-check", 14.0, theme.success()))
            .child(
                text(tr_args(
                    "tones.publishedSuccessfullyItemId",
                    &[("publishedItemId", &pub_st.published_item_id)],
                ))
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.success())
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
            ),
        "error" => row()
            .w_full()
            .px(12.0)
            .py(10.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(set_alpha(theme.error(), 0.14))
            .border(1.0, set_alpha(theme.error(), 0.6))
            .child(icon_el(&s.assets, "ui-close", 14.0, theme.error()))
            .child(
                text(tr_args("common.error2", &[("message", &pub_st.error)]))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(theme.error())
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            ),
        _ => el(),
    };

    let header = row()
        .w_full()
        .px(20.0)
        .py(14.0)
        .gap(12.0)
        .center_y()
        .fill(theme.modal_bg_raised())
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(tr("common.publishPreset"))
                        .font(theme.title_font(15.5))
                        .color(theme.modal_text()),
                )
                .child(
                    text(match &active_summary {
                        Some(pname) if !pname.is_empty() => pname.clone(),
                        _ => tr("presets.publishPresetToToneSharing").to_string(),
                    })
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.modal_text_secondary())
                    .truncate(),
                ),
        )
        .child(skinned_button(
            "tsp/x",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-close"),
            None,
            Some(26.0),
            26.0,
            12.0,
            false,
            |s| {
                s.ts_publish_modal_open = false;
            },
        ));

    let my_packs: Vec<(String, String)> = if !s.client.ext.community_my_packs.is_empty() {
        s.client.ext.community_my_packs.clone()
    } else {
        s.client
            .ext
            .community_items
            .iter()
            .filter(|p| {
                p.item_type == "pack"
                    && s.client
                        .ext
                        .community_user
                        .as_ref()
                        .is_some_and(|u| p.creator_name == u.display_name || p.creator_name == u.handle)
            })
            .map(|p| (p.id.clone(), p.title.clone()))
            .collect()
    };

    let pack_section = {
        let mut opts = vec![crate::app_state::DropdownItem::new(
            tr("tones.noPack"),
            s.ts_publish_pack_id.is_empty(),
        )];
        let mut cur_lbl = tr("tones.noPack").to_string();
        let mut ids = vec![String::new()];

        for (pid, ptitle) in my_packs {
            let active = s.ts_publish_pack_id == pid;

            if active {
                cur_lbl = ptitle.clone();
            }

            opts.push(crate::app_state::DropdownItem::new(ptitle, active));
            ids.push(pid);
        }

        col()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(
                text(tr("tones.addToPackOptional"))
                    .font(theme.ui_font(10.0, 700.0))
                    .color(theme.modal_text_secondary()),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .flex_wrap()
                    .child(skinned_button(
                        "tsp/new-pack",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("toneSharing.newPack")),
                        None,
                        30.0,
                        11.0,
                        busy,
                        |s| {
                            s.ts_pack_edit_id.clear();
                            s.ts_pack_title = crate::text_field::TextEdit::new("");
                            s.ts_pack_desc = crate::text_field::TextEdit::new("");
                            s.ts_pack_modal_open = true;
                        },
                    ))
                    .child(crate::ui::widgets::dropdown(
                        "tsp/pack",
                        s,
                        theme,
                        &cur_lbl,
                        Some(260.0),
                        30.0,
                        opts,
                        move |s, idx| {
                            if let Some(pid) = ids.get(idx) {
                                s.ts_publish_pack_id = pid.clone();
                            }
                        },
                    )),
            )
    };

    let selected_tag_count = s.ts_publish_selected_tags.len();
    let body = col()
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(14.0)
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text(tr_upper("common.title"))
                        .font(theme.ui_font(10.0, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_publish_title, theme.ui_font(12.5, 500.0))
                                .single_line()
                                .label(tr("tones.presetTitle"))
                                .placeholder(tr("toneSharing.myHeavyRhythm"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_publish_title),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text(tr_upper("common.description"))
                        .font(theme.ui_font(10.0, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    col()
                        .w_full()
                        .min_h(76.0)
                        .px(10.0)
                        .py(8.0)
                        .radius(7.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_publish_desc, theme.ui_font(12.0, 400.0))
                                .label(tr("common.description"))
                                .placeholder(tr("tones.describeYourTonePickupGuitar"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .w_full()
                                .min_h(58.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_publish_desc),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr_upper("common.tags"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(spacer())
                        .child(if selected_tag_count > 0 {
                            text(format!("{selected_tag_count}"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.accent())
                        } else {
                            el()
                        }),
                )
                .child({
                    let mut chips = row().w_full().gap(6.0).flex_wrap();

                    for tg in ui_shared::STANDARD_PRESET_TAGS {
                        let on = s.ts_publish_selected_tags.iter().any(|t| t.eq_ignore_ascii_case(tg));
                        let tg_c = tg.to_string();
                        chips = chips.child(
                            row()
                                .key(format!("tsp/tag/{tg}"))
                                .role("button")
                                .focusable(true)
                                .h(26.0)
                                .px(10.0)
                                .center()
                                .radius(999.0)
                                .fill(if on {
                                    theme.accent_tint()
                                } else {
                                    theme.modal_bg_raised()
                                })
                                .border(1.0, if on { theme.accent() } else { theme.modal_border() })
                                .hover_border(theme.accent())
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| {
                                    if s.ts_publish_selected_tags.iter().any(|t| t.eq_ignore_ascii_case(&tg_c)) {
                                        s.ts_publish_selected_tags.retain(|t| !t.eq_ignore_ascii_case(&tg_c));
                                    } else {
                                        s.ts_publish_selected_tags.push(tg_c.clone());
                                    }
                                })
                                .child(
                                    text(*tg)
                                        .font(theme.ui_font(10.5, if on { 600.0 } else { 500.0 }))
                                        .color(if on {
                                            theme.accent()
                                        } else {
                                            theme.modal_text_secondary()
                                        }),
                                ),
                        );
                    }

                    chips
                }),
        )
        .child(pack_section)
        .child(if s.client.ext.community_consent_accepted == Some(false) {
            row()
                .w_full()
                .px(12.0)
                .py(10.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .fill(set_alpha(theme.warning(), 0.14))
                .border(1.0, theme.warning())
                .child(
                    text(tr("tones.publishingSharesYourPresetUnder"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(skinned_button(
                    "tsp/consent",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(tr("tones.acceptCc0")),
                    None,
                    28.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.tone_sharing_action(json!({ "action": "acceptConsent" }));
                    },
                ))
        } else {
            el()
        })
        .child(status_banner);

    let footer = row()
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(8.0)
        .center_y()
        .justify_end()
        .fill(theme.modal_bg_raised())
        .child(skinned_button(
            "tsp/cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.cancel")),
            None,
            30.0,
            11.5,
            false,
            |s| {
                s.ts_publish_modal_open = false;
            },
        ))
        .child(skinned_button(
            "tsp/go",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-share"),
            Some(if busy {
                tr("tones.publishing")
            } else {
                tr("tones.publishNow")
            }),
            None,
            30.0,
            11.5,
            busy || pub_st.step == "done"
                || s.ts_publish_title.text.trim().is_empty()
                || s.client.ext.community_consent_accepted != Some(true),
            |s| {
                // Once per opening: a second press while it runs, or after, would publish a
                // second copy.
                if !matches!(s.client.ext.community_publish.step.as_str(), "" | "error") {
                    return;
                }

                let pid = s.client.active_preset_id.clone();
                let title = s.ts_publish_title.text.trim().to_string();
                let desc = s.ts_publish_desc.text.trim().to_string();
                let tags = s.ts_publish_selected_tags.clone();
                let pack_id = s.ts_publish_pack_id.clone();
                s.proto
                    .ts_begin_publish(&mut s.client, &pid, &title, &desc, tags, &pack_id);
            },
        ));

    let card = col()
        .key("ts-pub/card")
        .w(s.fit_w(540.0))
        .h(s.fit_h(600.0))
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, crate::theme::argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(body),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(footer);

    el().key("ts-pub/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0xB3000000))
        .on_press(|s: &mut AppState| s.ts_publish_modal_open = false)
        .child(card)
}
