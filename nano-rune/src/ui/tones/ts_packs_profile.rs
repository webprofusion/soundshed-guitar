use super::*;

/// Create / Edit Tone Sharing Pack modal.
pub fn build_ts_pack_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_pack_modal_open {
        return el();
    }

    let editing = !s.ts_pack_edit_id.is_empty();
    let my_published_presets: Vec<&crate::model_ext::CommunityItem> = s
        .client
        .ext
        .community_items
        .iter()
        .filter(|i| !i.kind.eq_ignore_ascii_case("pack"))
        .take(12)
        .collect();
    let mut presets_list = col().w_full().gap(4.0);

    if my_published_presets.is_empty() {
        presets_list = presets_list.child(
            text(tr("toneSharing.noPublishedPresetsYetPublish"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .wrap(),
        );
    } else {
        for item in my_published_presets {
            presets_list = presets_list.child(
                row()
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(item.title.as_str())
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            );
        }
    }

    let card = col()
        .key("ts-pk-ed/card")
        .w(s.fit_w(520.0))
        .h(s.fit_h(520.0))
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(if editing {
                        tr("common.editPack")
                    } else {
                        tr("common.createPack")
                    })
                    .font(theme.title_font(14.5))
                    .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "tspk/x",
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
                        s.ts_pack_modal_open = false;
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(
                            text(tr_upper("common.packTitle"))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(
                            row()
                                .w_full()
                                .h(30.0)
                                .px(8.0)
                                .center_y()
                                .radius(6.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text_input(&s.ts_pack_title, theme.ui_font(12.0, 500.0))
                                        .single_line()
                                        .label(tr("common.packTitle"))
                                        .placeholder("e.g. Modern Metal Collection", theme.modal_text_muted())
                                        .color(theme.modal_text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .autofocus()
                                        .on_edit(|s: &mut AppState| &mut s.ts_pack_title),
                                ),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(
                            text(tr_upper("common.description"))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(
                            el().w_full()
                                .h(72.0)
                                .px(8.0)
                                .py(6.0)
                                .radius(6.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text_input(&s.ts_pack_desc, theme.ui_font(11.5, 400.0))
                                        .label(tr("tones.packDescription"))
                                        .placeholder(tr("tones.whatTonesAreIncludedIn"), theme.modal_text_muted())
                                        .color(theme.modal_text())
                                        .w_full()
                                        .h_full()
                                        .on_edit(|s: &mut AppState| &mut s.ts_pack_desc),
                                ),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(
                            text(tr_upper("app.packImageOptional"))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .child(skinned_button(
                                    "tspk/choose-img",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Edged,
                                    None,
                                    Some(tr("engine.choosePackImage")),
                                    None,
                                    26.0,
                                    10.5,
                                    false,
                                    |s| {
                                        s.proto.tone_sharing_action(json!({ "action": "choosePackImage" }));
                                    },
                                ))
                                .child(
                                    text(tr("engine.packImagesTakePngJpeg"))
                                        .font(theme.ui_font(10.0, 400.0))
                                        .color(theme.modal_text_muted())
                                        .truncate()
                                        .grow(1.0)
                                        .min_w(0.0),
                                ),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(
                            text(tr_upper("toneSharing.myPresetsOnToneSharing"))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(presets_list),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "tspk/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.ts_pack_modal_open = false;
                    },
                ))
                .child(skinned_button(
                    "tspk/draft",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.saveDraft")),
                    None,
                    28.0,
                    11.0,
                    s.ts_pack_title.text.trim().is_empty() || s.client.ext.community_pack_save_busy,
                    |s| {
                        if s.client.ext.community_pack_save_busy {
                            return;
                        }

                        let id = s.ts_pack_edit_id.clone();
                        let title = s.ts_pack_title.text.trim().to_string();
                        let desc = s.ts_pack_desc.text.trim().to_string();
                        s.client.ext.community_pack_save_busy = true;
                        s.client.ext.community_pack_saved_close = false;
                        s.proto.ts_save_pack_with_status(&id, &title, &desc, false);
                        s.client.set_toast(tr_args("tones.savingPack", &[("title", &title)]));
                    },
                ))
                .child(skinned_button(
                    "tspk/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-upload"),
                    Some(tr("common.publishPack")),
                    None,
                    28.0,
                    11.0,
                    s.ts_pack_title.text.trim().is_empty() || s.client.ext.community_pack_save_busy,
                    |s| {
                        if s.client.ext.community_pack_save_busy {
                            return;
                        }

                        let id = s.ts_pack_edit_id.clone();
                        let title = s.ts_pack_title.text.trim().to_string();
                        let desc = s.ts_pack_desc.text.trim().to_string();
                        s.client.ext.community_pack_save_busy = true;
                        s.client.ext.community_pack_saved_close = false;
                        s.proto.ts_save_pack_with_status(&id, &title, &desc, true);
                        s.client.set_toast(tr_args("tones.savingPack", &[("title", &title)]));
                    },
                )),
        );
    el().key("ts-pk-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_pack_modal_open = false)
        .child(card)
}

/// Tone Sharing Creator Profile Edit modal.
pub fn build_ts_profile_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_profile_modal_open {
        return el();
    }

    let card = col()
        .key("ts-prof/card")
        .w(s.fit_w(420.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("tones.creatorProfile"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "tsprof/x",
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
                        s.ts_profile_modal_open = false;
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.creatorName"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_profile_name, theme.ui_font(12.0, 500.0))
                                .single_line()
                                .label(tr("common.creatorName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.ts_profile_name),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.bio"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_profile_bio, theme.ui_font(12.0, 400.0))
                                .single_line()
                                .label(tr("tones.creatorBio"))
                                .placeholder(tr("tones.guitarsAmpsGenresYouPlay"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_profile_bio),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(skinned_button(
                    "tsprof/signout",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-external"),
                    Some(tr("common.signOut")),
                    None,
                    28.0,
                    10.5,
                    false,
                    |s| {
                        s.ts_profile_modal_open = false;
                        s.proto.ts_auth_logout(&mut s.client);
                    },
                ))
                .child(spacer())
                .child(skinned_button(
                    "tsprof/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.ts_profile_modal_open = false;
                    },
                ))
                .child(skinned_button(
                    "tsprof/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveProfile")),
                    None,
                    28.0,
                    11.0,
                    s.ts_profile_name.text.trim().is_empty() || s.client.ext.community_profile_save_busy,
                    |s| {
                        if s.client.ext.community_profile_save_busy {
                            return;
                        }

                        let name = s.ts_profile_name.text.trim().to_string();
                        let bio = s.ts_profile_bio.text.trim().to_string();
                        s.client.ext.community_profile_save_busy = true;
                        s.client.ext.community_profile_saved_close = false;
                        s.proto.ts_update_profile(&name, &bio);
                    },
                )),
        );
    el().key("ts-prof/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_profile_modal_open = false)
        .child(card)
}
