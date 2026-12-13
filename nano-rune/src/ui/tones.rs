#![allow(dead_code)]

use crate::app_state::{AppState, PendingPresetAction, PresetFilter};
use crate::model::Page;
use crate::theme::{Theme, set_alpha};
use crate::ui::setlist;
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Full 4-tab WebView Tones Panel (`sharing-panel.html` + `tones-local-presets.html` + `tones-tone3000.html` + `tones-models.html`):
/// 0 = Community Presets, 1 = Your Presets (+ Setlist Builder), 2 = TONE3000, 3 = Library (Models & IRs).
pub fn build_tones_page(s: &AppState, theme: &Theme) -> El {
    let tab_btn = |idx: usize, label: &'static str| {
        let active = s.tones_tab == idx;
        col()
            .key(format!("tones/tab/{idx}"))
            .h(36.0)
            .px(16.0)
            .center()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_tab = idx;
                if idx == 0 && s.client.ext.community_items.is_empty() && !s.client.ext.community_loading {
                    let sec = match s.tones_community_section { 1 => "packs", _ => "items" };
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
            })
            .child(
                text(label)
                    .font(theme.ui_font(11.5, if active { 700.0 } else { 500.0 }).tracking(0.6))
                    .color(if active { theme.accent() } else { theme.text_secondary() }),
            )
            .child(
                el().absolute(8.0, 34.0)
                    .w_full()
                    .h(2.0)
                    .fill(if active { theme.accent() } else { Color::TRANSPARENT }),
            )
    };

    let show_community = s.client.ext.feature_enabled("toneSharing");
    let show_t3k = s.client.ext.feature_enabled("tone3000");
    let show_lib = s.client.ext.feature_enabled("resourceLibrary");

    let mut tab_bar = row()
        .w_full()
        .h(38.0)
        .px(14.0)
        .gap(4.0)
        .center_y()
        .fill(theme.bar());
    if show_community {
        tab_bar = tab_bar.child(tab_btn(0, "Community Presets"));
    }
    tab_bar = tab_bar.child(tab_btn(1, "Your Presets"));
    if show_t3k {
        tab_bar = tab_bar.child(tab_btn(2, "TONE3000"));
    }
    if show_lib {
        tab_bar = tab_bar.child(tab_btn(3, "Library (Models & IRs)"));
    }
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
                    let restore = if !s.client.ext.prior_preset_before_preview.is_empty() {
                        std::mem::take(&mut s.client.ext.prior_preset_before_preview)
                    } else {
                        s.client.active_preset_id.clone()
                    };
                    s.proto.load_preset(&restore);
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
        3 if show_lib => 3,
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
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(body)
}

// ── Tab 0: Community Presets (Tone Sharing) ────────────────────────────────────

fn build_community_tab(s: &AppState, theme: &Theme) -> El {
    let nav_item = |idx: usize, label: &'static str, sec: &'static str| {
        let active = s.tones_community_section == idx;
        row()
            .key(format!("com/nav/{idx}"))
            .w_full()
            .h(30.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.45) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_community_section = idx;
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

    let sidebar = col()
        .w(202.0)
        .h_full()
        .padding(12.0)
        .gap(6.0)
        .fill(theme.surface())
        .child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(text("TONE SHARING").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(text(acct_label).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate())
                .child(if signed_in {
                    row()
                        .w_full()
                        .gap(4.0)
                        .child(skinned_button("com/publish-open", theme, &s.assets, ButtonLook::Primary, Some("ui-share"), Some("Publish"), None, 22.0, 9.5, false, |s| {
                            open_publish_modal(s);
                        }))
                        .child(skinned_button("com/signout", theme, &s.assets, ButtonLook::Tool, None, Some("Sign Out"), None, 22.0, 9.5, false, |s| {
                            s.proto.ts_auth_logout(&mut s.client);
                        }))
                } else {
                    skinned_button("com/signin-open", theme, &s.assets, ButtonLook::Primary, None, Some("Sign In…"), None, 24.0, 10.0, false, |s| {
                        s.ts_auth_modal_open = true;
                        s.client.ext.community_auth_step = "email".to_string();
                        s.client.ext.community_auth_error.clear();
                    })
                }),
        )
        .child(nav_item(0, "Presets", "items"))
        .child(nav_item(1, "Packs", "packs"))
        .child(nav_item(2, "Installed", "installed"))
        .child(nav_item(3, "My Content", "mine"))
        .child(spacer())
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(skinned_button("com/view-cards", theme, &s.assets, if !s.tones_community_list_view { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Cards"), None, 24.0, 10.5, false, |s| s.tones_community_list_view = false))
                .child(skinned_button("com/view-list", theme, &s.assets, if s.tones_community_list_view { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("List"), None, 24.0, 10.5, false, |s| s.tones_community_list_view = true)),
        );

    let toolbar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .max_w(360.0)
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(icon_el(&s.assets, "ui-search", 12.5, theme.text_muted()))
                .child(
                    text_input(&s.tones_community_search, theme.ui_font(11.5, 400.0))
                        .label("Search community tones")
                        .placeholder("Search community presets & packs…", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_community_search),
                ),
        )
        .child(skinned_button("com/search", theme, &s.assets, ButtonLook::Primary, Some("ui-search"), Some("Search"), None, 30.0, 11.0, false, |s| {
            let sec = match s.tones_community_section {
                1 => "packs",
                2 => "installed",
                3 => "mine",
                _ => "items",
            };
            let q = s.tones_community_search.text.clone();
            s.proto.fetch_community(&mut s.client, sec, &q);
        }))
        .child(skinned_button("com/refresh", theme, &s.assets, ButtonLook::Edged, None, Some("Refresh"), None, 30.0, 11.0, false, |s| {
            let sec = match s.tones_community_section {
                1 => "packs",
                2 => "installed",
                3 => "mine",
                _ => "items",
            };
            let q = s.tones_community_search.text.clone();
            s.proto.fetch_community(&mut s.client, sec, &q);
        }));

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
        for item in &s.client.ext.community_items {
            let iid = item.id.clone();
            let title = item.title.clone();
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
                .child(text(format!("by {} · {} downloads", item.creator_name, item.downloads)).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                .child(if !item.description.is_empty() {
                    text(item.description.as_str()).font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary()).truncate()
                } else {
                    el()
                })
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
                                s.client.toast = Some(format!("Uninstalling {title_un}…"));
                            })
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
                                    s.client.toast = Some(format!("Downloading & installing pack '{title_inst}'…"));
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
                                    s.client.toast = Some(format!("Downloading preview for '{title_prev}'…"));
                                }))
                                .child(skinned_button(&format!("com/inst/{}", item.id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Install"), None, 24.0, 10.0, false, move |s| {
                                    s.proto.send("installCommunityItem", json!({ "itemId": id_inst, "title": title_inst }));
                                    s.client.toast = Some(format!("Installing '{title_inst}'…"));
                                }))
                        })
                        .child(if s.tones_community_section == 3 && !item.installed {
                            let id_del = item.id.clone();
                            skinned_button(&format!("com/del/{}", item.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                                s.proto.ts_delete_item(&s.client, &id_del);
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
                .gap(12.0)
                .child(toolbar)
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
            match s.tones_local_filter {
                PresetFilter::All => true,
                PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            }
        })
        .filter(|p| query.is_empty() || p.name.to_lowercase().contains(&query) || p.category.to_lowercase().contains(&query))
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
        let id_c = id.clone();
        let id_del = id.clone();
        let mut r = row()
            .key(format!("tl/fld/{id}"))
            .w_full()
            .h(28.0)
            .pl(10.0 + (depth as f32) * 12.0)
            .pr(6.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.45) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_local_folder = id_c.clone();
                s.tones_presets_page = 0;
            })
            .child(text(name).font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.text() }).truncate().grow(1.0).min_w(0.0))
            .child(text(format!("{count}")).font(theme.ui_font(9.5, 600.0)).color(theme.text_muted()));
        if deletable {
            r = r.child(skinned_button(&format!("tl/fdel/{id}"), theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(18.0), 18.0, 8.5, false, move |s| {
                s.proto.delete_preset_folder(&id_del);
                if s.tones_local_folder == id_del {
                    s.tones_local_folder.clear();
                }
            }));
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
        .w(192.0)
        .h_full()
        .padding(10.0)
        .gap(3.0)
        .fill(theme.surface())
        .scroll(ScrollSpec::default())
        .child(text("FOLDERS").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
        .child(make_fld("".into(), "All Presets".into(), s.client.preset_list.len(), 0, false))
        .child(make_fld("__recents__".into(), "Recents".into(), s.client.ext.preset_recents.len(), 0, false))
        .child(make_fld("__favorites__".into(), "Favourites".into(), s.client.favorite_preset_ids.len(), 0, false));

    for fr in folder_rows {
        folder_rail = folder_rail.child(fr);
    }

    let filter_btn = |lbl: &'static str, f: PresetFilter| {
        skinned_button(&format!("tl/f/{lbl}"), theme, &s.assets, if s.tones_local_filter == f { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
            s.tones_local_filter = f;
            s.tones_presets_page = 0;
        })
    };

    let toolbar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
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
                    text_input(&s.tones_local_search, theme.ui_font(11.5, 400.0))
                        .label("Search your presets")
                        .placeholder("Search presets…", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_local_search),
                ),
        )
        .child(filter_btn("All", PresetFilter::All))
        .child(filter_btn("User", PresetFilter::User))
        .child(filter_btn("Factory", PresetFilter::Factory))
        .child(skinned_button("tl/sort", theme, &s.assets, if s.tones_local_sort_rating { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(if s.tones_local_sort_rating { "Top Rated" } else { "Name A-Z" }), None, 26.0, 10.5, false, |s| s.tones_local_sort_rating = !s.tones_local_sort_rating))
        .child(spacer())
        .child(text(format!("{} presets", filtered.len())).font(theme.ui_font(10.5, 600.0)).color(theme.text_muted()))
        .child(skinned_button("tl/sl-toggle", theme, &s.assets, if s.tones_local_setlist_open { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-pads"), Some("Setlist"), None, 26.0, 10.5, false, |s| s.tones_local_setlist_open = !s.tones_local_setlist_open));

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
                el().size(14.0, 16.0)
                    .center()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.proto.set_preset_rating(&mut s.client, &pid_r, if rating == st { 0 } else { st });
                    })
                    .child(text(if st <= rating { "★" } else { "☆" }).font(theme.ui_font(11.0, 600.0)).color(if st <= rating { theme.warning() } else { set_alpha(theme.text_muted(), 0.4) })),
            );
        }

        cards.push(
            col()
                .key(format!("tl/card/{}", p.id))
                .grow(1.0)
                .min_w(0.0)
                .padding(12.0)
                .gap(8.0)
                .radius(10.0)
                .fill(if active { theme.accent_tint() } else { theme.card() })
                .border(if active { 1.5 } else { 1.0 }, if active { theme.accent() } else { theme.border() })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(text(p.name.as_str()).font(theme.title_font(13.0)).color(if active { theme.accent() } else { theme.text() }).truncate().grow(1.0).min_w(0.0))
                        .child(
                            el().size(22.0, 22.0)
                                .center()
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav))
                                .child(icon_el(&s.assets, if fav { "ui-heart-filled" } else { "ui-heart" }, 13.0, if fav { theme.preset_favorite() } else { theme.text_muted() })),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(stars)
                        .child(spacer())
                        .child(text(if p.source == "factory" { "Factory" } else { "User" }).font(theme.ui_font(9.5, 600.0)).color(theme.text_muted())),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(skinned_button(&format!("tl/det/{}", p.id), theme, &s.assets, ButtonLook::Edged, None, Some("Details"), None, 24.0, 10.5, false, move |s| {
                            s.open_preset_details(&pid_det);
                        }))
                        .child(spacer())
                        .child(skinned_button(&format!("tl/load/{}", p.id), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Primary }, None, Some(if active { "Loaded" } else { "Load" }), None, 24.0, 10.5, false, move |s| {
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

    let mut root_row = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(folder_rail)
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
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(grid)),
        );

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
        let is_ir = tone.category.eq_ignore_ascii_case("ir");
        let rtype = if is_ir { "ir" } else { "nam" };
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
            let murl = m.download_url.clone();
            let tid = tone.id.clone();
            let creator = tone.creator.clone();
            let gear = tone.gear.clone();
            let mname2 = mname.clone();
            let murl2 = murl.clone();
            let mid2 = mid.clone();
            let creator2 = creator.clone();
            let gear2 = gear.clone();
            models_col = models_col.child(
                row()
                    .key(format!("t3k/m/{}", m.id))
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(text(m.name.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).grow(1.0).min_w(0.0).truncate())
                    .child(if !m.architecture.is_empty() {
                        el().px(5.0).py(1.0).radius(4.0).fill(theme.accent_tint()).child(text(m.architecture.as_str()).font(theme.ui_font(9.5, 700.0)).color(theme.accent()))
                    } else {
                        el()
                    })
                    .child(skinned_button(&format!("t3k/prev/{}", m.id), theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 24.0, 10.0, murl.is_empty(), move |s| {
                        let nid = s.selected_node_id.clone();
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
                        s.client.toast = Some(format!("Downloading & previewing {mname}…"));
                    }))
                    .child(skinned_button(&format!("t3k/imp/{}", m.id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Import"), None, 24.0, 10.0, murl2.is_empty(), move |s| {
                        s.proto.send("importRemoteResource", json!({
                            "requestId": format!("t3k-imp-{mid2}"),
                            "provider": "tone3000",
                            "resourceType": rtype,
                            "resourceId": format!("tone3000:{mid2}"),
                            "url": murl2,
                            "name": mname2,
                            "category": gear2,
                            "source": "tone3000",
                            "sourceId": mid2,
                            "metadata": {
                                "provider": "tone3000",
                                "providerKey": mid2,
                                "creatorName": creator2,
                                "gear": gear2,
                                "modelUrl": murl2,
                            }
                        }));
                        s.client.toast = Some(format!("Downloading & importing {mname2}…"));
                    }))
                    .child(skinned_button(&format!("t3k/web/{}", m.id), theme, &s.assets, ButtonLook::Tool, Some("ui-share"), None, Some(24.0), 24.0, 10.5, false, move |s| {
                        s.proto.open_url(&format!("https://www.tone3000.com/tones/{tid}"));
                    })),
            );
        }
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
                    .gap(10.0)
                    .child(skinned_button("t3k/back", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Back"), None, 28.0, 11.0, false, |s| s.client.ext.t3k_selected_tone = None))
                    .child(text(tone.title.as_str()).font(theme.title_font(16.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                    .child(text(format!("by {}", tone.creator)).font(theme.ui_font(11.5, 500.0)).color(theme.text_muted())),
            )
            .child(text(tone.description.as_str()).font(theme.ui_font(11.5, 400.0)).color(theme.text_secondary()))
            .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(models_col));
    }

    let mode_btn = |idx: usize, lbl: &'static str, mode: &'static str| {
        skinned_button(&format!("t3k/mode/{idx}"), theme, &s.assets, if s.tones_t3k_mode == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 11.0, false, move |s| {
            s.tones_t3k_mode = idx;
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
        ("ir", "Cabinets / IRs"),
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
                        .on_edit(|s: &mut AppState| &mut s.tones_t3k_search),
                ),
        )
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
                            .child(text(format!("{} models · {} ↓", tone.models.len().max(1), tone.downloads)).font(theme.ui_font(10.0, 600.0)).color(theme.text_secondary()))
                            .child(spacer())
                            .child(if !tone.architecture.is_empty() {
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
    is_indexed_only: bool,
    size_bytes: u64,
}

fn build_models_library_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_lib_search.text.trim().to_lowercase();
    let idx = &s.client.ext.local_index;
    let total_library_count: usize = s.client.resources.values().map(|v| v.len()).sum();

    let src = s.tones_lib_source.as_str();
    let is_folder_source = src == "all_folders" || src.starts_with("folder:");
    let include_library = src == "all" || src == "library" || src == "favorites";
    let include_index = src == "all" || is_folder_source;

    let mut lib_rows: Vec<UnifiedLibRow> = Vec::new();
    if include_library {
        for (rtype, list) in &s.client.resources {
            if s.tones_lib_kind != "all" && !rtype.eq_ignore_ascii_case(&s.tones_lib_kind) {
                continue;
            }
            for r in list {
                if src == "favorites" && !s.client.ext.resource_favorites.contains(&r.id) {
                    continue;
                }
                if s.tones_lib_arch != "any" && !r.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                    continue;
                }
                if !query.is_empty()
                    && !r.name.to_lowercase().contains(&query)
                    && !r.category.to_lowercase().contains(&query)
                    && !r.creator.to_lowercase().contains(&query)
                    && !r.gear.to_lowercase().contains(&query)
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
                    is_indexed_only: false,
                    size_bytes: 0,
                });
            }
        }
        lib_rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }

    let mut idx_rows: Vec<UnifiedLibRow> = Vec::new();
    if include_index {
        for item in &idx.items {
            if s.tones_lib_kind != "all" && !item.resource_type.eq_ignore_ascii_case(&s.tones_lib_kind) {
                continue;
            }
            if s.tones_lib_arch != "any" && !item.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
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
                is_indexed_only: !item.already_in_library || item.library_id.is_empty(),
                size_bytes: item.size_bytes,
            });
        }
    }

    let lib_match_count = lib_rows.len();
    let idx_total_matches = if include_index {
        if s.tones_lib_arch == "any" {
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
            .px(10.0)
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
            .child(
                text(lbl)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );
        if let Some(cnt) = badge {
            r = r.child(
                text(format!("{cnt}"))
                    .font(theme.ui_font(9.5, 600.0))
                    .color(if active { theme.accent() } else { theme.text_muted() }),
            );
        }
        r
    };

    let all_badge = if idx.total_entries > 0 {
        // Approximate combined badge when index is populated
        Some(total_library_count.max(idx.total_entries))
    } else {
        Some(total_library_count)
    };

    let mut rail = col()
        .w(208.0)
        .h_full()
        .padding(10.0)
        .gap(4.0)
        .fill(theme.surface())
        .scroll(ScrollSpec::default())
        .child(text("SOURCES").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
        .child(src_btn("all".into(), "All Resources".into(), all_badge))
        .child(src_btn("library".into(), "Library".into(), Some(total_library_count)))
        .child(src_btn("favorites".into(), "★ Favourites".into(), Some(s.client.ext.resource_favorites.len())))
        .child(src_btn(
            "all_folders".into(),
            "All Folders".into(),
            if idx.total_entries > 0 { Some(idx.total_entries) } else { None },
        ));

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
        rail = rail
            .child(el().w_full().h(1.0).my(4.0).fill(theme.border()))
            .child(text("WATCHED FOLDERS").font(theme.ui_font(8.5, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(2.0));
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

    rail = rail
        .child(el().w_full().h(1.0).my(4.0).fill(theme.border()))
        .child(skinned_button("tlib/add-folder", theme, &s.assets, ButtonLook::Edged, Some("ui-plus"), Some("Add Folder…"), None, 26.0, 10.5, false, |s| {
            s.proto.send("browseResourceFolder", json!({}));
        }))
        .child(skinned_button("tlib/import-nam", theme, &s.assets, ButtonLook::Tool, None, Some("Import NAM…"), None, 26.0, 10.5, false, |s| {
            s.proto.send("browseModel", json!({}));
        }))
        .child(skinned_button("tlib/import-ir", theme, &s.assets, ButtonLook::Tool, None, Some("Import IR…"), None, 26.0, 10.5, false, |s| {
            s.proto.send("browseIR", json!({}));
        }));

    let kind_chip = |id: &'static str, lbl: &'static str| {
        skinned_button(&format!("tlib/k/{id}"), theme, &s.assets, if s.tones_lib_kind == id { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
            s.tones_lib_kind = id.to_string();
            s.tones_lib_page = 0;
        })
    };
    let arch_chip = |id: &'static str, lbl: &'static str| {
        skinned_button(&format!("tlib/a/{id}"), theme, &s.assets, if s.tones_lib_arch == id { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
            s.tones_lib_arch = id.to_string();
            s.tones_lib_page = 0;
        })
    };
    let sort_lbl = match s.tones_lib_sort.as_str() {
        "newest" => "Sort: Newest",
        "size" => "Sort: Size",
        _ => "Sort: Name",
    };

    let count_label = if idx.loading && combined.is_empty() {
        "Searching…".to_string()
    } else if include_index && idx.has_more {
        format!("{} items ({} loaded)", display_total, combined.len())
    } else {
        format!("{display_total} items")
    };

    let toolbar = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .wrap()
        .child(
            row()
                .grow(1.0)
                .min_w(160.0)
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
                    text_input(&s.tones_lib_search, theme.ui_font(11.5, 400.0))
                        .label("Search library models and IRs")
                        .placeholder("Search NAM models & IRs…", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.tones_lib_search),
                ),
        )
        .child(kind_chip("all", "All"))
        .child(kind_chip("nam", "NAM"))
        .child(kind_chip("ir", "IR"))
        .child(arch_chip("any", "Any Arch"))
        .child(arch_chip("A2", "A2"))
        .child(arch_chip("A1", "A1"))
        .child(skinned_button("tlib/sort", theme, &s.assets, ButtonLook::Edged, None, Some(sort_lbl), None, 26.0, 10.0, false, |s| {
            s.tones_lib_sort = match s.tones_lib_sort.as_str() {
                "name" => "newest".to_string(),
                "newest" => "size".to_string(),
                _ => "name".to_string(),
            };
            s.tones_lib_page = 0;
            s.client.ext.local_index.last_query_sig.clear();
        }))
        .child(spacer())
        .child(text(count_label).font(theme.ui_font(10.5, 600.0)).color(theme.text_muted()))
        .child(skinned_button("tlib/rescan", theme, &s.assets, ButtonLook::Tool, None, Some(if idx.running { "Scanning…" } else { "Rescan" }), None, 26.0, 10.5, false, |s| {
            s.proto.send("requestResourceLibrary", json!({}));
            s.proto.send("reindexLocalFolders", json!({}));
            s.proto.send("getLocalIndexStatus", json!({}));
            s.client.ext.local_index.last_query_sig.clear();
        }));

    const PAGE_SIZE: usize = 50;
    let total_pages = (combined.len() + PAGE_SIZE - 1) / PAGE_SIZE;
    let page = if total_pages == 0 { 0 } else { s.tones_lib_page.min(total_pages - 1) };
    let start_i = page * PAGE_SIZE;

    let mut list_col = col().w_full().gap(4.0);
    for r in combined.iter().skip(start_i).take(PAGE_SIZE) {
        let is_fav = !r.library_id.is_empty() && s.client.ext.resource_favorites.contains(&r.library_id);
        let rid_fav = r.library_id.clone();
        let rid_use = r.library_id.clone();
        let rpath_use = r.file_path.clone();
        let rtype_use = r.resource_type.clone();
        let rid_del = r.library_id.clone();
        let rtype_del = r.resource_type.clone();
        let fpath_rev = r.file_path.clone();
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
            .key(format!("tlib/row/{}", r.key))
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .hover_border(theme.accent())
            .child(fav_el)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(r.name.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate())
                    .child(text(meta).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).truncate()),
            );

        if is_indexed_only {
            row_el = row_el.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.08))
                    .child(text("FOLDER").font(theme.ui_font(8.0, 700.0)).color(theme.text_muted())),
            );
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
                s.selected_node_id.is_empty(),
                move |s| {
                    let nid = s.selected_node_id.clone();
                    if is_indexed_only {
                        s.proto.set_node_resource_with_path(&mut s.client, &nid, &rtype_use, "", &rpath_use, 0);
                    } else {
                        s.proto.set_node_resource(&mut s.client, &nid, &rtype_use, &rid_use, 0);
                    }
                    s.page = Page::Chain;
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
                    s.proto.send("deleteLibraryResource", json!({ "resourceType": rtype_del, "resourceId": rid_del }));
                },
            ));
        }

        list_col = list_col.child(row_el);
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
                    s.proto.query_local_index(
                        &mut s.client,
                        scope,
                        &folder_path,
                        &q,
                        &kind,
                        library_filter,
                        false,
                        &sort,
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

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(rail)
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
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list_col)),
        )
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
        .max_h((s.viewport[1] - 64.0).max(360.0))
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
                    s.client.toast = Some(format!("Downloading & installing pack '{title}'…"));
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
