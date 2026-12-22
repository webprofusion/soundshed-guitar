use super::*;

pub(super) fn build_community_item_card(
    s: &AppState,
    theme: &Theme,
    installed_lookup: &InstalledToneSharing,
    item: &crate::model_ext::CommunityItem,
) -> El {
    let is_pack = item.kind.eq_ignore_ascii_case("pack");
    let already_installed = !item.installed && installed_lookup.contains(&item.kind, &item.id);
    let is_previewing =
        !s.client.ext.previewing_community_item_id.is_empty() && s.client.ext.previewing_community_item_id == item.id;
    let accent = if is_pack {
        argb(0xFF8F77FF)
    } else {
        id_accent_color(&item.id)
    };
    let iid = item.id.clone();
    let title = item.title.clone();
    let item_for_click = item.clone();
    let item_for_view = item.clone();

    let type_label = if is_pack {
        "pack".to_string()
    } else if !item.item_type.is_empty() {
        item.item_type.clone()
    } else {
        "preset".to_string()
    };
    // Match feed.ts:120 — hide redundant "preset" chip on normal presets; show only on packs/other types
    let show_type_chip = !type_label.trim().eq_ignore_ascii_case("preset");

    let creator_handle_fmt = if item.creator_handle.trim().is_empty() {
        String::new()
    } else if item.creator_handle.starts_with('@') {
        item.creator_handle.clone()
    } else {
        format!("@{}", item.creator_handle.trim())
    };
    let creator_line =
        if !item.creator_name.is_empty() && !creator_handle_fmt.is_empty() && item.creator_name != creator_handle_fmt {
            format!("{} ({creator_handle_fmt})", item.creator_name)
        } else if !item.creator_name.is_empty() {
            item.creator_name.clone()
        } else {
            creator_handle_fmt.clone()
        };

    // Filter out literal "preset" tag like getToneSharingDisplayTags()
    let display_tags: Vec<&String> = item
        .tags
        .iter()
        .filter(|t| !t.trim().eq_ignore_ascii_case("preset"))
        .take(4)
        .collect();

    // Compact WebView-style icon action bar (feed.ts:168-199)
    let mut action_btns = row().gap(5.0).center_y();

    if item.installed {
        let id_un = item.id.clone();
        let title_un = title.clone();
        let pcount = item.preset_count;
        action_btns = action_btns.child(
            skinned_button(
                &format!("com/uninst/{}", item.id),
                theme,
                &s.assets,
                ButtonLook::Unsaved,
                Some("ui-trash"),
                None,
                Some(28.0),
                26.0,
                11.0,
                false,
                move |s| {
                    let msg = tr_args(
                        "toneSharing.deleteInstalledPackPresetsIn",
                        &[
                            ("title", &title_un),
                            ("presetCount", &pcount),
                            ("resourceCount", &0usize),
                            ("archiveLine", &""),
                        ],
                    );
                    s.ask_confirm(
                        tr("toneSharing.deleteInstalledPack"),
                        msg,
                        tr("tones.uninstall"),
                        ConfirmAction::UninstallCommunityPack(id_un.clone(), title_un.clone()),
                    );
                },
            )
            .help(tr("tones.uninstall")),
        );
    } else {
        // View details icon button
        action_btns = action_btns.child(
            skinned_button(
                &format!("com/view/{}", item.id),
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-eye"),
                None,
                Some(28.0),
                26.0,
                11.0,
                false,
                move |s| {
                    if item_for_view.kind.eq_ignore_ascii_case("pack") {
                        s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_view);
                    } else {
                        s.open_community_item_detail(item_for_view.clone());
                    }
                },
            )
            .help(if is_pack {
                tr("common.openPack")
            } else {
                tr("common.viewPresetDetails")
            }),
        );

        // Preview button (presets only)
        if !is_pack {
            let id_prev = iid.clone();
            let title_prev = title.clone();
            action_btns = action_btns.child(
                skinned_button(
                    &format!("com/prev/{}", item.id),
                    theme,
                    &s.assets,
                    if is_previewing {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-play"),
                    None,
                    Some(28.0),
                    26.0,
                    11.0,
                    false,
                    move |s| {
                        s.start_community_preview(&id_prev, &title_prev);
                        s.client
                            .set_toast(tr_args("tones.downloadingPreviewFor", &[("titlePrev", &title_prev)]));
                    },
                )
                .help(if is_previewing {
                    tr("common.previewingPreset")
                } else {
                    tr("common.previewPreset")
                }),
            );
        }

        // Download / Installed button
        if already_installed {
            action_btns = action_btns.child(
                skinned_button(
                    &format!("com/installed/{}", item.id),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-check"),
                    None,
                    Some(28.0),
                    26.0,
                    11.0,
                    true,
                    |_s| {},
                )
                .help(if is_pack {
                    tr("toneSharing.packAlreadyInstalled")
                } else {
                    tr("toneSharing.presetAlreadyInstalled")
                }),
            );
        } else {
            let id_inst = iid.clone();
            let title_inst = title.clone();
            action_btns = action_btns.child(
                skinned_button(
                    &format!("com/inst/{}", item.id),
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-download"),
                    None,
                    Some(28.0),
                    26.0,
                    11.0,
                    false,
                    move |s| {
                        if is_pack {
                            s.proto.send(
                                "installCommunityPack",
                                json!({ "packId": id_inst, "title": title_inst }),
                            );
                            s.client.set_toast(tr_args(
                                "tones.downloadingInstallingPack",
                                &[("titleInst", &title_inst)],
                            ));
                        } else {
                            s.proto.send(
                                "installCommunityItem",
                                json!({ "itemId": id_inst, "title": title_inst }),
                            );
                            s.client
                                .set_toast(tr_args("tones.installing", &[("titleInst", &title_inst)]));
                        }
                    },
                )
                .help(if is_pack {
                    tr("common.downloadPack")
                } else {
                    tr("common.downloadPreset")
                }),
            );
        }

        // Share link button — copies share link to clipboard (matching WebView)
        let id_open = item.id.clone();
        action_btns = action_btns.child(
            skinned_button(
                &format!("com/open/{}", item.id),
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-share"),
                None,
                Some(28.0),
                26.0,
                11.0,
                false,
                move |s| {
                    let segment = if is_pack { "pack" } else { "item" };
                    let url = format!("{}{segment}/{id_open}", app_config::LINK_TONE_SHARING_SHARE);
                    copy_text_to_clipboard(&url);
                    s.client.set_toast(if is_pack {
                        tr("toneSharing.packShareLinkCopiedTo")
                    } else {
                        tr("toneSharing.shareLinkCopiedToClipboard")
                    });
                },
            )
            .help(if is_pack {
                tr("common.sharePack")
            } else {
                tr("common.sharePreset")
            }),
        );

        if s.tones_community_section == CommunitySection::MyContent && is_pack {
            let id_ed = item.id.clone();
            let title_ed = title.clone();
            let desc_ed = item.description.clone();
            action_btns = action_btns.child(
                skinned_button(
                    &format!("com/edit-pk/{}", item.id),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-pencil"),
                    None,
                    Some(28.0),
                    26.0,
                    11.0,
                    false,
                    move |s| {
                        s.ts_pack_edit_id = id_ed.clone();
                        s.ts_pack_title = crate::text_field::TextEdit::new(&title_ed);
                        s.ts_pack_desc = crate::text_field::TextEdit::new(&desc_ed);
                        s.ts_pack_modal_open = true;
                    },
                )
                .help(tr("toneSharing.editPack")),
            );
        }

        if s.tones_community_section == CommunitySection::MyContent {
            let id_del = item.id.clone();
            let title_del = title.clone();
            action_btns = action_btns.child(
                skinned_button(
                    &format!("com/del/{}", item.id),
                    theme,
                    &s.assets,
                    ButtonLook::Unsaved,
                    Some("ui-trash"),
                    None,
                    Some(28.0),
                    26.0,
                    11.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("tones.deletePublishedTone"),
                            tr_args("tones.permanentlyDeleteFromToneSharing", &[("titleDel", &title_del)]),
                            tr("common.delete"),
                            ConfirmAction::DeleteCommunityItem(id_del.clone()),
                        );
                    },
                )
                .help(tr("common.delete")),
            );
        }
    }

    let avatar_el = if !item.creator_avatar_url.is_empty() {
        if let Some(px) = s.assets.remote_image(&item.creator_avatar_url, 48.0) {
            el().size(18.0, 18.0)
                .radius(9.0)
                .clip_rounded(9.0)
                .child(el().size(18.0, 18.0).pixels_fit(&px, SurfaceFit::Fill))
        } else {
            el()
        }
    } else {
        el()
    };

    let mod_status = item.moderation_status.trim().to_lowercase();
    let show_mod = !mod_status.is_empty() && mod_status != "approved";

    if s.tones_community_list_view {
        // Crisp single-line list mode (matching feed.ts `.tone-sharing-feed--list`)
        let row_r = theme.corner(8.0);
        row()
            .key(format!("com/item/{}", item.id))
            .w_full()
            .h(46.0)
            .px(12.0)
            .gap(10.0)
            .center_y()
            .radius(row_r)
            .clip_rounded(row_r)
            .fill(theme.card())
            .border(1.0, if is_previewing { theme.accent() } else { theme.border() })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                if item_for_click.kind.eq_ignore_ascii_case("pack") {
                    s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_click);
                } else {
                    s.open_community_item_detail(item_for_click.clone());
                }
            })
            .child(
                text(item.title.as_str())
                    .font(theme.title_font(12.5))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(if show_type_chip {
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(accent, 0.18))
                    .child(text(type_label).font(theme.ui_font(9.0, 600.0)).color(accent))
            } else {
                el()
            })
            .child(if !is_pack {
                text(tr_args(
                    "common.downloads",
                    &[("count", &format_compact_count(item.downloads))],
                ))
                .font(theme.ui_font(10.0, 500.0))
                .color(theme.text_muted())
            } else if item.preset_count > 0 {
                text(tr_args("mixer.presets", &[("count", &item.preset_count)]))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted())
            } else {
                el()
            })
            .child(
                row().w(130.0).gap(5.0).center_y().child(avatar_el).child(
                    text(creator_line.as_str())
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_secondary())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
            )
            .child(action_btns)
    } else {
        // Card grid mode (matching feed.ts `.tone-sharing-card-item` + `.tone-sharing-pack-hero`)
        let pack_bg = if is_pack && !item.thumbnail_url.is_empty() {
            s.assets.remote_image(&item.thumbnail_url, 380.0)
        } else {
            None
        };
        let is_hero = pack_bg.is_some();
        let title_col = if is_hero { argb(0xFFF6F7FB) } else { theme.text() };
        let desc_col = if is_hero {
            argb(0xDDD6D8E4)
        } else {
            theme.text_secondary()
        };
        let muted_col = if is_hero { argb(0xBBAFB4C6) } else { theme.text_muted() };

        let mut meta_chips = row().gap(6.0).center_y().flex_wrap();

        if show_type_chip {
            meta_chips = meta_chips.child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(accent, if is_hero { 0.34 } else { 0.18 }))
                    .child(text(type_label).font(theme.ui_font(9.0, 600.0)).color(if is_hero {
                        argb(0xFFE6E0FF)
                    } else {
                        accent
                    })),
            );
        }

        if !is_pack {
            meta_chips = meta_chips.child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.06))
                    .child(
                        text(tr_args(
                            "common.downloads",
                            &[("count", &format_compact_count(item.downloads))],
                        ))
                        .font(theme.ui_font(9.5, 500.0))
                        .color(theme.text_muted()),
                    ),
            );
        } else if item.preset_count > 0 {
            meta_chips = meta_chips.child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(if is_hero {
                        argb(0x55000000)
                    } else {
                        set_alpha(theme.text(), 0.06)
                    })
                    .child(
                        text(tr_args("mixer.presets", &[("count", &item.preset_count)]))
                            .font(theme.ui_font(9.5, 500.0))
                            .color(muted_col),
                    ),
            );
        }

        let mut tags_row = row().gap(4.0).flex_wrap();

        for tg in display_tags {
            let tg_c = tg.clone();
            tags_row = tags_row.child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.07))
                    .hover_fill(theme.accent_tint())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.client.ext.community_tag_filter = tg_c.clone();
                        s.client.ext.community_page = 1;
                        let sec = s.tones_community_section.wire_key();
                        let q = s.tones_community_search.text.clone();
                        s.proto.fetch_community(&mut s.client, sec, &q);
                    })
                    .child(
                        text(tg.as_str())
                            .font(theme.ui_font(9.0, 500.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }

        let body_content = col()
            .w_full()
            .grow(1.0)
            .min_h(if is_hero { 132.0 } else { 112.0 })
            .padding(12.0)
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(item.title.as_str())
                            .font(theme.title_font(13.5))
                            .color(title_col)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(if show_mod {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.warning(), 0.2))
                            .child(
                                text(mod_status.replace('_', " "))
                                    .font(theme.ui_font(8.5, 700.0))
                                    .color(theme.warning()),
                            )
                    } else {
                        el()
                    }),
            )
            .child(meta_chips)
            .child(if !item.description.trim().is_empty() {
                let summary: String = {
                    let d = item
                        .description
                        .trim()
                        .replace('\n', " ")
                        .replace('→', " → ")
                        .replace("->", " → ");
                    let chars: Vec<char> = d.chars().collect();

                    if chars.len() > 86 {
                        let cut = chars[..84].iter().collect::<String>();
                        format!("{}…", cut.trim_end())
                    } else {
                        d
                    }
                };
                text(summary)
                    .font(theme.ui_font(11.0, 400.0))
                    .color(desc_col)
                    .w_full()
                    .wrap()
            } else {
                el()
            })
            .child(spacer())
            .child(tags_row)
            .child(if !creator_line.is_empty() || !item.creator_avatar_url.is_empty() {
                row().w_full().pt(2.0).center_y().gap(6.0).child(avatar_el).child(
                    text(creator_line.as_str())
                        .font(theme.ui_font(10.0, 500.0))
                        .color(muted_col)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
            } else {
                el()
            });

        let body_block = if let Some(px) = pack_bg {
            // Full-bleed pack cover with dark scrim overlay (matching .tone-sharing-pack-hero)
            el().w_full()
                .grow(1.0)
                .child(
                    el().absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .pixels_fit(&px, SurfaceFit::Fill),
                )
                .child(el().absolute(0.0, 0.0).w_full().h_full().fill(argb(0xB80A0C12)))
                .child(body_content)
        } else {
            body_content
        };

        // Dedicated bordered footer action bar (matching .tone-sharing-card-item-actions)
        let footer_bar = col().w_full().child(el().w_full().h(1.0).fill(theme.border())).child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .center_y()
                .justify_end()
                .fill(set_alpha(theme.text(), 0.025))
                .child(action_btns),
        );

        let card_r = theme.corner(10.0);
        col()
            .key(format!("com/item/{}", item.id))
            .grow(1.0)
            .min_w(0.0)
            .radius(card_r)
            .clip_rounded(card_r)
            .fill(theme.card())
            .border(
                if is_previewing { 1.5 } else { 1.0 },
                if is_previewing { theme.accent() } else { theme.border() },
            )
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                if item_for_click.kind.eq_ignore_ascii_case("pack") {
                    s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_click);
                } else {
                    s.open_community_item_detail(item_for_click.clone());
                }
            })
            .child(body_block)
            .child(footer_bar)
    }
}
