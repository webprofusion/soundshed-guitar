use super::*;

/// Community Pack Detail Modal (shows presets in pack with per-item Preview/Install & Install Full Pack).
pub fn build_ts_pack_detail_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pd) = &s.client.ext.community_pack_detail else {
        return el();
    };
    let pid = pd.id.clone();
    let title = pd.title.clone();
    let mut items_col = col().w_full().gap(6.0);

    if pd.loading {
        items_col = items_col.child(
            text(tr("tones.loadingPackContents"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text_muted()),
        );
    } else if !pd.error.is_empty() {
        items_col = items_col.child(
            text(tr_args("tones.failedToLoadPack", &[("error", &pd.error)]))
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.error()),
        );
    } else if pd.items.is_empty() {
        items_col = items_col.child(
            text(tr("tones.noIndividualItemsListedClick"))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_muted()),
        );
    } else {
        let installed_index = crate::model_ext::InstalledToneSharing::build(
            s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
            &s.client.preset_list,
        );

        for it in &pd.items {
            let iid_p = it.item_id.clone();
            let t_p = it.title.clone();
            let iid_i = it.item_id.clone();
            let t_i = it.title.clone();
            let seed_item = crate::ui::preset_details::community_item_from_pack_entry(
                &it.item_id,
                &it.title,
                &it.description,
                &pd.creator_name,
            );
            let installed = installed_index.contains("item", &it.item_id);
            items_col = items_col.child(
                row()
                    .key(format!("tspd/it/{}", it.item_id))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                row()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        el().px(5.0)
                                            .py(1.0)
                                            .radius(3.0)
                                            .fill(set_alpha(theme.modal_text(), 0.08))
                                            .child(
                                                text(tr_upper("common.preset"))
                                                    .font(theme.ui_font(8.0, 700.0).tracking(0.5))
                                                    .color(theme.modal_text_muted()),
                                            ),
                                    )
                                    .child(
                                        text(it.title.as_str())
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.modal_text())
                                            .truncate(),
                                    )
                                    .child(if installed {
                                        el().px(5.0)
                                            .py(1.0)
                                            .radius(4.0)
                                            .fill(set_alpha(theme.success(), 0.16))
                                            .child(
                                                text(tr("common.installed"))
                                                    .font(theme.ui_font(9.0, 700.0))
                                                    .color(theme.success()),
                                            )
                                    } else {
                                        el()
                                    }),
                            )
                            .child(if !it.description.is_empty() {
                                text(it.description.as_str())
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.modal_text_muted())
                                    .truncate()
                            } else {
                                el()
                            }),
                    )
                    .child(skinned_button(
                        &format!("tspd/det/{}", it.item_id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-eye"),
                        Some(tr("common.details")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.open_community_item_detail(seed_item.clone());
                        },
                    ))
                    .child(skinned_button(
                        &format!("tspd/prev/{}", it.item_id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.preview")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.start_community_preview(&iid_p, &t_p);
                        },
                    ))
                    .child(skinned_button(
                        &format!("tspd/inst/{}", it.item_id),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-save"),
                        Some(tr("common.install")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.proto
                                .send("installCommunityItem", json!({ "itemId": iid_i, "title": t_i }));
                            s.client.set_toast(tr_args("tones.installing", &[("titleInst", &t_i)]));
                        },
                    )),
            );
        }
    }

    let pack_count = if !pd.items.is_empty() {
        pd.items.len()
    } else {
        pd.preset_count
    };
    let hero_bg = (!pd.thumbnail_url.is_empty())
        .then(|| s.assets.remote_image(&pd.thumbnail_url, 640.0))
        .flatten();
    let share_url_hero = format!("{}{pid}", app_config::LINK_TONE_SHARING_PACK);
    let hero_content = col()
        .w_full()
        .padding(14.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(argb(0xFF8F77FF), 0.35))
                        .child(
                            text(tr_upper("common.pack"))
                                .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                                .color(argb(0xFFEAE5FF)),
                        ),
                )
                .children((pack_count > 0).then(|| {
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.modal_text(), 0.14))
                        .child(
                            text(tr_args("mixer.presets", &[("count", &pack_count)]).to_uppercase())
                                .font(theme.ui_font(8.5, 700.0).tracking(0.5))
                                .color(if hero_bg.is_some() {
                                    argb(0xFFE6E8F0)
                                } else {
                                    theme.modal_text_secondary()
                                }),
                        )
                }))
                .child(spacer())
                .child(
                    skinned_button(
                        "tspd/hero-share",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-share"),
                        None,
                        Some(24.0),
                        24.0,
                        11.5,
                        false,
                        move |s| {
                            copy_text_to_clipboard(&share_url_hero);
                            s.client.set_toast(tr("toneSharing.packShareLinkCopiedTo"));
                        },
                    )
                    .help(tr("common.sharePack")),
                )
                .child(
                    skinned_button(
                        "tspd/x",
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
                            s.client.ext.community_pack_detail = None;
                        },
                    )
                    .help(tr("common.close")),
                ),
        )
        .child(
            text(pd.title.as_str())
                .font(theme.title_font(16.0))
                .color(if hero_bg.is_some() {
                    argb(0xFFF6F7FB)
                } else {
                    theme.modal_text()
                })
                .truncate(),
        )
        .child(
            text(tr_args("common.by", &[("author", &pd.creator_name)]))
                .font(theme.ui_font(10.5, 500.0))
                .color(if hero_bg.is_some() {
                    argb(0xCCCFD4E2)
                } else {
                    theme.modal_text_muted()
                }),
        );
    let hero = if let Some(bg) = hero_bg {
        el().w_full()
            .h(112.0)
            .radius(8.0)
            .clip_rounded(8.0)
            .border(1.0, theme.modal_border())
            .child(
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .pixels_fit(&bg, SurfaceFit::Fill),
            )
            .child(el().absolute(0.0, 0.0).w_full().h_full().fill(argb(0xA60C0E14)))
            .child(hero_content)
    } else {
        el().w_full()
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(hero_content)
    };

    let card = col()
        .key("ts-pack/card")
        .w(s.fit_w(560.0))
        .max_h(s.fit_h((s.viewport[1] - 64.0).clamp(320.0, 620.0)))
        .padding(16.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(hero)
        .child(if s.client.ext.t3k_oauth.status != "connected" {
            row()
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.info_col(), 0.12))
                .border(1.0, set_alpha(theme.info_col(), 0.35))
                .child(
                    text(tr("tones.tipConnectTone3000InSettings"))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.info_col()),
                )
        } else {
            el()
        })
        .child(if !pd.description.is_empty() {
            text(pd.description.as_str())
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary())
        } else {
            el()
        })
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(items_col),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child({
                    let share_url = format!("{}{pid}", app_config::LINK_TONE_SHARING_PACK);
                    skinned_button(
                        "tspd/share",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-share"),
                        Some(tr("common.sharePack")),
                        None,
                        28.0,
                        10.5,
                        false,
                        move |s| {
                            copy_text_to_clipboard(&share_url);
                            s.client.set_toast(tr("toneSharing.packShareLinkCopiedTo"));
                        },
                    )
                })
                .child(spacer())
                .child(skinned_button(
                    "tspd/close",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.client.ext.community_pack_detail = None;
                    },
                ))
                .child(skinned_button(
                    "tspd/inst-all",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("tones.installFullPack")),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        s.proto
                            .send("installCommunityPack", json!({ "packId": pid, "title": title }));
                        s.client
                            .set_toast(tr_args("tones.downloadingInstallingPack", &[("titleInst", &title)]));
                        s.client.ext.community_pack_detail = None;
                    },
                )),
        );

    el().key("ts-pack/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.client.ext.community_pack_detail = None)
        .child(card)
}
