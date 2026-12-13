#![allow(dead_code)]

use crate::app_state::{AppState, PresetFilter};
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

    let tab_bar = row()
        .w_full()
        .h(38.0)
        .px(14.0)
        .gap(4.0)
        .center_y()
        .fill(theme.bar())
        .child(tab_btn(0, "Community Presets"))
        .child(tab_btn(1, "Your Presets"))
        .child(tab_btn(2, "TONE3000"))
        .child(tab_btn(3, "Library (Models & IRs)"))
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
                    let pid = s.client.active_preset_id.clone();
                    s.proto.load_preset(&pid);
                }))
        } else {
            el()
        });

    let body = match s.tones_tab {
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

    let sidebar = col()
        .w(190.0)
        .h_full()
        .padding(12.0)
        .gap(6.0)
        .fill(theme.surface())
        .child(
            col()
                .w_full()
                .padding(10.0)
                .gap(4.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(text("TONE SHARING").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(text(if s.client.ext.community_account_name.is_empty() { "Browse as Guest" } else { s.client.ext.community_account_name.as_str() }).font(theme.ui_font(11.5, 600.0)).color(theme.text())),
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
                        .child(if item.installed {
                            let id_un = item.id.clone();
                            let title_un = title.clone();
                            skinned_button(&format!("com/uninst/{}", item.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), Some("Uninstall"), None, 24.0, 10.5, false, move |s| {
                                s.proto.send("deleteInstalledPresetArchive", json!({ "id": id_un }));
                                s.client.toast = Some(format!("Uninstalling {title_un}…"));
                            })
                        } else {
                            let id_prev = iid.clone();
                            let title_prev = title.clone();
                            let kind_prev = item.kind.clone();
                            skinned_button(&format!("com/prev/{}", item.id), theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 24.0, 10.5, false, move |s| {
                                s.client.ext.previewing_community_title = title_prev.clone();
                                s.proto.send("previewCommunityItem", json!({ "id": id_prev, "kind": kind_prev }));
                                s.client.toast = Some(format!("Requested preview for {title_prev}"));
                            })
                        })
                        .child(skinned_button(&format!("com/open/{}", item.id), theme, &s.assets, ButtonLook::Primary, Some("ui-share"), Some("Open"), None, 24.0, 10.5, false, {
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
            .on_press(move |s: &mut AppState| s.tones_local_folder = id_c.clone())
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
        skinned_button(&format!("tl/f/{lbl}"), theme, &s.assets, if s.tones_local_filter == f { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.tones_local_filter = f)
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

    let cols = if s.tones_local_setlist_open && s.viewport[0] < 1300.0 { 2 } else { 3 };
    let mut cards: Vec<El> = Vec::new();
    for p in &filtered {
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
                            s.preset_details_id = Some(pid_det.clone());
                        }))
                        .child(spacer())
                        .child(skinned_button(&format!("tl/load/{}", p.id), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Primary }, None, Some(if active { "Loaded" } else { "Load" }), None, 24.0, 10.5, false, move |s| {
                            s.proto.load_preset(&pid_load);
                            s.page = Page::Chain;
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
                        s.proto.send("previewRemoteResource", json!({
                            "resourceType": rtype,
                            "url": murl,
                            "name": mname,
                            "source": "tone3000",
                            "sourceId": mid,
                            "creator": creator,
                            "gear": gear,
                        }));
                        s.client.toast = Some(format!("Previewing {mname}…"));
                    }))
                    .child(skinned_button(&format!("t3k/imp/{}", m.id), theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Import"), None, 24.0, 10.0, murl2.is_empty(), move |s| {
                        s.proto.send("importRemoteResource", json!({
                            "resourceType": rtype,
                            "url": murl2,
                            "name": mname2,
                            "source": "tone3000",
                            "sourceId": mid2,
                            "creator": creator2,
                            "gear": gear2,
                        }));
                        s.client.toast = Some(format!("Importing {mname2} to library…"));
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

fn build_models_library_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_lib_search.text.to_lowercase();
    let mut all_res: Vec<&crate::model::LibraryResource> = Vec::new();
    for (rtype, list) in &s.client.resources {
        if s.tones_lib_kind != "all" && !rtype.eq_ignore_ascii_case(&s.tones_lib_kind) {
            continue;
        }
        for r in list {
            if s.tones_lib_source == "favorites" && !s.client.ext.resource_favorites.contains(&r.id) {
                continue;
            } else if let Some(folder_prefix) = s.tones_lib_source.strip_prefix("folder:") {
                if !r.file_path.to_lowercase().starts_with(&folder_prefix.to_lowercase()) {
                    continue;
                }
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
            all_res.push(r);
        }
    }
    all_res.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    let src_btn = |id: String, lbl: String| {
        let active = s.tones_lib_source == id;
        let id_c = id.clone();
        row()
            .key(format!("tlib/src/{id}"))
            .w_full()
            .h(28.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_lib_source = id_c.clone();
                s.tones_lib_page = 0;
            })
            .child(text(lbl).font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.text() }).truncate())
    };

    let mut rail = col()
        .w(192.0)
        .h_full()
        .padding(10.0)
        .gap(4.0)
        .fill(theme.surface())
        .scroll(ScrollSpec::default())
        .child(text("SOURCES").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
        .child(src_btn("all".into(), "All Resources".into()))
        .child(src_btn("library".into(), "Library".into()))
        .child(src_btn("favorites".into(), "★ Favourites".into()));

    if !s.client.ext.watch_folders.is_empty() {
        rail = rail
            .child(el().w_full().h(1.0).my(4.0).fill(theme.border()))
            .child(text("WATCHED FOLDERS").font(theme.ui_font(8.5, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(2.0));
        for wf in &s.client.ext.watch_folders {
            let short = std::path::Path::new(wf)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(wf.as_str())
                .to_string();
            rail = rail.child(src_btn(format!("folder:{wf}"), short));
        }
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
        skinned_button(&format!("tlib/k/{id}"), theme, &s.assets, if s.tones_lib_kind == id { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.tones_lib_kind = id.to_string())
    };
    let arch_chip = |id: &'static str, lbl: &'static str| {
        skinned_button(&format!("tlib/a/{id}"), theme, &s.assets, if s.tones_lib_arch == id { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.tones_lib_arch = id.to_string())
    };

    let toolbar = row()
        .w_full()
        .gap(6.0)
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
        .child(spacer())
        .child(text(format!("{} items", all_res.len())).font(theme.ui_font(10.5, 600.0)).color(theme.text_muted()))
        .child(skinned_button("tlib/rescan", theme, &s.assets, ButtonLook::Tool, None, Some("Rescan"), None, 26.0, 10.5, false, |s| {
            s.proto.send("requestResourceLibrary", json!({}));
            s.proto.send("reindexLocalFolders", json!({}));
        }));

    const PAGE_SIZE: usize = 50;
    let total_pages = (all_res.len() + PAGE_SIZE - 1) / PAGE_SIZE;
    let page = if total_pages == 0 { 0 } else { s.tones_lib_page.min(total_pages - 1) };
    let start_i = page * PAGE_SIZE;

    let mut list_col = col().w_full().gap(4.0);
    for r in all_res.iter().skip(start_i).take(PAGE_SIZE) {
        let is_fav = s.client.ext.resource_favorites.contains(&r.id);
        let rid_fav = r.id.clone();
        let rid_use = r.id.clone();
        let rtype_use = r.resource_type.clone();
        let rid_del = r.id.clone();
        let rtype_del = r.resource_type.clone();
        let fpath_rev = r.file_path.clone();
        let meta = [r.resource_type.to_uppercase(), r.category.clone(), r.creator.clone(), r.gear.clone()]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

        list_col = list_col.child(
            row()
                .key(format!("tlib/row/{}", r.id))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .child(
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
                        .child(text(if is_fav { "★" } else { "☆" }).font(theme.ui_font(12.0, 600.0)).color(if is_fav { theme.warning() } else { theme.text_muted() })),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(text(r.name.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate())
                        .child(text(meta).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).truncate()),
                )
                .child(if !r.architecture_version.is_empty() {
                    el().px(5.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(text(r.architecture_version.as_str()).font(theme.ui_font(8.5, 700.0)).color(theme.accent()))
                } else {
                    el()
                })
                .child(skinned_button(&format!("tlib/use/{}", r.id), theme, &s.assets, ButtonLook::Edged, None, Some("Load on Node"), None, 22.0, 10.0, s.selected_node_id.is_empty(), move |s| {
                    let nid = s.selected_node_id.clone();
                    s.proto.set_node_resource(&mut s.client, &nid, &rtype_use, &rid_use, 0);
                    s.page = Page::Chain;
                }))
                .child(skinned_button(&format!("tlib/rev/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-folder"), None, Some(22.0), 22.0, 10.5, fpath_rev.is_empty(), move |s| {
                    s.proto.send("revealFileInFolder", json!({ "filePath": fpath_rev }));
                }))
                .child(skinned_button(&format!("tlib/del/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(22.0), 22.0, 10.5, false, move |s| {
                    s.proto.send("deleteLibraryResource", json!({ "resourceType": rtype_del, "resourceId": rid_del }));
                })),
        );
    }
    if total_pages > 1 {
        list_col = list_col.child(
            row()
                .w_full()
                .pt(8.0)
                .justify_center()
                .center_y()
                .gap(10.0)
                .child(skinned_button("tlib/prev-p", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Prev"), None, 24.0, 10.0, page == 0, |s| {
                    s.tones_lib_page = s.tones_lib_page.saturating_sub(1);
                }))
                .child(text(format!("Page {} / {}", page + 1, total_pages)).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary()))
                .child(skinned_button("tlib/next-p", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), Some("Next"), None, 24.0, 10.0, page + 1 >= total_pages, |s| {
                    s.tones_lib_page += 1;
                })),
        );
    }
    if all_res.is_empty() {
        list_col = list_col.child(el().w_full().py(32.0).center().child(text("No models or IRs match the current filters.").font(theme.ui_font(12.0, 500.0)).color(theme.text_muted())));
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
