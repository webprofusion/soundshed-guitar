#![allow(dead_code)]

use crate::app_state::{AppState, ConfirmAction, DropdownItem, PendingPresetAction, PresetFilter};
use crate::model::Page;
use crate::model_ext::InstalledToneSharing;
use crate::theme::{Theme, set_alpha};
use crate::ui::setlist;
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, pill_tab, pill_tab_with, segmented, skinned_button};
use rune::{Color, Cursor, El, Key, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Full 4-tab WebView Tones Panel (`sharing-panel.html` + `tones-local-presets.html` + `tones-tone3000.html` + `tones-models.html`):
/// 0 = Community Presets, 1 = Your Presets (+ Setlist Builder), 2 = TONE3000, 3 = Library (Models & IRs).
pub fn build_tones_page(s: &AppState, theme: &Theme) -> El {
    let on_tab = |idx: usize| {
        move |s: &mut AppState| {
            s.tones_tab = idx;
            if idx == 0 && s.client.ext.community_items.is_empty() && !s.client.ext.community_loading {
                let sec = match s.tones_community_section {
                    1 => "packs",
                    2 => "installed",
                    3 => "mine",
                    _ => "items",
                };
                let q = s.tones_community_search.text.clone();
                s.proto.fetch_community(&mut s.client, sec, &q);
            } else if idx == 2 && s.client.ext.t3k_tones.is_empty() && !s.client.ext.t3k_loading {
                let q = s.tones_t3k_search.text.clone();
                let sort = s.tones_t3k_sort.clone();
                let cat = s.tones_t3k_category.clone();
                s.proto.fetch_tone3000(&mut s.client, "discover", &q, &sort, &cat);
            } else if idx == 3 {
                s.proto.send("getLocalIndexStatus", json!({}));
                s.client.ext.local_index.last_query_sig.clear();
            }
        }
    };
    let tab_btn = |idx: usize, label: &'static str| pill_tab(&format!("tones/tab/{idx}"), theme, label, s.tones_tab == idx, on_tab(idx));
    // The TONE3000 tab shows the TONE3000 wordmark, as in the WebView.
    let t3k_tab = || {
        let logo = match s.assets.image_sized("images/icons/tone3000-logo.svg", 90.0, 2.0) {
            Some(px) => el().w(84.0).h(13.0).pixels_fit(&px, SurfaceFit::Fit).label("TONE3000"),
            None => text("TONE3000").font(theme.ui_font(12.5, 700.0)).color(theme.text_secondary()),
        };
        pill_tab_with("tones/tab/2", theme, logo, s.tones_tab == 2, on_tab(2))
    };

    let show_community = s.client.ext.feature_enabled("toneSharing");
    let show_t3k = s.client.ext.feature_enabled("tone3000");

    let mut tab_bar = row()
        .w_full()
        .h(46.0)
        .px(24.0)
        .pt(10.0)
        .gap(6.0)
        .center_y();
    if show_community {
        tab_bar = tab_bar.child(tab_btn(0, "Community Presets"));
    }
    tab_bar = tab_bar.child(tab_btn(1, "Your Presets"));
    if show_t3k {
        tab_bar = tab_bar.child(t3k_tab());
    }
    // Always keep Library (Models & IRs) accessible (matching WebView Tones panel)
    tab_bar = tab_bar.child(tab_btn(3, "Library"));
    tab_bar = tab_bar
        .child(spacer())
        .child(if !s.client.ext.previewing_community_title.is_empty() {
            row()
                .px(10.0)
                .py(4.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.accent_tint())
                .border(1.0, theme.accent())
                .child(text(format!("Previewing: {}", s.client.ext.previewing_community_title)).font(theme.ui_font(10.5, 600.0)).color(theme.accent()))
                .child(skinned_button("tones/stop-prev", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(18.0), 18.0, 9.0, false, |s| {
                    s.client.ext.previewing_community_title.clear();
                    // Put back the preset loaded before the preview. With none remembered there is
                    // nothing to restore: reloading the active id would only reload the preview.
                    let restore = std::mem::take(&mut s.client.ext.prior_preset_before_preview);
                    if !restore.is_empty() {
                        s.proto.load_preset(&restore);
                    }
                }))
        } else if s.client.ext.t3k_preview_active {
            row()
                .px(10.0)
                .py(4.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.accent_tint())
                .border(1.0, theme.accent())
                .child(text(format!("Auditioning: {}", s.client.ext.t3k_preview_name)).font(theme.ui_font(10.5, 600.0)).color(theme.accent()))
                .child(skinned_button("tones/stop-t3k-prev", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(18.0), 18.0, 9.0, false, |s| {
                    let nid = s.client.ext.t3k_preview_node_id.clone();
                    s.client.ext.t3k_preview_active = false;
                    s.client.ext.t3k_preview_name.clear();
                    s.proto.cancel_preview_resource(&nid, 0);
                }))
        } else {
            el()
        });

    let effective_tab = match s.tones_tab {
        0 if show_community => 0,
        2 if show_t3k => 2,
        3 => 3,
        _ => 1,
    };

    let body = match effective_tab {
        0 => build_community_tab(s, theme),
        1 => build_your_presets_tab(s, theme),
        2 => build_tone3000_tab(s, theme),
        _ => build_models_library_tab(s, theme),
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(tab_bar)
        .child(row().w_full().px(24.0).pt(6.0).child(el().w_full().h(1.0).fill(theme.border_medium())))
        .child(body)
}

// ── Tab 0: Community Presets (Tone Sharing) ────────────────────────────────────

fn build_community_tab(s: &AppState, theme: &Theme) -> El {
    let nav_item = |idx: usize, label: &'static str, sec: &'static str| {
        let active = s.tones_community_section == idx;
        row()
            .key(format!("com/nav/{idx}"))
            .w_full()
            .h(34.0)
            .px(12.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.45) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_community_section = idx;
                s.client.ext.community_page = 1;
                let q = s.tones_community_search.text.clone();
                s.proto.fetch_community(&mut s.client, sec, &q);
            })
            .child(text(label).font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.text() }))
    };

    let signed_in = s.client.ext.community_user.is_some()
        || !s.client.ext.setting_str("toneSharing.sessionId", "").is_empty();
    let acct_label = if !s.client.ext.community_account_name.is_empty() {
        s.client.ext.community_account_name.as_str()
    } else if signed_in {
        "Signed In"
    } else {
        "Browse as Guest"
    };

    // sharing-panel.html: account chip, the section list, Cards | List, the share hint.
    let account_chip = if signed_in {
        col()
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .h(30.0)
                    .px(12.0)
                    .center()
                    .radius(15.0)
                    .border(1.0, theme.border_medium())
                    .child(text(acct_label).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate()),
            )
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .child(skinned_button("com/publish-open", theme, &s.assets, ButtonLook::Primary, Some("ui-share"), Some("Publish"), None, 24.0, 10.0, false, |s| {
                        open_publish_modal(s);
                    }))
                    .child(skinned_button("com/signout", theme, &s.assets, ButtonLook::Tool, None, Some("Sign Out"), None, 24.0, 10.0, false, |s| {
                        s.proto.ts_auth_logout(&mut s.client);
                    })),
            )
    } else {
        row()
            .key("com/signin-open")
            .role("button")
            .focusable(true)
            .w_full()
            .h(30.0)
            .center()
            .radius(15.0)
            .fill(theme.button_bg())
            .border(1.0, theme.border_medium())
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                s.ts_auth_modal_open = true;
                s.client.ext.community_auth_step = "email".to_string();
                s.client.ext.community_auth_error.clear();
            })
            .child(text("Sign In").font(theme.ui_font(11.5, 600.0)).color(theme.text()))
    };
    let layout_btn = |key: &'static str, icon: &'static str, label: &'static str, list: bool| {
        let active = s.tones_community_list_view == list;
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .grow(1.0)
            .h(28.0)
            .gap(6.0)
            .center()
            .radius(7.0)
            .fill(if active { theme.button_bg() } else { Color::TRANSPARENT })
            .border(1.0, if active { theme.border_medium() } else { Color::TRANSPARENT })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.tones_community_list_view = list)
            .child(icon_el(&s.assets, icon, 12.0, if active { theme.text() } else { theme.text_secondary() }))
            .child(text(label).font(theme.ui_font(11.0, 600.0)).color(if active { theme.text() } else { theme.text_secondary() }))
    };
    let sidebar = col()
        .w(220.0)
        .h_full()
        .px(24.0)
        .pr(12.0)
        .pt(14.0)
        .gap(6.0)
        .child(account_chip)
        .child(el().h(4.0))
        .child(nav_item(0, "Presets", "items"))
        .child(nav_item(1, "Packs", "packs"))
        .child(nav_item(2, "Installed", "installed"))
        .child(nav_item(3, "My Content", "mine"))
        .child(el().h(4.0))
        .child(
            row()
                .w_full()
                .padding(3.0)
                .gap(3.0)
                .radius(9.0)
                .fill(set_alpha(theme.text(), 0.04))
                .border(1.0, theme.border())
                .child(layout_btn("com/view-cards", "ui-grid", "Cards", false))
                .child(layout_btn("com/view-list", "ui-list", "List", true)),
        )
        .child(
            col()
                .w_full()
                .mt(6.0)
                .padding(10.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(text("Share a preset in 3 steps: load it, click Publish, then use Share on its card after approval.").font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary()).w_full().wrap()),
        );

    let refetch = |s: &mut AppState| {
        s.client.ext.community_page = 1;
        let sec = match s.tones_community_section {
            1 => "packs",
            2 => "installed",
            3 => "mine",
            _ => "items",
        };
        let q = s.tones_community_search.text.clone();
        s.proto.fetch_community(&mut s.client, sec, &q);
    };
    let mut tags_sorted: Vec<&str> = crate::ui::control_bar::STANDARD_PRESET_TAGS.to_vec();
    tags_sorted.sort();
    let cur_tag = s.client.ext.community_tag_filter.clone();
    let tag_cur = tags_sorted.iter().position(|t| t.eq_ignore_ascii_case(&cur_tag));
    let mut tag_items = vec![DropdownItem::new("All tags", tag_cur.is_none())];
    tag_items.extend(tags_sorted.iter().enumerate().map(|(i, t)| DropdownItem::new(*t, tag_cur == Some(i))));
    let tags_pick: Vec<String> = tags_sorted.iter().map(|t| t.to_string()).collect();
    let tags_dd = dropdown(
        "com/tags",
        s,
        theme,
        tag_cur.map(|i| tags_sorted[i]).unwrap_or("All tags"),
        Some(130.0),
        30.0,
        tag_items,
        move |s, i| {
            s.client.ext.community_tag_filter = if i == 0 { String::new() } else { tags_pick[i - 1].clone() };
            refetch(s);
        },
    );
    let toolbar = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(text("SEARCH COMMUNITY PRESETS").font(theme.ui_font(10.0, 700.0).tracking(0.6)).color(theme.text_secondary()))
        .child(
            row()
                .grow(1.0)
                .h(30.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    text_input(&s.tones_community_search, theme.ui_font(11.5, 400.0))
                        .label("Search community presets")
                        .placeholder("Name, description, creator, or tag", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_community_search)
                        .on_submit(move |s: &mut AppState, _tx| refetch(s)),
                ),
        )
        .child(tags_dd)
        .child(skinned_button("com/search-clear", theme, &s.assets, ButtonLook::Edged, None, Some("Clear"), None, 30.0, 11.0, s.tones_community_search.text.is_empty() && cur_tag.is_empty(), move |s| {
            s.tones_community_search = rune::TextEdit::new("");
            s.client.ext.community_tag_filter.clear();
            refetch(s);
        }));
    let tag_bar = el();

    let mut feed = col().w_full().gap(10.0);
    if s.client.ext.community_loading {
        feed = feed.child(el().w_full().py(40.0).center().child(text("Loading community tones…").font(theme.ui_font(12.5, 500.0)).color(theme.text_muted())));
    } else if !s.client.ext.community_error.is_empty() {
        feed = feed.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.error())
                .child(text(format!("Could not reach Tone Sharing service: {}", s.client.ext.community_error)).font(theme.ui_font(12.0, 600.0)).color(theme.error()))
                .child(text("Check your internet connection or click Refresh to retry.").font(theme.ui_font(11.0, 400.0)).color(theme.text_muted())),
        );
    } else if s.client.ext.community_items.is_empty() {
        feed = feed.child(
            col()
                .w_full()
                .py(40.0)
                .items_center()
                .gap(10.0)
                .child(text("Browse community guitar presets & packs from Soundshed Tone Sharing.").font(theme.ui_font(12.5, 500.0)).color(theme.text_secondary()))
                .child(skinned_button("com/load-now", theme, &s.assets, ButtonLook::Primary, None, Some("Load Community Feed"), None, 30.0, 11.5, false, |s| {
                    s.proto.fetch_community(&mut s.client, "items", "");
                })),
        );
    } else {
        let cols = if s.tones_community_list_view { 1 } else { 3 };
        let mut cards: Vec<El> = Vec::new();
        let installed_lookup = InstalledToneSharing::build(s.client.ext.app_settings.get("toneSharing.installedPacks"), &s.client.preset_list);
        for item in &s.client.ext.community_items {
            // In the feed, an entry already in the library: its Install is replaced by a
            // disabled "Installed" (the Installed section's own rows keep Uninstall).
            let already_installed = !item.installed && installed_lookup.contains(&item.kind, &item.id);
            let iid = item.id.clone();
            let title = item.title.clone();
            let item_for_click = item.clone();
            let rating_txt = if item.rating > 0.05 {
                format!(" · ★ {:.1}", item.rating)
            } else {
                String::new()
            };
            let fav_txt = if item.favorites > 0 {
                format!(" · ♥ {}", item.favorites)
            } else {
                String::new()
            };
            let mut tags_row = row().w_full().gap(4.0).wrap();
            for tg in item.tags.iter().take(4) {
                let tg_c = tg.clone();
                tags_row = tags_row.child(
                    el().px(5.0)
                        .py(1.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.text(), 0.07))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.client.ext.community_tag_filter = tg_c.clone();
                            s.client.ext.community_page = 1;
                            let sec = match s.tones_community_section { 1 => "packs", 2 => "installed", 3 => "mine", _ => "items" };
                            let q = s.tones_community_search.text.clone();
                            s.proto.fetch_community(&mut s.client, sec, &q);
                        })
                        .child(text(format!("#{tg}")).font(theme.ui_font(8.5, 500.0)).color(theme.text_muted())),
                );
            }
            let card = col()
                .key(format!("com/item/{}", item.id))
                .grow(1.0)
                .min_w(0.0)
                .padding(12.0)
                .gap(6.0)
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if item_for_click.kind.eq_ignore_ascii_case("pack") {
                        s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_click);
                    } else {
                        s.client.ext.community_item_detail = Some(item_for_click.clone());
                    }
                })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(text(item.title.as_str()).font(theme.title_font(13.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                        .child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(theme.accent_tint())
                                .child(text(item.kind.to_uppercase()).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                        ),
                )
                .child(text(format!("by {} · {} downloads{rating_txt}{fav_txt}", item.creator_name, item.downloads)).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                .child(if !item.description.is_empty() {
                    text(item.description.as_str()).font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary()).truncate()
                } else {
                    el()
                })
                .child(if !item.tags.is_empty() { tags_row } else { el() })
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .pt(4.0)
                        .wrap()
                        .child(if item.installed {
                            let id_un = item.id.clone();
                            let title_un = title.clone();
                            skinned_button(&format!("com/uninst/{}", item.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), Some("Uninstall"), None, 24.0, 10.5, false, move |s| {
                                s.proto.send("deleteInstalledPresetArchive", json!({ "id": id_un }));
                                // An entry from before the engine installed packs may name an archive kept on disk.
                                let archive = s
                                    .client
                                    .ext
                                    .app_settings
                                    .get("toneSharing.installedPacks")
                                    .and_then(|v| v.as_array())
                                    .and_then(|a| a.iter().find(|e| e.get("id").and_then(|x| x.as_str()) == Some(id_un.as_str())))
                                    .and_then(|e| e.get("archivePath").and_then(|x| x.as_str()))
                                    .unwrap_or("")
                                    .to_string();
                                s.proto.delete_imported_tone_sharing_pack(&archive);
                                s.client.set_toast(format!("Uninstalling {title_un}…"));
                            })
                        } else if already_installed {
                            let item_clone = item.clone();
                            let is_pack = item.kind.eq_ignore_ascii_case("pack");
                            row()
                                .gap(6.0)
                                .child(if is_pack {
                                    skinned_button(&format!("com/pack-view/{}", item.id), theme, &s.assets, ButtonLook::Edged, None, Some("View Pack"), None, 24.0, 10.0, false, move |s| {
                                        s.proto.ts_fetch_pack_detail(&mut s.client, &item_clone);
                                    })
                                } else {
                                    el()
                                })
                                .child(skinned_button(&format!("com/installed/{}", item.id), theme, &s.assets, ButtonLook::Edged, Some("ui-check"), Some(if is_pack { "Pack installed" } else { "Installed" }), None, 24.0, 10.0, true, |_s| {}))
                        } else if item.kind.eq_ignore_ascii_case("pack") {
                            let item_clone = item.clone();
                            let id_inst = iid.clone();
                            let title_inst = title.clone();
                            row()
                                .gap(6.0)
                                .child(skinned_button(&format!("com/pack-view/{}", item.id), theme, &s.assets, ButtonLook::Edged, None, Some("View Pack"), None, 24.0, 10.0, false, move |s| {
                                    s.proto.ts_fetch_pack_detail(&mut s.client, &item_clone);
                                }))
                                .child(skinned_button(&format!("com/pack-inst/{}", item.id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Install Pack"), None, 24.0, 10.0, false, move |s| {
                                    s.proto.send("installCommunityPack", json!({ "packId": id_inst, "title": title_inst }));
                                    s.client.set_toast(format!("Downloading & installing pack '{title_inst}'…"));
                                }))
                        } else {
                            let id_prev = iid.clone();
                            let title_prev = title.clone();
                            let id_inst = iid.clone();
                            let title_inst = title.clone();
                            row()
                                .gap(6.0)
                                .child(skinned_button(&format!("com/prev/{}", item.id), theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 24.0, 10.0, false, move |s| {
                                    if s.client.ext.prior_preset_before_preview.is_empty() {
                                        s.client.ext.prior_preset_before_preview = s.client.active_preset_id.clone();
                                    }
                                    s.client.ext.previewing_community_title = title_prev.clone();
                                    s.proto.send("previewCommunityItem", json!({ "itemId": id_prev, "title": title_prev }));
                                    s.client.set_toast(format!("Downloading preview for '{title_prev}'…"));
                                }))
                                .child(skinned_button(&format!("com/inst/{}", item.id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Install"), None, 24.0, 10.0, false, move |s| {
                                    s.proto.send("installCommunityItem", json!({ "itemId": id_inst, "title": title_inst }));
                                    s.client.set_toast(format!("Installing '{title_inst}'…"));
                                }))
                        })
                        .child(if s.tones_community_section == 3 && !item.installed {
                            let id_del = item.id.clone();
                            let title_del = title.clone();
                            skinned_button(&format!("com/del/{}", item.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                                s.ask_confirm(
                                    "Delete Published Tone?",
                                    format!("Permanently delete '{title_del}' from Tone Sharing?"),
                                    "Delete",
                                    ConfirmAction::DeleteCommunityItem(id_del.clone()),
                                );
                            })
                        } else {
                            el()
                        })
                        .child(skinned_button(&format!("com/open/{}", item.id), theme, &s.assets, ButtonLook::Tool, Some("ui-share"), None, Some(24.0), 24.0, 10.0, false, {
                            let id_open = item.id.clone();
                            let is_pack = item.kind.eq_ignore_ascii_case("pack");
                            move |s| {
                                let segment = if is_pack { "pack" } else { "item" };
                                s.proto.open_url(&format!("https://api-guitar.soundshed.com/share/{segment}/{id_open}"));
                            }
                        })),
                );
            cards.push(card);
        }
        let mut iter = cards.into_iter();
        loop {
            let mut r = row().w_full().gap(10.0);
            let mut n = 0;
            for _ in 0..cols {
                if let Some(c) = iter.next() {
                    r = r.child(c);
                    n += 1;
                }
            }
            if n == 0 { break; }
            for _ in n..cols { r = r.child(el().grow(1.0).min_w(0.0)); }
            feed = feed.child(r);
        }
        // Community Pagination
        if s.client.ext.community_page > 1 || s.client.ext.community_has_more {
            let p = s.client.ext.community_page.max(1);
            let has_more = s.client.ext.community_has_more;
            feed = feed.child(
                row()
                    .w_full()
                    .pt(8.0)
                    .justify_center()
                    .center_y()
                    .gap(10.0)
                    .child(skinned_button("com/prev-p", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Prev"), None, 26.0, 10.5, p <= 1, |s| {
                        s.client.ext.community_page = (s.client.ext.community_page - 1).max(1);
                        let sec = match s.tones_community_section { 1 => "packs", 2 => "installed", 3 => "mine", _ => "items" };
                        let q = s.tones_community_search.text.clone();
                        s.proto.fetch_community(&mut s.client, sec, &q);
                    }))
                    .child(text(format!("Page {p}")).font(theme.ui_font(11.0, 600.0)).color(theme.text_secondary()))
                    .child(skinned_button("com/next-p", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), Some("Next"), None, 26.0, 10.5, !has_more, |s| {
                        s.client.ext.community_page += 1;
                        let sec = match s.tones_community_section { 1 => "packs", 2 => "installed", 3 => "mine", _ => "items" };
                        let q = s.tones_community_search.text.clone();
                        s.proto.fetch_community(&mut s.client, sec, &q);
                    })),
            );
        }
    }

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(sidebar)
        .child(el().w(1.0).h_full().fill(theme.border()))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .padding(14.0)
                .gap(10.0)
                .child(toolbar)
                .child(tag_bar)
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(feed)),
        )
}

// ── Tab 1: Your Presets + Folder Tree + Setlist Builder ────────────────────────

fn find_folder_recursive<'a>(folders: &'a [crate::model_ext::PresetFolder], id: &str) -> Option<&'a crate::model_ext::PresetFolder> {
    for f in folders {
        if f.id == id {
            return Some(f);
        }
        if let Some(found) = find_folder_recursive(&f.children, id) {
            return Some(found);
        }
    }
    None
}

fn collect_folder_preset_ids<'a>(f: &'a crate::model_ext::PresetFolder, out: &mut std::collections::HashSet<&'a str>) {
    for pid in &f.preset_ids {
        out.insert(pid.as_str());
    }
    for ch in &f.children {
        collect_folder_preset_ids(ch, out);
    }
}

/// "Pack > Sub-folder" for the deepest folder holding `pid` (the WebView card subtitle).
pub fn folder_path_for(folders: &[crate::model_ext::PresetFolder], pid: &str) -> Option<String> {
    for f in folders {
        if let Some(child) = folder_path_for(&f.children, pid) {
            return Some(format!("{} > {child}", f.name));
        }
        if f.preset_ids.iter().any(|p| p == pid) {
            return Some(f.name.clone());
        }
    }
    None
}

fn build_your_presets_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_local_search.text.to_lowercase();
    let folder = s.tones_local_folder.as_str();

    let folder_set: Option<std::collections::HashSet<&str>> = if folder == "__recents__" {
        Some(s.client.ext.preset_recents.iter().map(|x| x.as_str()).collect())
    } else if folder == "__favorites__" {
        Some(s.client.favorite_preset_ids.iter().map(|x| x.as_str()).collect())
    } else if !folder.is_empty() {
        find_folder_recursive(&s.client.ext.preset_folders, folder).map(|f| {
            let mut set = std::collections::HashSet::new();
            collect_folder_preset_ids(f, &mut set);
            set
        })
    } else {
        None
    };

    let tag_filter = s.tones_local_tag_filter.to_lowercase();
    let mut all_tags_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for p in &s.client.preset_list {
        for tg in &p.tags {
            if !tg.trim().is_empty() {
                all_tags_set.insert(tg.trim().to_string());
            }
        }
    }

    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let local_filter = s.effective_preset_filter(s.tones_local_filter);
    let mut filtered: Vec<_> = s
        .client
        .preset_list
        .iter()
        .filter(|p| {
            if let Some(set) = &folder_set {
                if !set.contains(p.id.as_str()) {
                    return false;
                }
            }
            if !tag_filter.is_empty() && !p.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                return false;
            }
            if !s.client.preset_passes_source(p) && !(local_filter == PresetFilter::Favorites && (factory_on || p.source != "factory")) {
                return false;
            }
            match local_filter {
                PresetFilter::All => true,
                PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            }
        })
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();

    if folder == "__recents__" {
        filtered.sort_by_key(|p| {
            s.client
                .ext
                .preset_recents
                .iter()
                .position(|id| id == &p.id)
                .unwrap_or(usize::MAX)
        });
    } else if s.tones_local_sort_rating {
        filtered.sort_by(|a, b| {
            let ra = s.client.ext.preset_ratings.get(&a.id).copied().unwrap_or(0);
            let rb = s.client.ext.preset_ratings.get(&b.id).copied().unwrap_or(0);
            rb.cmp(&ra).then_with(|| a.name.cmp(&b.name))
        });
    } else {
        filtered.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }

    let make_fld = |id: String, name: String, count: usize, depth: usize, deletable: bool| {
        let active = s.tones_local_folder == id;
        let renaming = s.tones_local_renaming_folder.as_deref() == Some(id.as_str());
        if renaming {
            let id_save = id.clone();
            return row()
                .key(format!("tl/fld-ren/{id}"))
                .w_full()
                .h(28.0)
                .pl(10.0 + (depth as f32) * 12.0)
                .pr(4.0)
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(24.0)
                        .px(6.0)
                        .center_y()
                        .radius(4.0)
                        .fill(theme.input())
                        .border(1.0, theme.accent())
                        .child(
                            text_input(&s.tones_local_rename_edit, theme.ui_font(11.0, 500.0))
                                .label("Rename folder")
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.tones_local_rename_edit)
                                .on_submit(move |s: &mut AppState, _tx| {
                                    let nn = s.tones_local_rename_edit.text.trim().to_string();
                                    if !nn.is_empty() {
                                        s.proto.send("renamePresetFolder", json!({ "folderId": id_save, "name": nn }));
                                    }
                                    s.tones_local_renaming_folder = None;
                                })
                                .on_key(|s: &mut AppState, ev, _tx| {
                                    if ev.key == Key::Escape {
                                        s.tones_local_renaming_folder = None;
                                        true
                                    } else {
                                        false
                                    }
                                }),
                        ),
                );
        }
        let id_c = id.clone();
        let id_del = id.clone();
        let id_ren = id.clone();
        let name_ren = name.clone();
        let name_del = name.clone();
        let mut r = row()
            .key(format!("tl/fld/{id}"))
            .w_full()
            .h(34.0)
            .pl(12.0 + (depth as f32) * 14.0)
            .pr(10.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.7) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .hover_group()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_local_folder = id_c.clone();
                s.tones_presets_page = 0;
            })
            .child(text(name).font(theme.ui_font(12.0, 500.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
            .child(text(format!("{count}")).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()));
        if deletable {
            r = r
                .child(skinned_button(&format!("tl/fren/{id}"), theme, &s.assets, ButtonLook::Tool, Some("ui-pencil"), None, Some(18.0), 18.0, 8.5, false, move |s| {
                    s.tones_local_renaming_folder = Some(id_ren.clone());
                    s.tones_local_rename_edit = rune::TextEdit::new(&name_ren);
                }).help("Rename folder").group_opacity(0.0, 1.0))
                .child(skinned_button(&format!("tl/fdel/{id}"), theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(18.0), 18.0, 8.5, false, move |s| {
                    s.ask_confirm(
                        "Delete Folder?",
                        format!("Delete folder '{name_del}'? (Presets inside will remain in All Presets.)"),
                        "Delete",
                        ConfirmAction::DeleteFolder(id_del.clone()),
                    );
                }).help("Delete folder").group_opacity(0.0, 1.0));
        }
        r
    };

    let mut folder_rows: Vec<El> = Vec::new();
    fn push_folders<'a, F: Fn(String, String, usize, usize, bool) -> El>(
        folders: &'a [crate::model_ext::PresetFolder],
        depth: usize,
        make: &F,
        out: &mut Vec<El>,
    ) {
        for f in folders {
            out.push(make(f.id.clone(), f.name.clone(), f.total_preset_count(), depth, true));
            if !f.children.is_empty() {
                push_folders(&f.children, depth + 1, make, out);
            }
        }
    }
    push_folders(&s.client.ext.preset_folders, 0, &make_fld, &mut folder_rows);

    let mut folder_rail = col()
        .w(220.0)
        .h_full()
        .px(24.0)
        .pr(12.0)
        .py(10.0)
        .gap(5.0)
        .scroll(ScrollSpec::default())
        .child(make_fld("__recents__".into(), "Recents".into(), s.client.ext.preset_recents.len(), 0, false))
        .child(make_fld("__favorites__".into(), "Favourites".into(), s.client.favorite_preset_ids.len(), 0, false))
        .child(make_fld("".into(), "All Presets".into(), s.client.preset_list.len(), 0, false));

    for fr in folder_rows {
        folder_rail = folder_rail.child(fr);
    }
    folder_rail = folder_rail
        .child(el().w_full().h(1.0).my(6.0).fill(theme.border()))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(24.0)
                        .px(6.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.tones_local_new_folder, theme.ui_font(10.5, 400.0))
                                .label("New folder name")
                                .placeholder("New folder…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.tones_local_new_folder)
                                .on_submit(|s: &mut AppState, _tx| {
                                    let name = s.tones_local_new_folder.text.trim().to_string();
                                    if !name.is_empty() {
                                        s.proto.create_preset_folder(&name, "");
                                        s.tones_local_new_folder = rune::TextEdit::new("");
                                    }
                                }),
                        ),
                )
                .child(skinned_button("tl/new-fld", theme, &s.assets, ButtonLook::Edged, Some("ui-plus"), None, Some(24.0), 24.0, 10.0, s.tones_local_new_folder.text.trim().is_empty(), |s| {
                    let name = s.tones_local_new_folder.text.trim().to_string();
                    if !name.is_empty() {
                        s.proto.create_preset_folder(&name, "");
                        s.tones_local_new_folder = rune::TextEdit::new("");
                    }
                })),
        );

    let mut filters: Vec<(String, PresetFilter)> = vec![("All".into(), PresetFilter::All), ("User".into(), PresetFilter::User)];
    if factory_on {
        filters.push(("Factory".into(), PresetFilter::Factory));
    }
    let filter_labels: Vec<String> = filters.iter().map(|(l, _)| l.clone()).collect();
    let filter_vals: Vec<PresetFilter> = filters.iter().map(|(_, f)| *f).collect();
    let filter_seg = segmented(
        "tl/f",
        theme,
        &filter_labels,
        filter_vals.iter().position(|f| *f == local_filter),
        30.0,
        move |s, i| {
            s.tones_local_filter = s.choose_preset_filter(filter_vals[i]);
            s.tones_presets_page = 0;
        },
    );
    let sort_dd = dropdown(
        "tl/sort",
        s,
        theme,
        if s.tones_local_sort_rating { "Top Rated" } else { "Name A-Z" },
        Some(150.0),
        30.0,
        vec![DropdownItem::new("Name A-Z", !s.tones_local_sort_rating), DropdownItem::new("Top Rated", s.tones_local_sort_rating)],
        |s, i| s.tones_local_sort_rating = i == 1,
    );

    let toolbar = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .max_w(266.0)
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    text_input(&s.tones_local_search, theme.ui_font(12.0, 400.0))
                        .label("Search your presets")
                        .placeholder("Search presets...", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_local_search),
                ),
        )
        .child(filter_seg)
        .child(sort_dd)
        .child(text(format!("{} presets", filtered.len())).font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()));
    let setlist_row = row().w_full().child(
        skinned_button("tl/sl-toggle", theme, &s.assets, if s.tones_local_setlist_open { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Setlist"), None, 30.0, 11.0, false, |s| {
            s.tones_local_setlist_open = !s.tones_local_setlist_open;
            s.proto.set_app_setting(&mut s.client, "tones.local.setlistPanel", json!(s.tones_local_setlist_open));
        })
        .help("Show the setlist builder"),
    );

    let mut local_tag_bar = row().w_full().gap(4.0).wrap();
    if !all_tags_set.is_empty() {
        if !s.tones_local_tag_filter.is_empty() {
            local_tag_bar = local_tag_bar.child(skinned_button("tl/tag-clr", theme, &s.assets, ButtonLook::Active, Some("ui-close"), Some(&format!("#{}", s.tones_local_tag_filter)), None, 20.0, 9.0, false, |s| {
                s.tones_local_tag_filter.clear();
                s.tones_presets_page = 0;
            }));
        }
        for tg in all_tags_set.iter().take(12) {
            if tg.eq_ignore_ascii_case(&s.tones_local_tag_filter) {
                continue;
            }
            let tg_c = tg.clone();
            local_tag_bar = local_tag_bar.child(skinned_button(&format!("tl/tag/{tg}"), theme, &s.assets, ButtonLook::Tool, None, Some(&format!("#{tg}")), None, 20.0, 9.0, false, move |s| {
                s.tones_local_tag_filter = tg_c.clone();
                s.tones_presets_page = 0;
            }));
        }
    }

    const PRESET_PAGE_SIZE: usize = 48;
    let total_preset_pages = (filtered.len() + PRESET_PAGE_SIZE - 1) / PRESET_PAGE_SIZE;
    let cur_preset_page = if total_preset_pages == 0 {
        0
    } else {
        s.tones_presets_page.min(total_preset_pages - 1)
    };
    let page_start = cur_preset_page * PRESET_PAGE_SIZE;

    let cols = if s.tones_local_setlist_open && s.viewport[0] < 1300.0 { 2 } else { 3 };
    let mut cards: Vec<El> = Vec::new();
    for p in filtered.iter().skip(page_start).take(PRESET_PAGE_SIZE) {
        let active = p.id == s.client.active_preset_id;
        let fav = s.client.favorite_preset_ids.contains(&p.id);
        let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0);
        let pid_load = p.id.clone();
        let pid_fav = p.id.clone();
        let pid_det = p.id.clone();

        let mut stars = row().gap(2.0);
        for st in 1..=5 {
            let pid_r = p.id.clone();
            stars = stars.child(
                el().size(15.0, 18.0)
                    .center()
                    .cursor(Cursor::Pointer)
                    .help(format!("Rate {st} star{}", if st == 1 { "" } else { "s" }))
                    .on_press(move |s: &mut AppState| {
                        s.proto.set_preset_rating(&mut s.client, &pid_r, if rating == st { 0 } else { st });
                    })
                    .child(text("★").font(theme.ui_font(13.0, 600.0)).color(if st <= rating { theme.warning() } else { set_alpha(theme.text_muted(), 0.55) })),
            );
        }

        let pid_card = p.id.clone();
        let subtitle = folder_path_for(&s.client.ext.preset_folders, &p.id)
            .unwrap_or_else(|| if p.source == "factory" { "Factory".to_string() } else { "User".to_string() });
        cards.push(
            col()
                .key(format!("tl/card/{}", p.id))
                .grow(1.0)
                .min_w(0.0)
                .h(102.0)
                .px(12.0)
                .pt(10.0)
                .pb(10.0)
                .gap(4.0)
                .radius(8.0)
                .fill(theme.card())
                .border(if active { 1.5 } else { 1.0 }, if active { theme.accent() } else { theme.border() })
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if !s.client.active_preset_dirty {
                        s.page = Page::Chain;
                    }
                    s.request_preset_action(PendingPresetAction::LoadPreset(pid_card.clone()));
                })
                // Drag the card onto a pad of the setlist builder beside it.
                .drag_payload(crate::app_state::PresetDrag { preset_id: p.id.clone(), name: p.name.clone() })
                .drag_preview_label(p.name.clone())
                .on_payload_drag_start({
                    let d = crate::app_state::PresetDrag { preset_id: p.id.clone(), name: p.name.clone() };
                    move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(d.clone())
                })
                .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                    s.dragging_preset = None;
                })
                .help(if p.description.is_empty() { p.name.clone() } else { p.description.clone() })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(text(p.name.as_str()).font(theme.title_font(14.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                        .child(
                            el().size(22.0, 22.0)
                                .center()
                                .cursor(Cursor::Pointer)
                                .help(if fav { "Remove from favourites" } else { "Add to favourites" })
                                .on_press(move |s: &mut AppState| s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav))
                                .child(icon_el(&s.assets, if fav { "ui-heart-filled" } else { "ui-heart" }, 13.0, if fav { theme.preset_favorite() } else { theme.text_secondary() })),
                        ),
                )
                .child(text(subtitle).font(theme.ui_font(11.0, 400.0)).color(theme.text_muted()).truncate())
                .child(spacer())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(stars)
                        .child(spacer())
                        .child(skinned_button(&format!("tl/det/{}", p.id), theme, &s.assets, ButtonLook::Tool, None, Some("Details"), None, 26.0, 10.5, false, move |s| {
                            s.open_preset_details(&pid_det);
                        }))
                        .child(skinned_button(&format!("tl/load/{}", p.id), theme, &s.assets, if active { ButtonLook::Edged } else { ButtonLook::Primary }, None, Some(if active { "Loaded" } else { "Load" }), Some(72.0), 26.0, 10.5, false, move |s| {
                            if !s.client.active_preset_dirty {
                                s.page = Page::Chain;
                            }
                            s.request_preset_action(PendingPresetAction::LoadPreset(pid_load.clone()));
                        })),
                ),
        );
    }

    let mut grid = col().w_full().gap(10.0);
    let mut iter = cards.into_iter();
    loop {
        let mut r = row().w_full().gap(10.0);
        let mut n = 0;
        for _ in 0..cols {
            if let Some(c) = iter.next() {
                r = r.child(c);
                n += 1;
            }
        }
        if n == 0 { break; }
        for _ in n..cols { r = r.child(el().grow(1.0).min_w(0.0)); }
        grid = grid.child(r);
    }
    if total_preset_pages > 1 {
        grid = grid.child(
            row()
                .w_full()
                .pt(8.0)
                .justify_center()
                .center_y()
                .gap(10.0)
                .child(skinned_button("tl/prev-p", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Prev"), None, 24.0, 10.0, cur_preset_page == 0, |s| {
                    s.tones_presets_page = s.tones_presets_page.saturating_sub(1);
                }))
                .child(text(format!("Page {} / {} ({} presets)", cur_preset_page + 1, total_preset_pages, filtered.len())).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary()))
                .child(skinned_button("tl/next-p", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), Some("Next"), None, 24.0, 10.0, cur_preset_page + 1 >= total_preset_pages, |s| {
                    s.tones_presets_page += 1;
                })),
        );
    }

    if filtered.is_empty() {
        grid = grid.child(
            col()
                .w_full()
                .py(36.0)
                .items_center()
                .gap(10.0)
                .child(text("No presets match the current filters.").font(theme.ui_font(12.5, 500.0)).color(theme.text_muted()))
                .child(if s.client.ext.feature_enabled("toneSharing") {
                    skinned_button("tl/browse-com", theme, &s.assets, ButtonLook::Primary, None, Some("Browse Community Presets"), None, 28.0, 11.0, false, |s| {
                        s.tones_tab = 0;
                        if s.client.ext.community_items.is_empty() {
                            s.proto.fetch_community(&mut s.client, "items", "");
                        }
                    })
                } else {
                    el()
                }),
        );
    }

    let mut center_col = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(toolbar)
        .child(setlist_row);
    let _ = &local_tag_bar;
    center_col = center_col.child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(grid));

    let mut root_row = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(folder_rail)
        .child(el().w(1.0).h_full().fill(theme.border()))
        .child(center_col);

    if s.tones_local_setlist_open && s.viewport[0] >= 900.0 {
        root_row = root_row
            .child(el().w(1.0).h_full().fill(theme.border()))
            .child(
                col()
                    .w(310.0)
                    .h_full()
                    .min_h(0.0)
                    .padding(12.0)
                    .fill(theme.surface())
                    .child(setlist::build_setlist_bank_view(s, theme, true)),
            );
    }

    root_row
}

// ── Tab 2: TONE3000 Browser (Discover / Search / Favourites / Tone Page) ───────

fn build_tone3000_tab(s: &AppState, theme: &Theme) -> El {
    // If viewing a specific Tone Detail Page
    if let Some(tone) = &s.client.ext.t3k_selected_tone {
        let mut models_col = col().w_full().gap(6.0);
        let is_ir = tone.format.eq_ignore_ascii_case("ir") || tone.category.eq_ignore_ascii_case("ir");
        let rtype = if is_ir { "ir" } else { "nam" };
        // Helper to resolve a compatible target node id for auditioning (or "" to let engine auto-pick)
        let compat_node_id = |s: &AppState, rt: &str| -> String {
            s.client
                .active_preset
                .as_ref()
                .and_then(|p| {
                    p.graph
                        .find_node(&s.selected_node_id)
                        .filter(|n| s.client.find_effect_type(&n.node_type).is_some_and(|e| e.resource_type.eq_ignore_ascii_case(rt)))
                        .or_else(|| {
                            p.graph.nodes.iter().find(|n| {
                                s.client.find_effect_type(&n.node_type).is_some_and(|e| e.resource_type.eq_ignore_ascii_case(rt))
                            })
                        })
                        .map(|n| n.id.clone())
                })
                .unwrap_or_default()
        };

        let sel_count = tone.models.iter().filter(|m| s.tones_t3k_selected_models.contains(&m.id)).count();
        if tone.models.is_empty() {
            models_col = models_col.child(
                text("Loading models from TONE3000…")
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.text_muted()),
            );
        }
        for m in &tone.models {
            let mname = m.name.clone();
            let mid = m.id.clone();
            let mid_chk = m.id.clone();
            let murl = m.download_url.clone();
            let tid = tone.id.clone();
            let creator = tone.creator.clone();
            let gear = tone.gear.clone();
            let mname2 = mname.clone();
            let murl2 = murl.clone();
            let mid2 = mid.clone();
            let tone_one = tone.clone();
            let model_one = m.clone();
            let checked = s.tones_t3k_selected_models.contains(&m.id);
            let arch_txt = if !m.architecture.is_empty() {
                m.architecture.clone()
            } else {
                tone.architecture.clone()
            };
            models_col = models_col.child(
                row()
                    .key(format!("t3k/m/{}", m.id))
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(if checked { theme.accent_tint() } else { theme.card() })
                    .border(1.0, if checked { theme.accent() } else { theme.border() })
                    .child(skinned_button(
                        &format!("t3k/chk/{}", m.id),
                        theme,
                        &s.assets,
                        if checked { ButtonLook::Active } else { ButtonLook::Tool },
                        None,
                        Some(if checked { "✓" } else { "" }),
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
                            .gap(2.0)
                            .child(text(m.name.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).truncate())
                            .child(if !m.size_label.is_empty() {
                                text(m.size_label.as_str()).font(theme.ui_font(9.5, 500.0)).color(theme.text_muted())
                            } else {
                                el()
                            }),
                    )
                    .child(if !arch_txt.is_empty() {
                        el().px(5.0).py(1.0).radius(4.0).fill(theme.accent_tint()).child(text(arch_txt).font(theme.ui_font(9.5, 700.0)).color(theme.accent()))
                    } else {
                        el()
                    })
                    .child(skinned_button(&format!("t3k/prev/{}", m.id), theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 24.0, 10.0, murl.is_empty(), move |s| {
                        let nid = compat_node_id(s, rtype);
                        if nid.is_empty() {
                            let slot = if rtype.eq_ignore_ascii_case("ir") { "a cab (IR)" } else { "an amp (NAM)" };
                            s.client.set_toast(format!("Add {slot} to the chain to preview {mname}"));
                            return;
                        }
                        s.client.ext.t3k_preview_active = true;
                        s.client.ext.t3k_preview_node_id = nid.clone();
                        s.client.ext.t3k_preview_name = mname.clone();
                        s.proto.send("previewRemoteResource", json!({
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
                        }));
                        s.client.set_toast(format!("Downloading & previewing {mname}…"));
                    }))
                    .child(skinned_button(&format!("t3k/imp/{}", m.id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Import"), None, 24.0, 10.0, murl2.is_empty(), move |s| {
                        s.proto.send("importRemoteResource", crate::model_ext::tone3000_import_request(&tone_one, &model_one, rtype, &format!("t3k-imp-{mid2}")));
                        s.client.set_toast(format!("Downloading & importing {mname2}…"));
                    }))
                    .child(skinned_button(&format!("t3k/web/{}", m.id), theme, &s.assets, ButtonLook::Tool, Some("ui-share"), None, Some(24.0), 24.0, 10.5, false, move |s| {
                        s.proto.open_url(&format!("https://www.tone3000.com/tones/{tid}"));
                    })),
            );
        }
        let tone_models_batch = tone.models.clone();
        let tone_b = tone.clone();
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(16.0)
            .gap(12.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(skinned_button("t3k/back", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Back"), None, 28.0, 11.0, false, |s| {
                        s.client.ext.t3k_selected_tone = None;
                        s.tones_t3k_selected_models.clear();
                    }))
                    .child(text(tone.title.as_str()).font(theme.title_font(16.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                    .child(text(format!("by {}", tone.creator)).font(theme.ui_font(11.5, 500.0)).color(theme.text_muted()))
                    .child(if sel_count > 0 {
                        skinned_button("t3k/imp-batch", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some(&format!("Import {sel_count} Selected")), None, 26.0, 10.5, false, move |s| {
                            let mut imported = 0usize;
                            for m in &tone_models_batch {
                                if s.tones_t3k_selected_models.contains(&m.id) && !m.download_url.is_empty() {
                                    s.proto.send("importRemoteResource", crate::model_ext::tone3000_import_request(&tone_b, m, rtype, &format!("t3k-imp-{}", m.id)));
                                    imported += 1;
                                }
                            }
                            s.tones_t3k_selected_models.clear();
                            s.client.set_toast(format!("Queued {imported} TONE3000 imports…"));
                        })
                    } else {
                        el()
                    }),
            )
            .child(text(tone.description.as_str()).font(theme.ui_font(11.5, 400.0)).color(theme.text_secondary()))
            .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(models_col));
    }

    let mode_btn = |idx: usize, lbl: &'static str, mode: &'static str| {
        skinned_button(&format!("t3k/mode/{idx}"), theme, &s.assets, if s.tones_t3k_mode == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 11.0, false, move |s| {
            s.tones_t3k_mode = idx;
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let sort = s.tones_t3k_sort.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
        })
    };

    let cats = [
        ("all", "All Gear"),
        ("amp", "Amplifiers"),
        ("full-rig", "Full Rigs"),
        ("pedal", "Pedals"),
        ("cab-ir", "Cab IRs"),
        ("room-ir", "Room / Reverb IRs"),
        ("outboard", "Outboard"),
    ];
    let mut cat_col = col().w(168.0).h_full().padding(10.0).gap(3.0).fill(theme.surface());
    cat_col = cat_col.child(text("GEAR CATEGORY").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0));
    for (cid, cname) in cats {
        let active = s.tones_t3k_category == cid;
        cat_col = cat_col.child(
            row()
                .key(format!("t3k/cat/{cid}"))
                .w_full()
                .h(28.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                .hover_fill(set_alpha(theme.text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.tones_t3k_category = cid.to_string();
                    s.client.ext.t3k_page = 1;
                    let q = s.tones_t3k_search.text.clone();
                    let sort = s.tones_t3k_sort.clone();
                    s.proto.fetch_tone3000(&mut s.client, "search", &q, &sort, cid);
                })
                .child(text(cname).font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.text() })),
        );
    }

    let toolbar = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .wrap()
        .child(mode_btn(0, "Discover", "discover"))
        .child(mode_btn(1, "Search", "search"))
        .child(mode_btn(2, "Favourites", "favorites"))
        .child(
            row()
                .grow(1.0)
                .min_w(180.0)
                .max_w(260.0)
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(icon_el(&s.assets, "ui-search", 12.0, theme.text_muted()))
                .child(
                    text_input(&s.tones_t3k_search, theme.ui_font(11.5, 400.0))
                        .label("Search TONE3000")
                        .placeholder("Search TONE3000 captures…", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_t3k_search)
                        .on_submit(|s: &mut AppState, _tx| {
                            s.client.ext.t3k_page = 1;
                            let q = s.tones_t3k_search.text.clone();
                            let sort = s.tones_t3k_sort.clone();
                            let cat = s.tones_t3k_category.clone();
                            s.proto.fetch_tone3000(&mut s.client, "search", &q, &sort, &cat);
                        }),
                ),
        )
        .child(skinned_button("t3k/sort-trend", theme, &s.assets, if s.tones_t3k_sort == "downloads-weekly" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Trending"), None, 26.0, 10.0, false, |s| {
            s.tones_t3k_sort = "downloads-weekly".to_string();
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, "search", &q, "downloads-weekly", &cat);
        }))
        .child(skinned_button("t3k/sort-pop", theme, &s.assets, if s.tones_t3k_sort == "popular" || s.tones_t3k_sort == "downloads-all-time" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Popular"), None, 26.0, 10.0, false, |s| {
            s.tones_t3k_sort = "downloads-all-time".to_string();
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, "search", &q, "downloads-all-time", &cat);
        }))
        .child(skinned_button("t3k/sort-new", theme, &s.assets, if s.tones_t3k_sort == "newest" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Newest"), None, 26.0, 10.0, false, |s| {
            s.tones_t3k_sort = "newest".to_string();
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, "search", &q, "newest", &cat);
        }))
        .child(skinned_button("t3k/sort-rel", theme, &s.assets, if s.tones_t3k_sort == "relevance" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Best Match"), None, 26.0, 10.0, s.tones_t3k_search.text.trim().is_empty(), |s| {
            s.tones_t3k_sort = "relevance".to_string();
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, "search", &q, "relevance", &cat);
        }))
        .child(skinned_button("t3k/arch", theme, &s.assets, if !s.client.ext.t3k_arch.is_empty() { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(match s.client.ext.t3k_arch.as_str() { "1" => "A1", "2" => "A2", _ => "Any Arch" }), None, 26.0, 10.0, false, |s| {
            s.client.ext.t3k_arch = match s.client.ext.t3k_arch.as_str() {
                "" => "2".to_string(),
                "2" => "1".to_string(),
                _ => String::new(),
            };
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let sort = s.tones_t3k_sort.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, "search", &q, &sort, &cat);
        }))
        .child(skinned_button("t3k/go", theme, &s.assets, ButtonLook::Primary, Some("ui-search"), Some("Search"), None, 28.0, 11.0, false, |s| {
            s.client.ext.t3k_page = 1;
            let q = s.tones_t3k_search.text.clone();
            let sort = s.tones_t3k_sort.clone();
            let cat = s.tones_t3k_category.clone();
            s.proto.fetch_tone3000(&mut s.client, "search", &q, &sort, &cat);
        }));

    let mut content = col().w_full().gap(10.0);
    if s.client.ext.t3k_loading {
        content = content.child(el().w_full().py(40.0).center().child(text("Loading TONE3000 captures…").font(theme.ui_font(12.5, 500.0)).color(theme.text_muted())));
    } else if !s.client.ext.t3k_error.is_empty() {
        content = content.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.warning())
                .child(text(format!("TONE3000 notice: {}", s.client.ext.t3k_error)).font(theme.ui_font(12.0, 600.0)).color(theme.warning()))
                .child(text("Sign in with Tone3000 in Settings → General or retry search.").font(theme.ui_font(11.0, 400.0)).color(theme.text_muted())),
        );
    } else if s.client.ext.t3k_tones.is_empty() {
        content = content.child(
            col()
                .w_full()
                .py(40.0)
                .items_center()
                .gap(10.0)
                .child(text("Discover & search Neural Amp Modeler (NAM) captures and IRs on TONE3000.").font(theme.ui_font(12.5, 500.0)).color(theme.text_secondary()))
                .child(skinned_button("t3k/load", theme, &s.assets, ButtonLook::Primary, None, Some("Load Popular Captures"), None, 30.0, 11.5, false, |s| {
                    s.proto.fetch_tone3000(&mut s.client, "discover", "", "popular", "all");
                })),
        );
    } else {
        let mut cards: Vec<El> = Vec::new();
        for tone in &s.client.ext.t3k_tones {
            let tone_clone = tone.clone();
            let is_ir = tone.format.eq_ignore_ascii_case("ir") || tone.category.eq_ignore_ascii_case("ir");
            let count_txt = if is_ir {
                let c = tone.irs_count.max(tone.models.len()).max(1);
                format!("{c} IR{}", if c == 1 { "" } else { "s" })
            } else {
                let c = tone.models_count.max(tone.models.len()).max(1);
                format!("{c} model{}", if c == 1 { "" } else { "s" })
            };
            cards.push(
                col()
                    .key(format!("t3k/card/{}", tone.id))
                    .grow(1.0)
                    .min_w(0.0)
                    .padding(12.0)
                    .gap(6.0)
                    .radius(10.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        let tid = tone_clone.id.clone();
                        s.tones_t3k_selected_models.clear();
                        s.client.ext.t3k_selected_tone = Some(tone_clone.clone());
                        s.proto.fetch_tone3000_models(&tid);
                    })
                    .child(text(tone.title.as_str()).font(theme.title_font(13.0)).color(theme.text()).truncate())
                    .child(text(format!("by {} · {}", tone.creator, tone.gear)).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()).truncate())
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(text(format!("{count_txt} · {} ↓", tone.downloads)).font(theme.ui_font(10.0, 600.0)).color(theme.text_secondary()))
                            .child(spacer())
                            .child(if is_ir {
                                el().px(5.0).py(1.0).radius(4.0).fill(set_alpha(theme.info_col(), 0.16)).child(text("IR").font(theme.ui_font(8.5, 700.0)).color(theme.info_col()))
                            } else if !tone.architecture.is_empty() {
                                el().px(5.0).py(1.0).radius(4.0).fill(theme.accent_tint()).child(text(tone.architecture.as_str()).font(theme.ui_font(8.5, 700.0)).color(theme.accent()))
                            } else {
                                el()
                            }),
                    ),
            );
        }
        let mut iter = cards.into_iter();
        loop {
            let mut r = row().w_full().gap(10.0);
            let mut n = 0;
            for _ in 0..3 {
                if let Some(c) = iter.next() {
                    r = r.child(c);
                    n += 1;
                }
            }
            if n == 0 { break; }
            for _ in n..3 { r = r.child(el().grow(1.0).min_w(0.0)); }
            content = content.child(r);
        }
        if s.client.ext.t3k_total_pages > 1 {
            let cur_p = s.client.ext.t3k_page.max(1);
            let tot_p = s.client.ext.t3k_total_pages.max(1);
            content = content.child(
                row()
                    .w_full()
                    .pt(6.0)
                    .justify_center()
                    .center_y()
                    .gap(10.0)
                    .child(skinned_button("t3k/prev-p", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Prev"), None, 26.0, 10.5, cur_p <= 1, |s| {
                        s.client.ext.t3k_page = (s.client.ext.t3k_page - 1).max(1);
                        let q = s.tones_t3k_search.text.clone();
                        let sort = s.tones_t3k_sort.clone();
                        let cat = s.tones_t3k_category.clone();
                        let mode = match s.tones_t3k_mode { 2 => "favorites", 0 => "discover", _ => "search" };
                        s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
                    }))
                    .child(text(format!("Page {cur_p} / {tot_p}")).font(theme.ui_font(11.0, 600.0)).color(theme.text_secondary()))
                    .child(skinned_button("t3k/next-p", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), Some("Next"), None, 26.0, 10.5, cur_p >= tot_p, |s| {
                        s.client.ext.t3k_page += 1;
                        let q = s.tones_t3k_search.text.clone();
                        let sort = s.tones_t3k_sort.clone();
                        let cat = s.tones_t3k_category.clone();
                        let mode = match s.tones_t3k_mode { 2 => "favorites", 0 => "discover", _ => "search" };
                        s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
                    })),
            );
        }
    }

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(cat_col)
        .child(el().w(1.0).h_full().fill(theme.border()))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .padding(14.0)
                .gap(12.0)
                .child(toolbar)
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content)),
        )
}

// ── Tab 3: Library — Models & IRs (`tones-models.html`) ────────────────────────

/// The node a row loads on. A node whose slot category fits the file comes first (a pedal model
/// on the NAM pedal, a reverb IR on the convolution reverb), the selected one before the rest;
/// failing that, the selected node if it takes the type, else the first that does.
fn library_load_target(s: &AppState, resource_type: &str, category: &str) -> Option<String> {
    let p = s.client.active_preset.as_ref()?;
    let info = |n: &crate::model::GraphNode| s.client.find_effect_type(&n.node_type);
    let takes = |n: &crate::model::GraphNode| info(n).is_some_and(|e| e.resource_type.eq_ignore_ascii_case(resource_type));
    let fits = |n: &crate::model::GraphNode| {
        takes(n)
            && !category.is_empty()
            && crate::model_ext::resource_slot_category_hint(&p.graph, n, info(n).map(|e| e.category.as_str()).unwrap_or(""), resource_type)
                .is_some_and(|h| crate::model_ext::category_matches_hint(category, h))
    };
    let selected = p.graph.find_node(&s.selected_node_id);
    selected
        .filter(|n| fits(n))
        .or_else(|| p.graph.nodes.iter().find(|n| fits(n)))
        .or_else(|| selected.filter(|n| takes(n)))
        .or_else(|| p.graph.nodes.iter().find(|n| takes(n)))
        .map(|n| n.id.clone())
}

/// The floating chain strip shown while a Models & IRs row is dragged: every node that takes the
/// file is a drop target, the one ▶ and Load on Node would use marked first (as Nano Q's strip).
pub fn build_library_drop_strip(s: &AppState, theme: &Theme) -> El {
    let Some(d) = s.dragging_library.as_ref() else { return el() };
    let Some(p) = s.client.active_preset.as_ref() else { return el() };
    let best = library_load_target(s, &d.resource_type, &d.category);
    let mut chips = row().gap(8.0).center_y().wrap();
    let mut any = false;
    for n in &p.graph.nodes {
        let Some(info) = s.client.find_effect_type(&n.node_type) else { continue };
        if !info.resource_type.eq_ignore_ascii_case(&d.resource_type) {
            continue;
        }
        any = true;
        let label = if n.title.is_empty() { info.name.clone() } else { n.title.clone() };
        let current = n
            .resource_at(0)
            .and_then(|r| s.client.find_library_resource(&r.resource_type, &r.resource_id).map(|l| l.name.clone()))
            .unwrap_or_default();
        let hover = s.library_drop_hover.as_deref() == Some(n.id.as_str());
        let is_best = best.as_deref() == Some(n.id.as_str());
        let (nid_h, nid_drop, rtype) = (n.id.clone(), n.id.clone(), d.resource_type.clone());
        let label_drop = label.clone();
        chips = chips.child(
            col()
                .key(format!("tlib/drop/{}", n.id))
                .min_w(150.0)
                .px(12.0)
                .py(8.0)
                .gap(2.0)
                .radius(8.0)
                .fill(if hover { theme.accent() } else { theme.card() })
                .border(if is_best || hover { 2.0 } else { 1.0 }, if is_best || hover { theme.accent() } else { theme.border() })
                .accepts_payload(move |_s: &AppState, payload| {
                    payload.downcast_ref::<crate::app_state::LibraryResourceDrag>().is_some_and(|x| x.resource_type.eq_ignore_ascii_case(&rtype))
                })
                .on_payload_hover(move |s: &mut AppState, h, _tx| {
                    if h.left() {
                        if s.library_drop_hover.as_deref() == Some(nid_h.as_str()) {
                            s.library_drop_hover = None;
                        }
                    } else {
                        s.library_drop_hover = Some(nid_h.clone());
                    }
                })
                .on_payload_drop_as::<AppState, crate::app_state::LibraryResourceDrag>(move |s, x, _pt, _tx| {
                    s.dragging_library = None;
                    s.library_drop_hover = None;
                    if x.indexed_only {
                        s.proto.set_node_resource_with_path(&mut s.client, &nid_drop, &x.resource_type, "", &x.file_path, 0);
                    } else {
                        s.proto.set_node_resource(&mut s.client, &nid_drop, &x.resource_type, &x.library_id, 0);
                    }
                    s.request_response_if_needed();
                    s.client.set_toast(format!("Loaded {} on {}", x.name, label_drop));
                })
                .child(text(label).font(theme.ui_font(11.5, 700.0)).color(if hover { theme.on_accent() } else { theme.text() }).truncate())
                .child(
                    text(if current.is_empty() { "Empty".to_string() } else { current })
                        .font(theme.ui_font(9.5, 500.0))
                        .color(if hover { theme.on_accent() } else { theme.text_muted() })
                        .truncate(),
                ),
        );
    }
    let body = if any {
        chips
    } else {
        row().child(text("No effect in this chain takes this kind of file.").font(theme.ui_font(11.0, 500.0)).color(theme.text_muted()))
    };
    el().absolute(0.0, 0.0).w_full().h_full().child(
        col()
            .key("tlib/drop-strip")
            .absolute(16.0, (s.viewport[1] - 150.0).max(80.0))
            .w((s.viewport[0] - 32.0).max(200.0))
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(theme.modal_bg())
            .border(1.0, theme.accent())
            .shadow(12.0, 28.0, crate::theme::argb(0x99000000))
            .child(text(format!("Drop {} on an effect", d.name)).font(theme.ui_font(10.0, 700.0).tracking(0.6)).color(theme.text_muted()).truncate())
            .child(body),
    )
}

/// Loads a row for a listen, remembering what its node held the first time.
fn audition_row(s: &mut AppState, row: &UnifiedLibRow) {
    let Some(nid) = library_load_target(s, &row.resource_type, &row.category) else {
        s.client.set_toast("No effect in the chain takes this kind of file");
        return;
    };
    let same_session = s.audition.as_ref().is_some_and(|a| a.node_id == nid && a.preset_id == s.client.active_preset_id);
    if !same_session {
        let (orig_id, orig_path, label) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&nid))
            .map(|n| {
                let r = n.resource_at(0);
                (
                    r.map(|r| r.resource_id.clone()).unwrap_or_default(),
                    r.map(|r| r.file_path.clone()).unwrap_or_default(),
                    if n.title.is_empty() { s.client.find_effect_type(&n.node_type).map(|e| e.name.clone()).unwrap_or_default() } else { n.title.clone() },
                )
            })
            .unwrap_or_default();
        s.audition = Some(crate::app_state::AuditionState {
            preset_id: s.client.active_preset_id.clone(),
            node_id: nid.clone(),
            node_label: label,
            resource_type: row.resource_type.clone(),
            original_id: orig_id,
            original_path: orig_path,
            current_key: String::new(),
            current_name: String::new(),
        });
    }
    if row.is_indexed_only {
        s.proto.set_node_resource_with_path(&mut s.client, &nid, &row.resource_type, "", &row.file_path, 0);
    } else {
        s.proto.set_node_resource(&mut s.client, &nid, &row.resource_type, &row.library_id, 0);
    }
    s.request_response_if_needed();
    if let Some(a) = s.audition.as_mut() {
        a.current_key = row.key.clone();
        a.current_name = row.name.clone();
    }
}

/// The audition bar: what is playing on which node, its neighbours in the list, Keep and Put back.
fn build_audition_bar(s: &AppState, theme: &Theme, combined: &[UnifiedLibRow]) -> El {
    let Some(a) = s.audition.as_ref() else { return el() };
    let node_alive = a.preset_id == s.client.active_preset_id
        && s.client.active_preset.as_ref().is_some_and(|p| p.graph.find_node(&a.node_id).is_some());
    if !node_alive {
        return el();
    }
    let same_kind: Vec<&UnifiedLibRow> = combined.iter().filter(|r| r.resource_type.eq_ignore_ascii_case(&a.resource_type)).collect();
    let pos = same_kind.iter().position(|r| r.key == a.current_key);
    let neighbour = |step: isize| -> Option<UnifiedLibRow> {
        let n = same_kind.len() as isize;
        if n == 0 {
            return None;
        }
        let i = match pos {
            Some(p) => (p as isize + step).rem_euclid(n),
            None => 0,
        };
        same_kind.get(i as usize).map(|r| (*r).clone())
    };
    let (prev, next) = (neighbour(-1), neighbour(1));
    let has_steps = same_kind.len() > 1;
    row()
        .key("tlib/audition")
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(theme.accent_tint())
        .border(1.0, theme.accent())
        .child(icon_el(&s.assets, "ui-play", 11.0, theme.accent()))
        .child(
            text(format!("Listening to {} on {}", a.current_name, a.node_label))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(skinned_button("tlib/aud/prev", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), None, Some(24.0), 24.0, 11.0, !has_steps, move |s| {
            if let Some(r) = &prev {
                audition_row(s, r);
            }
        }))
        .child(skinned_button("tlib/aud/next", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), None, Some(24.0), 24.0, 11.0, !has_steps, move |s| {
            if let Some(r) = &next {
                audition_row(s, r);
            }
        }))
        .child(skinned_button("tlib/aud/keep", theme, &s.assets, ButtonLook::Primary, Some("ui-check"), Some("Keep"), None, 24.0, 10.0, false, |s| {
            s.audition = None;
        }))
        .child(skinned_button("tlib/aud/back", theme, &s.assets, ButtonLook::Edged, Some("ui-undo"), Some("Put back"), None, 24.0, 10.0, false, |s| {
            if let Some(a) = s.audition.take() {
                if !a.original_id.is_empty() || a.original_path.is_empty() {
                    s.proto.set_node_resource(&mut s.client, &a.node_id, &a.resource_type, &a.original_id, 0);
                } else {
                    s.proto.set_node_resource_with_path(&mut s.client, &a.node_id, &a.resource_type, "", &a.original_path, 0);
                }
                s.request_response_if_needed();
            }
        }))
}

#[derive(Clone)]
struct UnifiedLibRow {
    key: String,
    name: String,
    resource_type: String,
    category: String,
    creator: String,
    gear: String,
    architecture_version: String,
    file_path: String,
    library_id: String,
    index_entry_id: String,
    index_status: String,
    tags: Vec<String>,
    input_level_dbu: Option<f64>,
    esr: Option<f64>,
    modified_ms: i64,
    is_indexed_only: bool,
    size_bytes: u64,
    pack_key: String,
    pack_title: String,
}

/// One line of the Library list: a pack's header, or a model (indented inside an open pack).
enum LibLine {
    Pack { key: String, title: String, count: usize, creator: String, rtype: String, open: bool },
    Row(usize, bool),
}

/// The native PackTitleFromNames / `packTitleFromNames`: what a pack's model names start with in
/// common, cut back to a whole word; failing that, the first name's lead or "first + N more".
fn pack_title_from_names(names: &[&str]) -> String {
    let Some(first) = names.first() else { return String::new() };
    let sep = |c: char| c.is_whitespace() || "-_|:,([".contains(c);
    let fc: Vec<char> = first.chars().collect();
    let mut common = fc.len();
    for n in names {
        let nc: Vec<char> = n.chars().collect();
        let mut i = 0;
        while i < common && i < nc.len() && nc[i].to_lowercase().eq(fc[i].to_lowercase()) {
            i += 1;
        }
        common = i;
    }
    let whole = names.iter().all(|n| {
        let nc: Vec<char> = n.chars().collect();
        nc.len() == common || nc.get(common).is_some_and(|c| sep(*c))
    });
    if !whole {
        while common > 0 && !sep(fc[common - 1]) {
            common -= 1;
        }
    }
    while common > 0 && sep(fc[common - 1]) {
        common -= 1;
    }
    if common >= 3 {
        return fc[..common].iter().collect();
    }
    let head = first.split(" - ").next().unwrap_or(first).split(" | ").next().unwrap_or(first).trim();
    if head.chars().count() >= 3 && head.len() < first.len() {
        return head.to_string();
    }
    if names.len() > 1 { format!("{first} + {} more", names.len() - 1) } else { first.to_string() }
}

fn build_models_library_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_lib_search.text.trim().to_lowercase();
    let tag_filter = s.tones_lib_tag_filter.trim().to_lowercase();
    let idx = &s.client.ext.local_index;
    let total_library_count: usize = s.client.resources.values().map(|v| v.len()).sum();

    let src = s.tones_lib_source.as_str();
    let is_folder_source = src == "all_folders" || src.starts_with("folder:");
    let include_library = src == "all" || src == "library" || src == "favorites";
    let include_index = src == "all" || is_folder_source;

    let mut lib_tags: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for list in s.client.resources.values() {
        for r in list {
            for t in &r.tags {
                if !t.trim().is_empty() {
                    lib_tags.insert(t.trim().to_string());
                }
            }
        }
    }
    for (t, _) in &idx.tag_counts {
        if !t.trim().is_empty() {
            lib_tags.insert(t.trim().to_string());
        }
    }

    let mut lib_rows: Vec<UnifiedLibRow> = Vec::new();
    let mut seen_lib_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    if include_library {
        for (rtype, list) in &s.client.resources {
            if s.tones_lib_kind != "all" && !rtype.eq_ignore_ascii_case(&s.tones_lib_kind) {
                continue;
            }
            for r in list {
                seen_lib_ids.insert(r.id.clone());
                if src == "favorites" && !s.client.ext.resource_favorites.contains(&r.id) {
                    continue;
                }
                if s.tones_lib_arch != "any" && !r.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                    continue;
                }
                if !tag_filter.is_empty() && !r.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                    continue;
                }
                if !query.is_empty()
                    && !r.name.to_lowercase().contains(&query)
                    && !r.category.to_lowercase().contains(&query)
                    && !r.creator.to_lowercase().contains(&query)
                    && !r.gear.to_lowercase().contains(&query)
                    && !r.tags.iter().any(|t| t.to_lowercase().contains(&query))
                {
                    continue;
                }
                lib_rows.push(UnifiedLibRow {
                    key: format!("lib:{}", r.id),
                    name: r.name.clone(),
                    resource_type: r.resource_type.clone(),
                    category: r.category.clone(),
                    creator: r.creator.clone(),
                    gear: r.gear.clone(),
                    architecture_version: r.architecture_version.clone(),
                    file_path: r.file_path.clone(),
                    library_id: r.id.clone(),
                    index_entry_id: String::new(),
                    index_status: String::new(),
                    tags: r.tags.clone(),
                    input_level_dbu: r.input_level_dbu,
                    esr: r.esr,
                    modified_ms: r.modified_ms as i64,
                    is_indexed_only: false,
                    size_bytes: r.size_bytes,
                    pack_key: r.pack_key.clone(),
                    pack_title: r.pack_title.clone(),
                });
            }
        }
        match s.tones_lib_sort.as_str() {
            "modified" | "newest" => lib_rows.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
            "size" => lib_rows.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
            _ => lib_rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
    }

    let mut idx_rows: Vec<UnifiedLibRow> = Vec::new();
    if include_index {
        for item in &idx.items {
            // Avoid duplicates in "All Resources" when an indexed file is already in the managed library
            if src == "all" && (item.already_in_library || (!item.library_id.is_empty() && seen_lib_ids.contains(&item.library_id))) {
                continue;
            }
            if s.tones_lib_kind != "all" && !item.resource_type.eq_ignore_ascii_case(&s.tones_lib_kind) {
                continue;
            }
            if s.tones_lib_arch != "any" && !item.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                continue;
            }
            if !tag_filter.is_empty() && !item.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                continue;
            }
            let display = if !item.display_name.is_empty() {
                item.display_name.clone()
            } else {
                item.name.clone()
            };
            idx_rows.push(UnifiedLibRow {
                key: format!(
                    "idx:{}",
                    if !item.index_entry_id.is_empty() {
                        item.index_entry_id.as_str()
                    } else {
                        item.path.as_str()
                    }
                ),
                name: display,
                resource_type: item.resource_type.clone(),
                category: item.category.clone(),
                creator: item.creator.clone(),
                gear: item.gear.clone(),
                architecture_version: item.architecture_version.clone(),
                file_path: item.path.clone(),
                library_id: item.library_id.clone(),
                index_entry_id: item.index_entry_id.clone(),
                index_status: item.index_status.clone(),
                tags: item.tags.clone(),
                input_level_dbu: None,
                esr: None,
                modified_ms: 0,
                is_indexed_only: !item.already_in_library || item.library_id.is_empty(),
                size_bytes: item.size_bytes,
                pack_key: String::new(),
                pack_title: String::new(),
            });
        }
    }

    let lib_match_count = lib_rows.len();
    let idx_total_matches = if include_index {
        if s.tones_lib_arch == "any" && tag_filter.is_empty() {
            idx.query_total.max(idx_rows.len())
        } else {
            idx_rows.len()
        }
    } else {
        0
    };
    let display_total = lib_match_count + idx_total_matches;

    let mut combined: Vec<UnifiedLibRow> = Vec::with_capacity(lib_rows.len() + idx_rows.len());
    combined.extend(lib_rows);
    combined.extend(idx_rows);

    let src_btn = |id: String, lbl: String, badge: Option<usize>| {
        let active = s.tones_lib_source == id;
        let id_c = id.clone();
        let mut r = row()
            .key(format!("tlib/src/{id}"))
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.7) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_lib_source = id_c.clone();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            })
            .child(
                text(lbl)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );
        if let Some(cnt) = badge {
            r = r.child(
                text(format!("{cnt}"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted()),
            );
        }
        r
    };

    let all_badge = if idx.total_entries == 0 {
        // No folder files: the facet total counts the library's own entries again.
        Some(total_library_count)
    } else if idx.all_facet_total > 0 {
        Some(total_library_count + idx.all_facet_total)
    } else if idx.total_entries > 0 {
        Some(total_library_count.max(idx.total_entries))
    } else {
        Some(total_library_count)
    };

    let rail_heading = |t: &str| text(t.to_uppercase()).font(theme.ui_font(9.5, 700.0).tracking(0.7)).color(theme.text_secondary()).px(8.0).pt(10.0).pb(2.0);
    let mut rail = col()
        .w(220.0)
        .h_full()
        .px(24.0)
        .pr(12.0)
        .py(10.0)
        .gap(3.0)
        .scroll(ScrollSpec::default())
        .child(src_btn("all".into(), "All".into(), all_badge))
        .child(rail_heading("Library"))
        .child(src_btn("library".into(), "All library".into(), Some(total_library_count)))
        .child(src_btn("favorites".into(), "Favourites".into(), Some(s.client.ext.resource_favorites.len())))
        .child(rail_heading("Folders"))
        .child(src_btn("all_folders".into(), "All folders".into(), Some(idx.total_entries)));

    let folder_list: Vec<(String, String)> = if !s.client.ext.folder_roots.is_empty() {
        s.client
            .ext
            .folder_roots
            .iter()
            .map(|r| {
                let lbl = if !r.label.is_empty() {
                    r.label.clone()
                } else {
                    std::path::Path::new(&r.path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&r.path)
                        .to_string()
                };
                (r.path.clone(), lbl)
            })
            .collect()
    } else {
        s.client
            .ext
            .watch_folders
            .iter()
            .map(|wf| {
                let short = std::path::Path::new(wf)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(wf.as_str())
                    .to_string();
                (wf.clone(), short)
            })
            .collect()
    };

    if !folder_list.is_empty() {
        for (wf_path, wf_lbl) in folder_list {
            let wf_rm = wf_path.clone();
            let id = format!("folder:{wf_path}");
            let active = s.tones_lib_source == id;
            let id_c = id.clone();
            rail = rail.child(
                row()
                    .key(format!("tlib/src/{id}"))
                    .w_full()
                    .h(28.0)
                    .pl(10.0)
                    .pr(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                    .border(1.0, if active { set_alpha(theme.accent(), 0.45) } else { Color::TRANSPARENT })
                    .hover_fill(set_alpha(theme.text(), 0.06))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.tones_lib_source = id_c.clone();
                        s.tones_lib_page = 0;
                        s.client.ext.local_index.last_query_sig.clear();
                    })
                    .child(icon_el(&s.assets, "ui-folder", 11.5, if active { theme.accent() } else { theme.text_muted() }))
                    .child(
                        text(wf_lbl)
                            .font(theme.ui_font(11.0, if active { 600.0 } else { 500.0 }))
                            .color(if active { theme.accent() } else { theme.text() })
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        &format!("tlib/rmf/{wf_path}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(18.0),
                        18.0,
                        8.5,
                        false,
                        move |s| {
                            s.client.ext.folder_roots.retain(|r| !r.path.eq_ignore_ascii_case(&wf_rm));
                            s.client.ext.watch_folders.retain(|p| !p.eq_ignore_ascii_case(&wf_rm));
                            if s.tones_lib_source == format!("folder:{wf_rm}") {
                                s.tones_lib_source = "all".to_string();
                            }
                            s.proto.persist_folder_roots(&mut s.client);
                            s.proto.send("reindexLocalFolders", json!({}));
                            s.client.ext.local_index.last_query_sig.clear();
                        },
                    )),
            );
        }
    }

    if idx.total_entries > 0 || idx.running {
        let status_txt = if idx.running {
            format!("Indexing… ({} found)", idx.total_entries)
        } else {
            format!("{} files indexed on disk", idx.total_entries)
        };
        rail = rail
            .child(el().w_full().h(1.0).my(4.0).fill(theme.border()))
            .child(
                text(status_txt)
                    .font(theme.ui_font(9.5, 500.0))
                    .color(if idx.running { theme.accent() } else { theme.text_muted() })
                    .px(8.0)
                    .py(2.0),
            );
    }

    rail = rail.child(
        row()
            .key("tlib/add-folder")
            .role("button")
            .focusable(true)
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.proto.send("browseResourceFolder", json!({})))
            .child(icon_el(&s.assets, "ui-plus", 10.0, theme.text_secondary()))
            .child(text("Add folder…").font(theme.ui_font(12.0, 500.0)).color(theme.text_secondary())),
    );
    if idx.missing_locations > 0 {
        rail = rail.child(skinned_button("tlib/rm-missing", theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), Some(&format!("Remove {} Missing", idx.missing_locations)), None, 24.0, 9.5, false, |s| {
            s.proto.remove_missing_local_index_entries();
            s.client.set_toast("Removed missing folder entries");
        }));
    }

    let count_label = if idx.loading && combined.is_empty() {
        "Searching…".to_string()
    } else if include_index && idx.has_more {
        format!("{} ({} loaded)", display_total, combined.len())
    } else {
        format!("{display_total}")
    };

    // WebView toolbar: All kinds ▾, ★, Tags ▾, Name (A–Z) ▾, Filters ▾, ⋯, count.
    let kinds: [(&str, &str); 3] = [("all", "All kinds"), ("nam", "NAM models"), ("ir", "IRs")];
    let kind_cur = kinds.iter().position(|(k, _)| *k == s.tones_lib_kind).unwrap_or(0);
    let kind_dd = dropdown(
        "tlib/kind",
        s,
        theme,
        kinds[kind_cur].1,
        None,
        30.0,
        kinds.iter().enumerate().map(|(i, (_, l))| DropdownItem::new(*l, i == kind_cur)).collect(),
        move |s, i| {
            s.tones_lib_kind = kinds[i].0.to_string();
            s.tones_lib_page = 0;
        },
    );
    let fav_on = s.tones_lib_source == "favorites";
    let fav_toggle = skinned_button("tlib/fav-only", theme, &s.assets, if fav_on { ButtonLook::Active } else { ButtonLook::Edged }, Some(if fav_on { "ui-star-filled" } else { "ui-star" }), None, Some(30.0), 30.0, 13.0, false, move |s| {
        s.tones_lib_source = if s.tones_lib_source == "favorites" { "all".to_string() } else { "favorites".to_string() };
        s.tones_lib_page = 0;
        s.client.ext.local_index.last_query_sig.clear();
    })
    .help("Favourites only");
    let tag_list: Vec<String> = lib_tags.iter().cloned().collect();
    let tag_cur = tag_list.iter().position(|t| t.eq_ignore_ascii_case(&s.tones_lib_tag_filter));
    let tags_for_pick = tag_list.clone();
    let mut tag_items = vec![DropdownItem::new("All tags", tag_cur.is_none())];
    tag_items.extend(tag_list.iter().enumerate().map(|(i, t)| DropdownItem::new(format!("#{t}"), tag_cur == Some(i))));
    let tags_dd = dropdown(
        "tlib/tags",
        s,
        theme,
        &tag_cur.map(|i| format!("#{}", tag_list[i])).unwrap_or_else(|| "Tags".to_string()),
        None,
        30.0,
        tag_items,
        move |s, i| {
            s.tones_lib_tag_filter = if i == 0 { String::new() } else { tags_for_pick[i - 1].clone() };
            s.tones_lib_page = 0;
        },
    );
    let sorts: [(&str, &str); 3] = [("name", "Name (A–Z)"), ("modified", "Newest"), ("size", "Largest")];
    let sort_cur = sorts.iter().position(|(k, _)| *k == s.tones_lib_sort || (s.tones_lib_sort == "newest" && *k == "modified")).unwrap_or(0);
    let sort_dd = dropdown(
        "tlib/sort",
        s,
        theme,
        sorts[sort_cur].1,
        None,
        30.0,
        sorts.iter().enumerate().map(|(i, (_, l))| DropdownItem::new(*l, i == sort_cur)).collect(),
        move |s, i| {
            s.tones_lib_sort = sorts[i].0.to_string();
            s.tones_lib_page = 0;
            s.client.ext.local_index.last_query_sig.clear();
        },
    );
    let archs: [(&str, &str); 3] = [("any", "Any architecture"), ("A2", "A2 models"), ("A1", "A1 models")];
    let arch_cur = archs.iter().position(|(k, _)| *k == s.tones_lib_arch).unwrap_or(0);
    let filters_dd = dropdown(
        "tlib/filters",
        s,
        theme,
        if arch_cur == 0 { "Filters" } else { archs[arch_cur].1 },
        None,
        30.0,
        std::iter::once(DropdownItem::header("Architecture"))
            .chain(archs.iter().enumerate().map(|(i, (_, l))| DropdownItem::new(*l, i == arch_cur)))
            .collect(),
        move |s, i| {
            if i >= 1 {
                s.tones_lib_arch = archs[i - 1].0.to_string();
                s.tones_lib_page = 0;
            }
        },
    );
    let cleanup_on = s.client.ext.feature_enabled("resourceCleanup") && s.client.ext.feature_enabled("resourceLibrary");
    let mut more_items = vec![
        DropdownItem::new("Import NAM model…", false),
        DropdownItem::new("Import IR…", false),
        DropdownItem::new(if idx.running { "Scanning…" } else { "Rescan library" }, false),
    ];
    if cleanup_on {
        more_items.push(DropdownItem::new("Remove unused…", false));
    }
    let more_dd = dropdown("tlib/more", s, theme, "⋯", Some(52.0), 30.0, more_items, |s, i| match i {
        0 => s.proto.send("browseModel", json!({})),
        1 => s.proto.send("browseIR", json!({})),
        2 => {
            s.proto.send("requestResourceLibrary", json!({}));
            s.proto.send("reindexLocalFolders", json!({}));
            s.proto.send("getLocalIndexStatus", json!({}));
            s.client.ext.local_index.last_query_sig.clear();
        }
        _ => s.ask_cleanup_unused_resources(),
    });

    let toolbar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(160.0)
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    text_input(&s.tones_lib_search, theme.ui_font(12.0, 400.0))
                        .label("Search library models and IRs")
                        .placeholder("Search models and IRs...", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_lib_search),
                ),
        )
        .child(kind_dd)
        .child(fav_toggle)
        .child(tags_dd)
        .child(sort_dd)
        .child(filters_dd)
        .child(more_dd)
        .child(text(count_label).font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()));

    // Tag filter strip + Bulk Selection bar
    let mut lib_tag_bar = row().w_full().gap(4.0).wrap();
    if !lib_tags.is_empty() {
        if !s.tones_lib_tag_filter.is_empty() {
            lib_tag_bar = lib_tag_bar.child(skinned_button("tlib/tag-clr", theme, &s.assets, ButtonLook::Active, Some("ui-close"), Some(&format!("#{}", s.tones_lib_tag_filter)), None, 20.0, 9.0, false, |s| {
                s.tones_lib_tag_filter.clear();
                s.tones_lib_page = 0;
            }));
        }
        for tg in lib_tags.iter().take(12) {
            if tg.eq_ignore_ascii_case(&s.tones_lib_tag_filter) {
                continue;
            }
            let tg_c = tg.clone();
            lib_tag_bar = lib_tag_bar.child(skinned_button(&format!("tlib/tag/{tg}"), theme, &s.assets, ButtonLook::Tool, None, Some(&format!("#{tg}")), None, 20.0, 9.0, false, move |s| {
                s.tones_lib_tag_filter = tg_c.clone();
                s.tones_lib_page = 0;
            }));
        }
    }

    let sel_cnt = s.tones_lib_selected.len();
    let bulk_bar = if sel_cnt > 0 {
        let sel_rows_for_del: Vec<(String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.is_indexed_only && !r.library_id.is_empty())
            .map(|r| (r.resource_type.clone(), r.library_id.clone()))
            .collect();
        let sel_rows_for_add: Vec<(String, String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && r.is_indexed_only && !r.file_path.is_empty())
            .map(|r| (r.file_path.clone(), r.resource_type.clone(), r.name.clone()))
            .collect();
        // Rows the bulk tag box edits: library entries by id, folder files by index entry.
        let tag_lib: Vec<(String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.library_id.is_empty())
            .map(|r| (r.resource_type.clone(), r.library_id.clone()))
            .collect();
        let tag_files: Vec<(String, String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && r.library_id.is_empty() && !r.file_path.is_empty())
            .map(|r| (r.index_entry_id.clone(), r.file_path.clone(), r.resource_type.clone()))
            .collect();
        let tag_text = s.tones_lib_bulk_tag.text.trim().to_string();
        let (tl_add, tf_add) = (tag_lib.clone(), tag_files.clone());
        let (tl_rm, tf_rm) = (tag_lib, tag_files);
        let tag_box = row()
            .gap(4.0)
            .center_y()
            .child(
                el().w(120.0)
                    .h(24.0)
                    .px(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.tones_lib_bulk_tag, theme.ui_font(10.5, 400.0))
                            .label("Tag for the selected rows")
                            .placeholder("tag", theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.tones_lib_bulk_tag),
                    ),
            )
            .child(skinned_button("tlib/bulk-tag-add", theme, &s.assets, ButtonLook::Edged, Some("ui-plus"), Some("Tag"), None, 24.0, 9.5, tag_text.is_empty(), move |s| {
                let tag = s.tones_lib_bulk_tag.text.trim().to_string();
                if tag.is_empty() {
                    return;
                }
                s.proto.batch_update_row_tags(&tl_add, &tf_add, std::slice::from_ref(&tag), &[]);
                s.client.ext.local_index.last_query_sig.clear();
                s.tones_lib_bulk_tag = rune::TextEdit::new("");
                s.client.set_toast(format!("Added \"{tag}\" to {} item(s)", tl_add.len() + tf_add.len()));
            }))
            .child(skinned_button("tlib/bulk-tag-rm", theme, &s.assets, ButtonLook::Edged, None, Some("Untag"), None, 24.0, 9.5, tag_text.is_empty(), move |s| {
                let tag = s.tones_lib_bulk_tag.text.trim().to_string();
                if tag.is_empty() {
                    return;
                }
                s.proto.batch_update_row_tags(&tl_rm, &tf_rm, &[], std::slice::from_ref(&tag));
                s.client.ext.local_index.last_query_sig.clear();
                s.tones_lib_bulk_tag = rune::TextEdit::new("");
                s.client.set_toast(format!("Removed \"{tag}\" from {} item(s)", tl_rm.len() + tf_rm.len()));
            }));
        row()
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(text(format!("{sel_cnt} selected")).font(theme.ui_font(10.5, 700.0)).color(theme.accent()))
            .child(spacer())
            .child(tag_box)
            .child(if !sel_rows_for_add.is_empty() {
                skinned_button("tlib/bulk-add", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some(&format!("Add {} to Library", sel_rows_for_add.len())), None, 24.0, 9.5, false, move |s| {
                    for (fp, rt, nm) in &sel_rows_for_add {
                        s.proto.save_local_library_resource(fp, rt, nm, false);
                    }
                    s.tones_lib_selected.clear();
                    s.client.set_toast(format!("Adding {} files to Library…", sel_rows_for_add.len()));
                })
            } else {
                el()
            })
            .child(if !sel_rows_for_del.is_empty() {
                skinned_button("tlib/bulk-del", theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), Some(&format!("Delete {} Library Items", sel_rows_for_del.len())), None, 24.0, 9.5, false, move |s| {
                    // The engine deletes the app's own copies of these files, so confirm as the
                    // single-row delete does.
                    let n = sel_rows_for_del.len();
                    s.ask_confirm(
                        "Delete Library Items?",
                        format!("Delete {n} item(s) from your library?\n\nFiles stored by the app are removed. Files in your own folders stay on disk."),
                        format!("Delete {n}"),
                        ConfirmAction::DeleteLibraryResources(sel_rows_for_del.clone()),
                    );
                })
            } else {
                el()
            })
            .child(skinned_button("tlib/bulk-clr", theme, &s.assets, ButtonLook::Tool, None, Some("Clear Selection"), None, 24.0, 9.5, false, |s| {
                s.tones_lib_selected.clear();
            }))
    } else {
        el()
    };

    // Pack grouping (`libraryPacks.ts`): models that came together are one collapsible row. A
    // pack of one is a plain row; every pack starts open while a search or Favourites narrows it.
    let mut pack_members: std::collections::HashMap<&str, Vec<usize>> = std::collections::HashMap::new();
    for (i, r) in combined.iter().enumerate() {
        if !r.pack_key.is_empty() {
            pack_members.entry(r.pack_key.as_str()).or_default().push(i);
        }
    }
    let narrowed = !query.is_empty() || !tag_filter.is_empty() || src == "favorites";
    let mut lines: Vec<LibLine> = Vec::new();
    let mut packs_done: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for (i, r) in combined.iter().enumerate() {
        let members = pack_members.get(r.pack_key.as_str()).filter(|m| m.len() >= 2);
        let Some(members) = members else {
            lines.push(LibLine::Row(i, false));
            continue;
        };
        if !packs_done.insert(r.pack_key.as_str()) {
            continue;
        }
        let title = if r.pack_title.is_empty() {
            let names: Vec<&str> = members.iter().map(|&m| combined[m].name.as_str()).collect();
            pack_title_from_names(&names)
        } else {
            r.pack_title.clone()
        };
        // `sharedCreator`: the one creator every named member shares (blank names ignored).
        let creator = {
            let named: Vec<&str> = members.iter().map(|&m| combined[m].creator.trim()).filter(|c| !c.is_empty()).collect();
            if !named.is_empty() && named.iter().all(|c| *c == named[0]) { named[0].to_string() } else { String::new() }
        };
        let rtype = combined[members[0]].resource_type.to_uppercase();
        let open = s.tones_lib_pack_open.get(&r.pack_key).copied().unwrap_or(narrowed);
        lines.push(LibLine::Pack { key: r.pack_key.clone(), title, count: members.len(), creator, rtype, open });
        if open {
            for &m in members {
                lines.push(LibLine::Row(m, true));
            }
        }
    }

    const PAGE_SIZE: usize = 50;
    let total_pages = (lines.len() + PAGE_SIZE - 1) / PAGE_SIZE;
    let page = if total_pages == 0 { 0 } else { s.tones_lib_page.min(total_pages - 1) };
    let start_i = page * PAGE_SIZE;

    let mut list_col = col().w_full().gap(4.0);
    for line in lines.iter().skip(start_i).take(PAGE_SIZE) {
        let (ri, indented) = match line {
            LibLine::Pack { key, title, count, creator, rtype, open } => {
                let k = key.clone();
                let was_open = *open;
                let sub = if creator.is_empty() { format!("{count} items") } else { format!("{count} items · by {creator}") };
                list_col = list_col.child(
                    row()
                        .key(format!("tlib/pack/{key}"))
                        .role("button")
                        .focusable(true)
                        .w_full()
                        .h(48.0)
                        .px(10.0)
                        .gap(12.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .hover_fill(theme.elevated())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.tones_lib_pack_open.insert(k.clone(), !was_open);
                        })
                        .child(
                            el().size(36.0, 36.0)
                                .ml(24.0)
                                .center()
                                .radius(4.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(text(rtype.as_str()).font(theme.ui_font(9.5, 800.0)).color(theme.accent())),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(text(title.as_str()).font(theme.ui_font(12.5, 500.0)).color(theme.text()).truncate())
                                .child(text(sub).font(theme.ui_font(11.0, 400.0)).color(theme.text_muted()).truncate()),
                        )
                        .child(icon_el(&s.assets, if *open { "ui-caret-up" } else { "ui-caret" }, 12.0, theme.text_secondary()))
                        .help(if *open { "Close pack" } else { "Open pack" }),
                );
                continue;
            }
            LibLine::Row(i, ind) => (*i, *ind),
        };
        let r = &combined[ri];
        let is_fav = !r.library_id.is_empty() && s.client.ext.resource_favorites.contains(&r.library_id);
        let is_checked = s.tones_lib_selected.contains(&r.key);
        let is_expanded = s.tones_lib_expanded_id.as_deref() == Some(r.key.as_str());
        let is_editing = s.tones_lib_editing_id.as_deref() == Some(r.key.as_str());
        let rkey_chk = r.key.clone();
        let rkey_exp = r.key.clone();
        let rkey_edit = r.key.clone();
        let rid_fav = r.library_id.clone();
        let rid_use = r.library_id.clone();
        let rpath_use = r.file_path.clone();
        let rtype_use = r.resource_type.clone();
        let rid_del = r.library_id.clone();
        let rtype_del = r.resource_type.clone();
        let rname_del = r.name.clone();
        let rpath_add = r.file_path.clone();
        let rtype_add = r.resource_type.clone();
        let rname_add = r.name.clone();
        let fpath_rev = r.file_path.clone();
        let rid_usage = r.library_id.clone();
        let rtype_usage = r.resource_type.clone();
        let is_indexed_only = r.is_indexed_only;

        let mut meta_parts: Vec<String> = vec![r.resource_type.to_uppercase()];
        if !r.category.is_empty() {
            meta_parts.push(r.category.clone());
        }
        if !r.creator.is_empty() {
            meta_parts.push(r.creator.clone());
        }
        if !r.gear.is_empty() {
            meta_parts.push(r.gear.clone());
        }
        if let Some(cal) = r.input_level_dbu {
            meta_parts.push(format!("Cal {cal:+.1} dBu"));
        }
        if let Some(esr) = r.esr {
            meta_parts.push(format!("ESR {esr:.4}"));
        }
        if r.size_bytes > 0 {
            let kb = (r.size_bytes as f64) / 1024.0;
            if kb >= 1024.0 {
                meta_parts.push(format!("{:.1} MB", kb / 1024.0));
            } else {
                meta_parts.push(format!("{:.0} KB", kb.max(1.0)));
            }
        }
        let meta = meta_parts.join(" · ");

        let fav_el = if !r.library_id.is_empty() {
            el().size(20.0, 20.0)
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if is_fav {
                        s.client.ext.resource_favorites.remove(&rid_fav);
                    } else {
                        s.client.ext.resource_favorites.insert(rid_fav.clone());
                    }
                    s.proto.send("setResourceFavorite", json!({ "resourceId": rid_fav, "favorite": !is_fav }));
                })
                .child(text(if is_fav { "★" } else { "☆" }).font(theme.ui_font(12.0, 600.0)).color(if is_fav { theme.warning() } else { theme.text_muted() }))
        } else {
            el().size(20.0, 20.0)
                .center()
                .child(icon_el(&s.assets, "ui-folder", 11.5, theme.text_muted()))
        };

        let mut row_el = row()
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(7.0)
            .center_y()
            .child(skinned_button(
                &format!("tlib/chk/{}", r.key),
                theme,
                &s.assets,
                if is_checked { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(if is_checked { "✓" } else { "" }),
                Some(18.0),
                18.0,
                9.5,
                false,
                move |s| {
                    if s.tones_lib_selected.contains(&rkey_chk) {
                        s.tones_lib_selected.remove(&rkey_chk);
                    } else {
                        s.tones_lib_selected.insert(rkey_chk.clone());
                    }
                },
            ))
            .child(fav_el)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if s.tones_lib_expanded_id.as_deref() == Some(rkey_exp.as_str()) {
                            s.tones_lib_expanded_id = None;
                        } else {
                            s.tones_lib_expanded_id = Some(rkey_exp.clone());
                            if !rid_usage.is_empty() {
                                s.proto.query_resource_usage(&rtype_usage, &rid_usage);
                            }
                        }
                    })
                    // Drag the name onto the floating chain strip to load it on an effect.
                        .drag_payload(crate::app_state::LibraryResourceDrag {
                            resource_type: r.resource_type.clone(),
                            library_id: r.library_id.clone(),
                            file_path: r.file_path.clone(),
                            name: r.name.clone(),
                            category: r.category.clone(),
                            indexed_only: r.is_indexed_only,
                        })
                        .drag_preview_label(r.name.clone())
                        .on_payload_drag_start({
                            let d = crate::app_state::LibraryResourceDrag {
                                resource_type: r.resource_type.clone(),
                                library_id: r.library_id.clone(),
                                file_path: r.file_path.clone(),
                                name: r.name.clone(),
                                category: r.category.clone(),
                                indexed_only: r.is_indexed_only,
                            };
                            move |s: &mut AppState, _p, _tx| s.dragging_library = Some(d.clone())
                        })
                        .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                            s.dragging_library = None;
                            s.library_drop_hover = None;
                        })
                    .child(text(r.name.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate())
                    .child(text(meta).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).truncate()),
            );

        // Problem status chips (not found / offline)
        if r.index_status.eq_ignore_ascii_case("missing") || r.index_status.eq_ignore_ascii_case("not_found") {
            row_el = row_el.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.error(), 0.18))
                    .child(text("⚠ not found").font(theme.ui_font(8.0, 700.0)).color(theme.error())),
            );
        } else if r.index_status.eq_ignore_ascii_case("offline") {
            row_el = row_el.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.warning(), 0.18))
                    .child(text("⚠ offline").font(theme.ui_font(8.0, 700.0)).color(theme.warning())),
            );
        }

        if is_indexed_only {
            row_el = row_el.child(skinned_button(
                &format!("tlib/addlib/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-plus"),
                Some("Add to Library"),
                None,
                22.0,
                9.5,
                rpath_add.is_empty(),
                move |s| {
                    s.proto.save_local_library_resource(&rpath_add, &rtype_add, &rname_add, false);
                    s.client.set_toast(format!("Added '{rname_add}' to Library"));
                },
            ));
        }

        if !r.architecture_version.is_empty() {
            row_el = row_el.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(theme.accent_tint())
                    .child(text(r.architecture_version.as_str()).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
            );
        }

        // Load on the node that fits it (the same target the ▶ listen uses).
        let compat_nid: Option<String> = library_load_target(s, &r.resource_type, &r.category);

        let is_listening = s.audition.as_ref().is_some_and(|a| a.current_key == r.key);
        let row_listen = r.clone();
        let listen_target = library_load_target(s, &r.resource_type, &r.category).is_some();
        row_el = row_el.child(skinned_button(
            &format!("tlib/listen/{}", r.key),
            theme,
            &s.assets,
            if is_listening { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-play"),
            None,
            Some(22.0),
            22.0,
            10.0,
            !listen_target,
            move |s| audition_row(s, &row_listen),
        ));

        row_el = row_el
            .child(skinned_button(
                &format!("tlib/use/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some("Load on Node"),
                None,
                22.0,
                10.0,
                compat_nid.is_none(),
                move |s| {
                    if let Some(nid) = &compat_nid {
                        if is_indexed_only {
                            s.proto.set_node_resource_with_path(&mut s.client, nid, &rtype_use, "", &rpath_use, 0);
                        } else {
                            s.proto.set_node_resource(&mut s.client, nid, &rtype_use, &rid_use, 0);
                        }
                        s.selected_node_id = nid.clone();
                        s.page = Page::Chain;
                    }
                },
            ))
            .child(skinned_button(
                &format!("tlib/rev/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-folder"),
                None,
                Some(22.0),
                22.0,
                10.5,
                fpath_rev.is_empty(),
                move |s| {
                    s.proto.send("revealFileInFolder", json!({ "path": fpath_rev }));
                },
            ));

        if !is_indexed_only && !rid_del.is_empty() {
            row_el = row_el.child(skinned_button(
                &format!("tlib/del/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-trash"),
                None,
                Some(22.0),
                22.0,
                10.5,
                false,
                move |s| {
                    s.ask_confirm(
                        "Delete Library Resource?",
                        format!("Remove '{rname_del}' from your Resource Library?"),
                        "Delete",
                        ConfirmAction::DeleteLibraryResource(rtype_del.clone(), rid_del.clone()),
                    );
                },
            ));
        }

        let mut row_card = col()
            .key(format!("tlib/row/{}", r.key))
            .w_full()
            .radius(6.0)
            .fill(if is_checked { theme.accent_tint() } else { theme.card() })
            .border(if is_listening { 1.5 } else { 1.0 }, if is_checked || is_expanded || is_listening { theme.accent() } else { theme.border() })
            .child(row_el);

        if is_expanded {
            let rname_init = r.name.clone();
            let rtags_init = r.tags.join(", ");
            let mut details = col()
                .w_full()
                .px(12.0)
                .pb(10.0)
                .gap(6.0)
                .child(el().w_full().h(1.0).fill(theme.border()));

            if !r.file_path.is_empty() {
                details = details.child(
                    text(format!("Path: {}", r.file_path))
                        .font(theme.ui_font(9.5, 400.0))
                        .color(theme.text_muted())
                        .truncate(),
                );
            }
            if !s.client.ext.resource_usage_text.is_empty()
                && !r.library_id.is_empty()
                && s.client.ext.resource_usage_id == r.library_id
            {
                details = details.child(
                    text(format!("Usage: {}", s.client.ext.resource_usage_text))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_secondary()),
                );
            }
            if is_editing {
                let save_rid = r.library_id.clone();
                let save_rt = r.resource_type.clone();
                let save_ieid = r.index_entry_id.clone();
                let save_indexed = is_indexed_only;
                details = details.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            row().grow(1.0).h(26.0).px(6.0).center_y().radius(5.0).fill(theme.input()).border(1.0, theme.border()).child(
                                text_input(&s.tones_lib_edit_name, theme.ui_font(10.5, 500.0))
                                    .label("Resource name")
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.tones_lib_edit_name),
                            ),
                        )
                        .child(
                            row().grow(1.0).h(26.0).px(6.0).center_y().radius(5.0).fill(theme.input()).border(1.0, theme.border()).child(
                                text_input(&s.tones_lib_edit_tags, theme.ui_font(10.5, 400.0))
                                    .label("Tags (comma separated)")
                                    .placeholder("tags, comma, separated", theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.tones_lib_edit_tags),
                            ),
                        )
                        .child(skinned_button("tlib/ed-save", theme, &s.assets, ButtonLook::Primary, Some("ui-check"), Some("Save"), None, 24.0, 9.5, false, move |s| {
                            let new_name = s.tones_lib_edit_name.text.trim().to_string();
                            let new_tags: Vec<String> = s
                                .tones_lib_edit_tags
                                .text
                                .split(',')
                                .map(|x| x.trim().to_string())
                                .filter(|x| !x.is_empty())
                                .collect();
                            if save_indexed && !save_ieid.is_empty() {
                                s.proto.update_local_index_entry(&save_ieid, &new_name, &new_tags);
                            } else if !save_rid.is_empty() {
                                s.proto.update_library_resource(&save_rt, &save_rid, &new_name, &new_tags);
                            }
                            s.tones_lib_editing_id = None;
                        }))
                        .child(skinned_button("tlib/ed-cancel", theme, &s.assets, ButtonLook::Tool, None, Some("Cancel"), None, 24.0, 9.5, false, |s| {
                            s.tones_lib_editing_id = None;
                        })),
                );
            } else {
                let mut tags_r = row().w_full().gap(4.0).center_y().wrap();
                for tg in &r.tags {
                    tags_r = tags_r.child(
                        el().px(5.0)
                            .py(1.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.text(), 0.08))
                            .child(text(format!("#{tg}")).font(theme.ui_font(9.0, 500.0)).color(theme.text_muted())),
                    );
                }
                tags_r = tags_r.child(spacer()).child(skinned_button(
                    &format!("tlib/edit/{}", r.key),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-pencil"),
                    Some("Edit Name / Tags"),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.tones_lib_editing_id = Some(rkey_edit.clone());
                        s.tones_lib_edit_name = rune::TextEdit::new(&rname_init);
                        s.tones_lib_edit_tags = rune::TextEdit::new(&rtags_init);
                    },
                ));
                details = details.child(tags_r);
            }
            row_card = row_card.child(details);
        }

        list_col = list_col.child(if indented { row().w_full().pl(28.0).child(row_card.grow(1.0).min_w(0.0)) } else { row_card });
    }

    if total_pages > 1 || (include_index && idx.has_more) {
        let mut pager = row()
            .w_full()
            .pt(8.0)
            .justify_center()
            .center_y()
            .gap(10.0);
        if total_pages > 1 {
            pager = pager
                .child(skinned_button("tlib/prev-p", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Prev"), None, 24.0, 10.0, page == 0, |s| {
                    s.tones_lib_page = s.tones_lib_page.saturating_sub(1);
                }))
                .child(text(format!("Page {} / {}", page + 1, total_pages)).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary()))
                .child(skinned_button("tlib/next-p", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), Some("Next"), None, 24.0, 10.0, page + 1 >= total_pages, |s| {
                    s.tones_lib_page += 1;
                }));
        }
        if include_index && idx.has_more {
            let next_offset = idx.items.len();
            let remaining = idx.query_total.saturating_sub(next_offset);
            pager = pager.child(skinned_button(
                "tlib/load-more",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(&format!("Load More (+200 of {remaining} left)")),
                None,
                24.0,
                10.0,
                idx.loading,
                move |s| {
                    let (scope, folder_path, library_filter) = if let Some(fp) = s.tones_lib_source.strip_prefix("folder:") {
                        ("subfolders", fp.to_string(), "")
                    } else if s.tones_lib_source == "all_folders" {
                        ("all", String::new(), "")
                    } else {
                        ("all", String::new(), "notIn")
                    };
                    let q = s.tones_lib_search.text.trim().to_string();
                    let kind = s.tones_lib_kind.clone();
                    let sort = s.tones_lib_sort.clone();
                    let tags = library_query_tags(s);
                    s.proto.query_local_index(
                        &mut s.client,
                        scope,
                        &folder_path,
                        &q,
                        &kind,
                        library_filter,
                        false,
                        &sort,
                        &tags,
                        next_offset,
                        200,
                    );
                },
            ));
        }
        list_col = list_col.child(pager);
    }

    if combined.is_empty() {
        let empty_msg = if idx.loading {
            "Searching indexed files…"
        } else {
            "No models or IRs match the current filters."
        };
        list_col = list_col.child(
            el().w_full()
                .py(32.0)
                .center()
                .child(text(empty_msg).font(theme.ui_font(12.0, 500.0)).color(theme.text_muted())),
        );
    }

    let mut lib_center = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(8.0)
        .child(toolbar);
    let _ = &lib_tag_bar;
    if sel_cnt > 0 {
        lib_center = lib_center.child(bulk_bar);
    }
    lib_center = lib_center.child(build_audition_bar(s, theme, &combined));
    if !s.client.ext.resource_cleanup_summary.is_empty() {
        lib_center = lib_center.child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(text(s.client.ext.resource_cleanup_summary.as_str()).font(theme.ui_font(10.5, 500.0)).color(theme.text_secondary()).grow(1.0).min_w(0.0))
                .child(skinned_button("tlib/clr-sum", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(18.0), 18.0, 9.0, false, |s| {
                    s.client.ext.resource_cleanup_summary.clear();
                })),
        );
    }
    lib_center = lib_center.child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list_col));

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(rail)
        .child(el().w(1.0).h_full().fill(theme.border()))
        .child(lib_center)
}

pub fn open_publish_modal(s: &mut AppState) {
    let signed_in = s.client.ext.community_user.is_some()
        || !s.client.ext.setting_str("toneSharing.sessionId", "").is_empty();
    if !signed_in {
        s.ts_auth_modal_open = true;
        s.client.ext.community_auth_step = "email".to_string();
        s.client.ext.community_auth_error.clear();
        return;
    }
    if let Some(p) = &s.client.active_preset {
        s.ts_publish_title = rune::TextEdit::new(&p.name);
        s.ts_publish_desc = rune::TextEdit::new(&p.description);
        s.ts_publish_tags = rune::TextEdit::new(&p.tags.join(", "));
    } else {
        s.ts_publish_title = rune::TextEdit::new(&s.client.preset_title());
        s.ts_publish_desc = rune::TextEdit::new("");
        s.ts_publish_tags = rune::TextEdit::new("");
    }
    s.client.ext.community_publish = crate::model_ext::ToneSharingPublishState::default();
    s.ts_publish_modal_open = true;
}

/// Tone Sharing Email/Code Sign-In Modal.
pub fn build_ts_auth_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_auth_modal_open {
        return el();
    }
    let step = s.client.ext.community_auth_step.as_str();
    let busy = s.client.ext.community_auth_busy;
    let err = s.client.ext.community_auth_error.as_str();

    let body = if step == "code" {
        col()
            .w_full()
            .gap(10.0)
            .child(text(format!("Enter the 6-digit verification code sent to {}", s.ts_auth_email.text.trim())).font(theme.ui_font(11.5, 400.0)).color(theme.modal_text_secondary()))
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.ts_auth_code, theme.ui_font(13.0, 600.0))
                            .label("Verification code")
                            .placeholder("123456", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.ts_auth_code)
                            .on_submit(|s: &mut AppState, _tx| {
                                let email = s.ts_auth_email.text.clone();
                                let code = s.ts_auth_code.text.clone();
                                s.proto.ts_auth_verify(&mut s.client, &email, &code);
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(skinned_button("tsa/back", theme, &s.assets, ButtonLook::Edged, None, Some("Back"), None, 28.0, 11.0, busy, |s| {
                        s.client.ext.community_auth_step = "email".to_string();
                    }))
                    .child(skinned_button("tsa/verify", theme, &s.assets, ButtonLook::Primary, None, Some(if busy { "Verifying…" } else { "Verify & Sign In" }), None, 28.0, 11.0, busy || s.ts_auth_code.text.trim().is_empty(), |s| {
                        let email = s.ts_auth_email.text.clone();
                        let code = s.ts_auth_code.text.clone();
                        s.proto.ts_auth_verify(&mut s.client, &email, &code);
                    })),
            )
    } else if step == "done" {
        col()
            .w_full()
            .gap(10.0)
            .child(text(format!("Signed in as {}", s.client.ext.community_account_name)).font(theme.ui_font(12.5, 600.0)).color(theme.success()))
            .child(row().w_full().justify_end().child(skinned_button("tsa/done", theme, &s.assets, ButtonLook::Primary, None, Some("Done"), None, 28.0, 11.0, false, |s| {
                s.ts_auth_modal_open = false;
            })))
    } else {
        col()
            .w_full()
            .gap(10.0)
            .child(text("Sign in with your email address to publish presets, manage packs, and sync Tone Sharing.").font(theme.ui_font(11.5, 400.0)).color(theme.modal_text_secondary()))
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.ts_auth_email, theme.ui_font(12.0, 400.0))
                            .label("Email address")
                            .placeholder("you@example.com", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.ts_auth_email)
                            .on_submit(|s: &mut AppState, _tx| {
                                let email = s.ts_auth_email.text.clone();
                                s.proto.ts_auth_start(&mut s.client, &email);
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(skinned_button("tsa/cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Cancel"), None, 28.0, 11.0, false, |s| {
                        s.ts_auth_modal_open = false;
                    }))
                    .child(skinned_button("tsa/send", theme, &s.assets, ButtonLook::Primary, None, Some(if busy { "Sending…" } else { "Send Sign-In Code" }), None, 28.0, 11.0, busy || !s.ts_auth_email.text.contains('@'), |s| {
                        let email = s.ts_auth_email.text.clone();
                        s.proto.ts_auth_start(&mut s.client, &email);
                    })),
            )
    };

    let card = col()
        .key("ts-auth/card")
        .w(420.0)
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
                .child(text("Sign In to Tone Sharing").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("tsa/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.ts_auth_modal_open = false;
                })),
        )
        .child(if !err.is_empty() {
            text(err).font(theme.ui_font(11.0, 600.0)).color(theme.error())
        } else {
            el()
        })
        .child(body);

    el().key("ts-auth/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_auth_modal_open = false)
        .child(card)
}

/// Publish Active Preset to Community Tone Sharing modal.
pub fn build_ts_publish_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_publish_modal_open {
        return el();
    }
    let pub_st = &s.client.ext.community_publish;
    let busy = matches!(pub_st.step.as_str(), "building" | "uploading" | "publishing");
    let status_banner = match pub_st.step.as_str() {
        "building" => text("Building preset archive on engine…").font(theme.ui_font(11.5, 600.0)).color(theme.accent()),
        "uploading" => text("Uploading preset archive to Tone Sharing…").font(theme.ui_font(11.5, 600.0)).color(theme.accent()),
        "publishing" => text("Publishing item…").font(theme.ui_font(11.5, 600.0)).color(theme.accent()),
        "done" => text(format!("Published successfully! Item ID: {}", pub_st.published_item_id)).font(theme.ui_font(11.5, 600.0)).color(theme.success()),
        "error" => text(format!("Error: {}", pub_st.error)).font(theme.ui_font(11.5, 600.0)).color(theme.error()),
        _ => el(),
    };

    let card = col()
        .key("ts-pub/card")
        .w(480.0)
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
                .child(text("Publish Preset to Tone Sharing").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("tsp/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.ts_publish_modal_open = false;
                })),
        )
        .child(
            col().w_full().gap(4.0)
                .child(text("TITLE").font(theme.ui_font(9.5, 700.0)).color(theme.modal_text_secondary()))
                .child(row().w_full().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                    text_input(&s.ts_publish_title, theme.ui_font(12.0, 500.0))
                        .label("Preset title")
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.ts_publish_title),
                )),
        )
        .child(
            col().w_full().gap(4.0)
                .child(text("DESCRIPTION").font(theme.ui_font(9.5, 700.0)).color(theme.modal_text_secondary()))
                .child(row().w_full().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                    text_input(&s.ts_publish_desc, theme.ui_font(12.0, 400.0))
                        .label("Description")
                        .placeholder("Describe your tone, pickup & guitar setup…", theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.ts_publish_desc),
                )),
        )
        .child(
            col().w_full().gap(4.0)
                .child(text("TAGS (COMMA-SEPARATED)").font(theme.ui_font(9.5, 700.0)).color(theme.modal_text_secondary()))
                .child(row().w_full().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                    text_input(&s.ts_publish_tags, theme.ui_font(11.5, 400.0))
                        .label("Tags")
                        .placeholder("metal, high-gain, lead", theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.ts_publish_tags),
                )),
        )
        .child(status_banner)
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("tsp/cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Close"), None, 28.0, 11.0, false, |s| {
                    s.ts_publish_modal_open = false;
                }))
                .child(skinned_button("tsp/go", theme, &s.assets, ButtonLook::Primary, Some("ui-share"), Some(if busy { "Publishing…" } else { "Publish Now" }), None, 28.0, 11.0, busy || s.ts_publish_title.text.trim().is_empty(), |s| {
                    let pid = s.client.active_preset_id.clone();
                    let title = s.ts_publish_title.text.trim().to_string();
                    let desc = s.ts_publish_desc.text.trim().to_string();
                    let tags: Vec<String> = s
                        .ts_publish_tags
                        .text
                        .split(',')
                        .map(|t| t.trim().to_string())
                        .filter(|t| !t.is_empty())
                        .collect();
                    s.proto.ts_begin_publish(&mut s.client, &pid, &title, &desc, tags);
                })),
        );

    el().key("ts-pub/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_publish_modal_open = false)
        .child(card)
}

/// Community Pack Detail Modal (shows presets in pack with per-item Preview/Install & Install Full Pack).
pub fn build_ts_pack_detail_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pd) = &s.client.ext.community_pack_detail else {
        return el();
    };
    let pid = pd.id.clone();
    let title = pd.title.clone();
    let mut items_col = col().w_full().gap(6.0);
    if pd.loading {
        items_col = items_col.child(text("Loading pack contents…").font(theme.ui_font(12.0, 500.0)).color(theme.modal_text_muted()));
    } else if !pd.error.is_empty() {
        items_col = items_col.child(text(format!("Failed to load pack: {}", pd.error)).font(theme.ui_font(11.5, 600.0)).color(theme.error()));
    } else if pd.items.is_empty() {
        items_col = items_col.child(text("No individual items listed; click Install Full Pack to download.").font(theme.ui_font(11.5, 400.0)).color(theme.modal_text_muted()));
    } else {
        for it in &pd.items {
            let iid_p = it.item_id.clone();
            let t_p = it.title.clone();
            let iid_i = it.item_id.clone();
            let t_i = it.title.clone();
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
                        col().grow(1.0).min_w(0.0)
                            .child(text(it.title.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()).truncate())
                            .child(if !it.description.is_empty() {
                                text(it.description.as_str()).font(theme.ui_font(10.0, 400.0)).color(theme.modal_text_muted()).truncate()
                            } else {
                                el()
                            }),
                    )
                    .child(skinned_button(&format!("tspd/prev/{}", it.item_id), theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 24.0, 10.0, false, move |s| {
                        if s.client.ext.prior_preset_before_preview.is_empty() {
                            s.client.ext.prior_preset_before_preview = s.client.active_preset_id.clone();
                        }
                        s.client.ext.previewing_community_title = t_p.clone();
                        s.proto.send("previewCommunityItem", json!({ "itemId": iid_p, "title": t_p }));
                    }))
                    .child(skinned_button(&format!("tspd/inst/{}", it.item_id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Install"), None, 24.0, 10.0, false, move |s| {
                        s.proto.send("installCommunityItem", json!({ "itemId": iid_i, "title": t_i }));
                    })),
            );
        }
    }

    let card = col()
        .key("ts-pack/card")
        .w(540.0)
        .h((s.viewport[1] - 64.0).clamp(360.0, 640.0))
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
                .gap(8.0)
                .child(text(pd.title.as_str()).font(theme.title_font(15.0)).color(theme.modal_text()).truncate().grow(1.0).min_w(0.0))
                .child(skinned_button("tspd/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.client.ext.community_pack_detail = None;
                })),
        )
        .child(text(format!("by {}", pd.creator_name)).font(theme.ui_font(10.5, 500.0)).color(theme.modal_text_muted()))
        .child(if !pd.description.is_empty() {
            text(pd.description.as_str()).font(theme.ui_font(11.5, 400.0)).color(theme.modal_text_secondary())
        } else {
            el()
        })
        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(items_col))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("tspd/close", theme, &s.assets, ButtonLook::Edged, None, Some("Close"), None, 28.0, 11.0, false, |s| {
                    s.client.ext.community_pack_detail = None;
                }))
                .child(skinned_button("tspd/inst-all", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Install Full Pack"), None, 28.0, 11.0, false, move |s| {
                    s.proto.send("installCommunityPack", json!({ "packId": pid, "title": title }));
                    s.client.set_toast(format!("Downloading & installing pack '{title}'…"));
                    s.client.ext.community_pack_detail = None;
                })),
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

/// Community Item Detail Modal (full description, tags, creator stats, Preview, Install, Open in Web).
pub fn build_ts_item_detail_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(item) = &s.client.ext.community_item_detail else {
        return el();
    };
    let iid_prev = item.id.clone();
    let title_prev = item.title.clone();
    let iid_inst = item.id.clone();
    let title_inst = item.title.clone();
    let iid_web = item.id.clone();
    let is_pack = item.kind.eq_ignore_ascii_case("pack");

    let mut tags_row = row().w_full().gap(5.0).wrap();
    for tg in &item.tags {
        tags_row = tags_row.child(
            el().px(6.0)
                .py(2.0)
                .radius(4.0)
                .fill(set_alpha(theme.text(), 0.08))
                .child(text(format!("#{tg}")).font(theme.ui_font(9.5, 600.0)).color(theme.modal_text_secondary())),
        );
    }

    let rating_str = if item.rating > 0.05 {
        format!(" · ★ {:.1}", item.rating)
    } else {
        String::new()
    };
    let fav_str = if item.favorites > 0 {
        format!(" · ♥ {}", item.favorites)
    } else {
        String::new()
    };

    let card = col()
        .key("ts-item/card")
        .w(500.0)
        .max_h((s.viewport[1] - 64.0).max(320.0))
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
                .gap(8.0)
                .child(text(item.title.as_str()).font(theme.title_font(15.5)).color(theme.modal_text()).truncate().grow(1.0).min_w(0.0))
                .child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(theme.accent_tint())
                        .child(text(item.kind.to_uppercase()).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                )
                .child(skinned_button("tsid/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.client.ext.community_item_detail = None;
                })),
        )
        .child(
            text(format!("by {} · {} downloads{rating_str}{fav_str}", item.creator_name, item.downloads))
                .font(theme.ui_font(10.5, 500.0))
                .color(theme.modal_text_muted()),
        )
        .child(if !item.description.is_empty() {
            text(item.description.as_str()).font(theme.ui_font(12.0, 400.0)).color(theme.modal_text_secondary())
        } else {
            text("No description provided.").font(theme.ui_font(11.5, 400.0)).color(theme.modal_text_muted())
        })
        .child(if !item.tags.is_empty() { tags_row } else { el() })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .pt(4.0)
                .child(skinned_button("tsid/web", theme, &s.assets, ButtonLook::Tool, Some("ui-share"), Some("Open in Browser"), None, 28.0, 10.5, false, move |s| {
                    let seg = if is_pack { "pack" } else { "item" };
                    s.proto.open_url(&format!("https://api-guitar.soundshed.com/share/{seg}/{iid_web}"));
                }))
                .child(spacer())
                .child(skinned_button("tsid/prev", theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 28.0, 10.5, is_pack, move |s| {
                    if s.client.ext.prior_preset_before_preview.is_empty() {
                        s.client.ext.prior_preset_before_preview = s.client.active_preset_id.clone();
                    }
                    s.client.ext.previewing_community_title = title_prev.clone();
                    s.proto.send("previewCommunityItem", json!({ "itemId": iid_prev, "title": title_prev }));
                    s.client.set_toast(format!("Downloading preview for '{title_prev}'…"));
                    s.client.ext.community_item_detail = None;
                }))
                .child(skinned_button("tsid/inst", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Install"), None, 28.0, 10.5, false, move |s| {
                    s.proto.send("installCommunityItem", json!({ "itemId": iid_inst, "title": title_inst }));
                    s.client.set_toast(format!("Installing '{title_inst}'…"));
                    s.client.ext.community_item_detail = None;
                })),
        );

    el().key("ts-item/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.client.ext.community_item_detail = None)
        .child(card)
}

/// The Models & IRs tag filter as `queryLocalIndex` takes it.
pub fn library_query_tags(s: &AppState) -> Vec<String> {
    let t = s.tones_lib_tag_filter.trim();
    if t.is_empty() { Vec::new() } else { vec![t.to_string()] }
}
