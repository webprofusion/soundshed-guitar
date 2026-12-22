//! Tones → Library (Models & IRs) tab (`tones-models.html`, `tonesPanel/models/*`, `resourceRow.ts`).
//!
//! Uses the shared WebView-parity `ResourceRow` (`resource_rows.rs`): checkbox, 36×36 thumbnail,
//! title + status/usage badges, quiet dot-separated metadata, and the 4 compact icon actions
//! (`▶` Listen, `★` Favourite, `ℹ` Details, `⋯` More actions) — never a "Load On Node" button.

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args};
use crate::model::LibraryResource;
use crate::name_order::compare_names;
use crate::saved_filters::{LibraryFilter, SavedFilter, to_setting, with_saved};
use crate::theme::{Theme, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::resource_rows::{
    ResourceRowCallbacks, ResourceRowData, ResourceRowHost, build_pack_header_row, build_resource_row, name_within_pack,
};
use crate::ui::side_menu::with_menu;
use crate::ui::tones::{audition_row, build_audition_bar, library_load_target, library_query_tags};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};
use serde_json::json;
use std::collections::{BTreeSet, HashMap, HashSet};

/// One line of the Library list: a pack's header, or a row (indented inside an open pack).
enum LibLine {
    Pack {
        key: String,
        title: String,
        count: usize,
        creator: String,
        rtype: String,
        image_url: String,
        open: bool,
    },
    Row(usize, Option<String>),
}

use crate::ui::resource_rows::pack_title_from_names;

fn kind_matches(rtype: &str, category: &str, kind_filter: &str) -> bool {
    match kind_filter {
        "" | "all" => true,
        "nam" => rtype.eq_ignore_ascii_case("nam"),
        "ir" => rtype.eq_ignore_ascii_case("ir"),
        cat_f if cat_f.starts_with("cat:") => {
            let want = &cat_f[4..];
            let norm = category.trim().to_lowercase().replace('_', " ");

            match want {
                "amp" => {
                    rtype.eq_ignore_ascii_case("nam")
                        && (norm == "amp" || norm == "amps" || norm == "amplifier" || norm == "amplifiers")
                }
                "pedal" => rtype.eq_ignore_ascii_case("nam") && (norm == "pedal" || norm == "pedals"),
                "preamp" => {
                    rtype.eq_ignore_ascii_case("nam")
                        && (norm == "preamp" || norm == "preamps" || norm == "pre-amp" || norm == "pre-amps")
                }
                "full-rig" => {
                    rtype.eq_ignore_ascii_case("nam")
                        && (norm == "full-rig" || norm == "full rig" || norm == "full-rigs" || norm == "full rigs")
                }
                "cab" => {
                    rtype.eq_ignore_ascii_case("ir")
                        && (norm.is_empty()
                            || norm == "cab"
                            || norm == "cabs"
                            || norm == "cabinet"
                            || norm == "cabinets"
                            || norm == "cab ir"
                            || norm == "cab irs")
                }
                "reverb" => {
                    rtype.eq_ignore_ascii_case("ir")
                        && (norm == "reverb" || norm == "reverbs" || norm == "reverb ir" || norm == "reverb irs")
                }
                other => norm == other,
            }
        }
        _ => true,
    }
}

pub fn build_models_library_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_lib_search.text.trim().to_lowercase();
    let tag_filter = s.tones_lib_tag_filter.trim().to_lowercase();
    let creator_filter = s.tones_lib_creator_filter.trim().to_lowercase();
    let idx = &s.client.ext.local_index;
    let total_library_count: usize = s.client.resources.values().map(|v| v.len()).sum();

    let src = s.tones_lib_source.as_str();
    let is_folder_source = src == "all_folders" || src.starts_with("folder:");
    let include_library = src == "all" || src == "library" || src == "favorites";
    let extra = &s.tones_lib_extra_filter;
    let include_index = (src == "all" || is_folder_source) && !extra.is_active();
    let fav_only = src == "favorites" || s.tones_lib_favorites_only;

    // Collect tags & content-hash copy counts across library
    let mut lib_tags: BTreeSet<String> = BTreeSet::new();
    let mut hash_counts: HashMap<String, usize> = HashMap::new();
    let mut lib_by_id: HashMap<&str, &LibraryResource> = HashMap::new();

    for (rtype, list) in &s.client.resources {
        for r in list {
            lib_by_id.insert(r.id.as_str(), r);
            let h = r.content_hash.trim();

            if !h.is_empty() {
                *hash_counts.entry(format!("{rtype}:{h}")).or_insert(0) += 1;
            }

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

    let mut lib_rows: Vec<ResourceRowData> = Vec::new();
    let mut seen_lib_ids: HashSet<String> = HashSet::new();

    if include_library {
        for (rtype, list) in &s.client.resources {
            for r in list {
                seen_lib_ids.insert(r.id.clone());

                if !kind_matches(rtype, &r.category, &s.tones_lib_kind) {
                    continue;
                }

                if fav_only && !s.client.ext.resource_favorites.contains(&r.id) {
                    continue;
                }

                if s.tones_lib_arch != "any" && !r.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                    continue;
                }

                if s.tones_lib_source_filter != "any"
                    && !s.tones_lib_source_filter.is_empty()
                    && !r.origin.eq_ignore_ascii_case(&s.tones_lib_source_filter)
                {
                    continue;
                }

                match s.tones_lib_status_filter.as_str() {
                    "in_use" if !r.in_use => continue,
                    "unused" if r.in_use => continue,
                    "not_found" if !r.file_missing => continue,
                    _ => {}
                }

                if !extra.admits(r) {
                    continue;
                }

                if !tag_filter.is_empty() && !r.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                    continue;
                }

                if !creator_filter.is_empty() && !r.creator.eq_ignore_ascii_case(&creator_filter) {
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

                let copies = if r.content_hash.trim().is_empty() {
                    1
                } else {
                    hash_counts
                        .get(&format!("{rtype}:{}", r.content_hash.trim()))
                        .copied()
                        .unwrap_or(1)
                };
                lib_rows.push(ResourceRowData::from_library(r, copies));
            }
        }
    }

    let mut idx_rows: Vec<ResourceRowData> = Vec::new();

    if include_index {
        for item in &idx.items {
            if src == "all"
                && (item.already_in_library || (!item.library_id.is_empty() && seen_lib_ids.contains(&item.library_id)))
            {
                continue;
            }

            if !kind_matches(&item.resource_type, &item.category, &s.tones_lib_kind) {
                continue;
            }

            if s.tones_lib_arch != "any" && !item.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                continue;
            }

            if !tag_filter.is_empty() && !item.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                continue;
            }

            if !creator_filter.is_empty() && !item.creator.eq_ignore_ascii_case(&creator_filter) {
                continue;
            }

            if s.tones_lib_status_filter == "not_found"
                && !item.index_status.eq_ignore_ascii_case("missing")
                && !item.index_status.eq_ignore_ascii_case("not_found")
            {
                continue;
            }

            let lib_match = if !item.library_id.is_empty() {
                lib_by_id.get(item.library_id.as_str()).copied()
            } else {
                None
            };
            idx_rows.push(ResourceRowData::from_index(item, lib_match));
        }
    }

    let lib_match_count = lib_rows.len();
    let idx_total_matches = if include_index {
        if s.tones_lib_arch == "any" && tag_filter.is_empty() && creator_filter.is_empty() {
            idx.query_total.max(idx_rows.len())
        } else {
            idx_rows.len()
        }
    } else {
        0
    };
    let display_total = lib_match_count + idx_total_matches;

    let mut combined: Vec<ResourceRowData> = Vec::with_capacity(lib_rows.len() + idx_rows.len());
    combined.extend(lib_rows);
    combined.extend(idx_rows);

    match s.tones_lib_sort.as_str() {
        "modified" | "newest" => combined.sort_by(|a, b| {
            b.modified_ms
                .cmp(&a.modified_ms)
                .then_with(|| compare_names(&a.name, &b.name))
        }),
        "size" => combined.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| compare_names(&a.name, &b.name))
        }),
        "creator" => {
            combined.sort_by(|a, b| compare_names(&a.creator, &b.creator).then_with(|| compare_names(&a.name, &b.name)))
        }
        "in_use" => combined.sort_by(|a, b| b.in_use.cmp(&a.in_use).then_with(|| compare_names(&a.name, &b.name))),
        _ => combined.sort_by(|a, b| compare_names(&a.name, &b.name)),
    }

    // ── Left Source Rail (`models-rail`, 200px, Saved Filters under LIBRARY) ──
    let src_btn = |id: String, lbl: String, badge: Option<usize>| {
        let active = s.tones_lib_source == id;
        let id_c = id.clone();
        let mut r = row()
            .key(format!("tlib/src/{id}"))
            .role("button")
            .focusable(true)
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.55)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_lib_source = id_c.clone();
                s.tones_lib_extra_filter = LibraryFilter::default();
                s.tones_lib_places_open = false;
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            })
            .child(
                text(lbl)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(if active { theme.text() } else { theme.text_secondary() })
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
        Some(total_library_count)
    } else if idx.all_facet_total > 0 {
        Some(total_library_count + idx.all_facet_total)
    } else if idx.total_entries > 0 {
        Some(total_library_count.max(idx.total_entries))
    } else {
        Some(total_library_count)
    };

    let rail_heading = |t: &str| {
        text(t.to_uppercase())
            .font(theme.ui_font(9.5, 600.0).tracking(0.7))
            .color(theme.text_muted())
            .px(8.0)
            .pt(10.0)
            .pb(2.0)
    };
    let above = !s.is_wide();
    let mut rail = if above {
        col().w_full().h(180.0).px(10.0)
    } else {
        col().w(208.0).h_full().pl(16.0).pr(10.0)
    };
    rail = rail
        .py(10.0)
        .gap(2.0)
        .scroll(ScrollSpec::default())
        .child(src_btn("all".into(), tr("common.all").into(), all_badge))
        .child(rail_heading(tr("common.library")))
        .child(src_btn(
            "library".into(),
            tr("common.allLibrary").into(),
            Some(total_library_count),
        ))
        .child(src_btn(
            "favorites".into(),
            tr("common.favourites").into(),
            Some(s.client.ext.resource_favorites.len()),
        ));

    // Saved Filters sit right under Favourites in LIBRARY (matching tonesPanel/models/view.ts:63-73)
    for SavedFilter { name, filter } in s.saved_library_filters() {
        let name_del = name.clone();
        let described = filter.describe();
        rail = rail.child(
            row()
                .key(format!("tlib/sf/{name}"))
                .w_full()
                .h(26.0)
                .px(8.0)
                .gap(4.0)
                .center_y()
                .radius(6.0)
                .hover_fill(set_alpha(theme.text(), 0.06))
                .cursor(Cursor::Pointer)
                .help(described)
                .on_press(move |s: &mut AppState| s.apply_library_filter(&filter))
                .child(
                    text(&name)
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    skinned_button(
                        &format!("tlib/sf-del/{name}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(18.0),
                        18.0,
                        8.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("library.deleteSavedFilter"),
                                tr_args("library.deleteTheSavedFilter", &[("name", &name_del)]),
                                tr("common.delete"),
                                ConfirmAction::DeleteSavedFilter(name_del.clone()),
                            );
                        },
                    )
                    .help(tr("library.deleteThisSavedFilter")),
                ),
        );
    }

    rail = rail.child(rail_heading(tr("common.folders"))).child(src_btn(
        "all_folders".into(),
        tr("common.allFolders").into(),
        Some(idx.total_entries),
    ));

    let folder_list: Vec<(String, String, bool)> = if !s.client.ext.folder_roots.is_empty() {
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
                (r.path.clone(), lbl, r.exists)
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
                (wf.clone(), short, true)
            })
            .collect()
    };

    for (wf_path, wf_lbl, wf_exists) in folder_list {
        let wf_rm = wf_path.clone();
        let wf_lbl_rm = wf_lbl.clone();
        let wf_rev = wf_path.clone();
        let id = format!("folder:{wf_path}");
        let active = s.tones_lib_source == id;
        let id_c = id.clone();
        let wf_click = wf_path.clone();
        rail = rail.child(
            row()
                .key(format!("tlib/src/{id}"))
                .w_full()
                .h(28.0)
                .pl(8.0)
                .pr(4.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.55)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.tones_lib_source = id_c.clone();
                    s.tones_lib_extra_filter = LibraryFilter::default();
                    s.tones_lib_places_open = false;
                    s.tones_lib_browse_dir = wf_click.clone();
                    s.tones_lib_page = 0;
                    s.client.ext.local_index.last_query_sig.clear();
                    s.proto.list_resource_folder(&wf_click);
                })
                .child(icon_el(
                    &s.assets,
                    "ui-folder",
                    11.5,
                    if active { theme.accent() } else { theme.text_muted() },
                ))
                .child(
                    text(wf_lbl)
                        .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                        .color(if !wf_exists {
                            theme.warning()
                        } else if active {
                            theme.text()
                        } else {
                            theme.text_secondary()
                        })
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .children((!wf_exists).then(|| {
                    text("⚠")
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.warning())
                        .help(tr("library.driveNotConnected"))
                }))
                .child(crate::ui::widgets::icon_dropdown(
                    &format!("tlib/fmenu/{wf_path}"),
                    s,
                    theme,
                    "ui-more",
                    22.0,
                    22.0,
                    12.0,
                    vec![
                        DropdownItem::new(tr("tones.rescanLibrary"), false),
                        DropdownItem::new(tr("library.showInFolder"), false),
                        DropdownItem::new(tr("library.removeFromList2"), false),
                    ],
                    move |s, i| match i {
                        0 => {
                            s.proto.reindex_local_folders();
                            s.client.ext.local_index.last_query_sig.clear();
                        }
                        1 => s.proto.reveal_file_in_folder(&wf_rev),
                        _ => s.ask_confirm(
                            tr("library.removeFromList2"),
                            tr_args("library.removeFromTheListIts", &[("label", &wf_lbl_rm)]),
                            tr("common.remove"),
                            ConfirmAction::RemoveLibraryFolder(wf_rm.clone()),
                        ),
                    },
                )),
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
            .child(
                text(tr("library.addFolder"))
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.text_muted()),
            ),
    );

    // ── Toolbar (`tones-models.html`: Source (compact) | Search | Kind | ★ | Tags | Sort | Filters | ⋯ | Count)
    let has_active_filters = !query.is_empty()
        || s.tones_lib_kind != "all"
        || s.tones_lib_arch != "any"
        || s.tones_lib_favorites_only
        || !s.tones_lib_tag_filter.is_empty()
        || !s.tones_lib_creator_filter.is_empty()
        || s.tones_lib_source_filter != "any"
        || s.tones_lib_status_filter != "all"
        || extra.is_active();
    let scope_total = if include_index && !include_library {
        idx.total_entries
    } else if include_index {
        all_badge.unwrap_or(total_library_count)
    } else {
        total_library_count
    };
    let count_label = if idx.loading && combined.is_empty() {
        tr("common.searching").to_string()
    } else if include_index && idx.has_more {
        tr_args("tones.loaded", &[("total", &display_total), ("count", &combined.len())])
    } else if has_active_filters && scope_total > 0 && display_total != scope_total {
        tr_args("common.of", &[("count", &display_total), ("total", &scope_total)])
    } else {
        format!("{display_total}")
    };

    // Hierarchical Kind dropdown (All kinds, Models + categories, IRs + categories)
    let kinds: [(&str, &str); 9] = [
        ("all", tr("common.allKinds")),
        ("nam", tr("tones.namModels")),
        ("cat:amp", tr("common.amps")),
        ("cat:pedal", tr("common.pedals")),
        ("cat:preamp", tr("common.preamps")),
        ("cat:full-rig", tr("library.fullRigs")),
        ("ir", tr("common.irs")),
        ("cat:cab", tr("library.cabs")),
        ("cat:reverb", tr("library.reverbs")),
    ];
    let kind_cur = kinds.iter().position(|(k, _)| *k == s.tones_lib_kind).unwrap_or(0);
    let kind_dd = dropdown(
        "tlib/kind",
        s,
        theme,
        kinds[kind_cur].1,
        None,
        30.0,
        kinds
            .iter()
            .enumerate()
            .map(|(i, (k, l))| {
                let lbl = if k.starts_with("cat:") {
                    format!("   {l}")
                } else {
                    (*l).to_string()
                };
                DropdownItem::new(lbl, i == kind_cur)
            })
            .collect(),
        move |s, i| {
            if let Some(&(k, _)) = kinds.get(i) {
                s.tones_lib_kind = k.to_string();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }
        },
    );

    // Composable ★ Favourites toggle (hidden when rail is already on Favourites)
    let fav_toggle = if src != "favorites" {
        skinned_button(
            "tlib/fav-only",
            theme,
            &s.assets,
            if s.tones_lib_favorites_only {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some(if s.tones_lib_favorites_only {
                "ui-star-filled"
            } else {
                "ui-star"
            }),
            None,
            Some(30.0),
            30.0,
            13.0,
            false,
            |s| {
                s.tones_lib_favorites_only = !s.tones_lib_favorites_only;
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            },
        )
        .help(tr("common.favouritesOnly"))
    } else {
        el()
    };

    // Tags dropdown
    let tag_list: Vec<String> = lib_tags.iter().cloned().collect();
    let tag_cur = tag_list
        .iter()
        .position(|t| t.eq_ignore_ascii_case(&s.tones_lib_tag_filter));
    let tags_for_pick = tag_list.clone();
    let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
    tag_items.extend(
        tag_list
            .iter()
            .enumerate()
            .map(|(i, t)| DropdownItem::new(format!("#{t}"), tag_cur == Some(i))),
    );
    let tags_dd = dropdown(
        "tlib/tags",
        s,
        theme,
        &tag_cur
            .map(|i| format!("#{}", tag_list[i]))
            .unwrap_or_else(|| tr("common.tags").to_string()),
        None,
        30.0,
        tag_items,
        move |s, i| {
            s.tones_lib_tag_filter = if i == 0 {
                String::new()
            } else {
                tags_for_pick[i - 1].clone()
            };
            s.tones_lib_page = 0;
            s.client.ext.local_index.last_query_sig.clear();
        },
    );

    // 5 WebView Sort options
    let sorts: [(&str, &str); 5] = [
        ("name", tr("common.nameAZ")),
        ("modified", tr("common.newest")),
        ("size", tr("tones.largest")),
        ("creator", tr("common.creator")),
        ("in_use", tr("library.inUseFirst")),
    ];
    let sort_cur = sorts
        .iter()
        .position(|(k, _)| *k == s.tones_lib_sort || (s.tones_lib_sort == "newest" && *k == "modified"))
        .unwrap_or(0);
    let sort_dd = dropdown(
        "tlib/sort",
        s,
        theme,
        sorts[sort_cur].1,
        None,
        30.0,
        sorts
            .iter()
            .enumerate()
            .map(|(i, (_, l))| DropdownItem::new(*l, i == sort_cur))
            .collect(),
        move |s, i| {
            if let Some(&(k, _)) = sorts.get(i) {
                s.tones_lib_sort = k.to_string();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }
        },
    );

    // Rich Filters dropdown (Architecture + Source + Status + Group packs + Reset)
    let archs: [(&str, &str); 3] = [
        ("any", tr("tones.anyArchitecture")),
        ("A2", tr("tones.a2Models")),
        ("A1", tr("tones.a1Models")),
    ];
    let arch_cur = archs.iter().position(|(k, _)| *k == s.tones_lib_arch).unwrap_or(0);
    let origins: [(&str, &str); 4] = [
        ("any", tr("common.all")),
        ("built-in", tr("library.builtIn")),
        ("tone3000", tr("common.tone3000")),
        ("imported", tr("library.local")),
    ];
    let origin_cur = origins
        .iter()
        .position(|(k, _)| *k == s.tones_lib_source_filter)
        .unwrap_or(0);
    let statuses: [(&str, &str); 4] = [
        ("all", tr("common.all")),
        ("in_use", tr("common.inUse2")),
        ("unused", tr("common.unused")),
        ("not_found", tr("library.notFound")),
    ];
    let status_cur = statuses
        .iter()
        .position(|(k, _)| *k == s.tones_lib_status_filter)
        .unwrap_or(0);
    let group_packs_on = s.client.ext.setting_bool(
        app_config::RESOURCES_LIBRARY_GROUP_PACKS,
        app_config::RESOURCES_LIBRARY_GROUP_PACKS_DEFAULT,
    );
    let active_f_cnt = usize::from(arch_cur > 0) + usize::from(origin_cur > 0) + usize::from(status_cur > 0);
    let filters_lbl = if active_f_cnt > 0 {
        format!("{} ({active_f_cnt})", tr("common.filters"))
    } else {
        tr("common.filters").to_string()
    };
    let filters_dd = dropdown(
        "tlib/filters",
        s,
        theme,
        &filters_lbl,
        None,
        30.0,
        vec![
            DropdownItem::header(tr("common.architecture")),
            DropdownItem::new(tr("tones.anyArchitecture"), arch_cur == 0),
            DropdownItem::new(tr("tones.a2Models"), arch_cur == 1),
            DropdownItem::new(tr("tones.a1Models"), arch_cur == 2),
            DropdownItem::header(tr("common.source")),
            DropdownItem::new(tr("common.all"), origin_cur == 0),
            DropdownItem::new(tr("library.builtIn"), origin_cur == 1),
            DropdownItem::new(tr("common.tone3000"), origin_cur == 2),
            DropdownItem::new(tr("library.local"), origin_cur == 3),
            DropdownItem::header(tr("common.status")),
            DropdownItem::new(tr("common.all"), status_cur == 0),
            DropdownItem::new(tr("common.inUse2"), status_cur == 1),
            DropdownItem::new(tr("common.unused"), status_cur == 2),
            DropdownItem::new(tr("library.notFound"), status_cur == 3),
            DropdownItem::header(tr("tones.display")),
            DropdownItem::new(
                if group_packs_on {
                    format!("✓ {}", tr("common.groupPacks"))
                } else {
                    tr("common.groupPacks").to_string()
                },
                group_packs_on,
            ),
            DropdownItem::new(tr("tones.resetAllFilters"), false),
        ],
        move |s, i| match i {
            1..=3 => {
                s.tones_lib_arch = archs[i - 1].0.to_string();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }
            5..=8 => {
                s.tones_lib_source_filter = origins[i - 5].0.to_string();
                s.tones_lib_page = 0;
            }
            10..=13 => {
                s.tones_lib_status_filter = statuses[i - 10].0.to_string();
                s.tones_lib_page = 0;
            }
            15 => {
                let next = !s.client.ext.setting_bool(
                    app_config::RESOURCES_LIBRARY_GROUP_PACKS,
                    app_config::RESOURCES_LIBRARY_GROUP_PACKS_DEFAULT,
                );
                s.proto
                    .set_app_setting(&mut s.client, app_config::RESOURCES_LIBRARY_GROUP_PACKS, json!(next));
            }
            16 => {
                s.tones_lib_search = crate::text_field::TextEdit::new("");
                s.tones_lib_kind = "all".to_string();
                s.tones_lib_arch = "any".to_string();
                s.tones_lib_favorites_only = false;
                s.tones_lib_tag_filter.clear();
                s.tones_lib_creator_filter.clear();
                s.tones_lib_source_filter = "any".to_string();
                s.tones_lib_extra_filter = LibraryFilter::default();
                s.tones_lib_status_filter = "all".to_string();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }
            _ => {}
        },
    );

    // Tools ⋯ menu (includes storage readout & remove missing entries, matching models/tools.ts)
    let cleanup_on = s.client.ext.feature_enabled("resourceCleanup") && s.client.ext.feature_enabled("resourceLibrary");
    let total_bytes: u64 = s
        .client
        .resources
        .values()
        .flat_map(|v| v.iter())
        .map(|r| r.size_bytes)
        .sum();
    let mut more_items: Vec<DropdownItem> = Vec::new();
    let mut more_actions: Vec<&'static str> = Vec::new();
    more_items.push(DropdownItem::new(tr("tones.importNamModel"), false));
    more_actions.push("importNam");
    more_items.push(DropdownItem::new(tr("tones.importIr"), false));
    more_actions.push("importIr");
    more_items.push(DropdownItem::new(
        if idx.running {
            tr("common.scanning")
        } else {
            tr("tones.rescanLibrary")
        },
        false,
    ));
    more_actions.push("rescan");

    if idx.missing_locations > 0 {
        more_items.push(DropdownItem::new(
            tr_args("tones.removeMissing", &[("missingLocations", &idx.missing_locations)]),
            false,
        ));
        more_actions.push("removeMissing");
    }

    more_items.push(DropdownItem::new(tr("common.manageTags"), false));
    more_actions.push("manageTags");

    if cleanup_on {
        more_items.push(DropdownItem::new(tr("tones.removeUnused"), false));
        more_actions.push("cleanup");
    }

    if total_bytes > 0 {
        let mb = total_bytes as f64 / (1024.0 * 1024.0);
        more_items.push(DropdownItem::header(tr_args(
            "tones.libraryStorageMb",
            &[("value", &format!("{:.1}", mb))],
        )));
        more_actions.push("noop");
    }

    let more_dd = crate::ui::widgets::icon_dropdown(
        "tlib/more",
        s,
        theme,
        "ui-more",
        30.0,
        30.0,
        14.0,
        more_items,
        move |s, i| match more_actions.get(i).copied() {
            Some("importNam") => s.proto.send("browseModel", json!({})),
            Some("importIr") => s.proto.send("browseIR", json!({})),
            Some("rescan") => {
                s.proto.request_resource_library();
                s.proto.reindex_local_folders();
                s.proto.get_local_index_status();
                s.client.ext.local_index.last_query_sig.clear();
            }
            Some("removeMissing") => {
                s.proto.remove_missing_local_index_entries();
                s.client.set_toast(tr("tones.removedMissingFolderEntries"));
            }
            Some("manageTags") => s.proto.get_resource_tag_facets("all"),
            Some("cleanup") => s.ask_cleanup_unused_resources(),
            _ => {}
        },
    );

    let places = above.then(|| {
        let place = match s.tones_lib_source.as_str() {
            "library" => tr("common.allLibrary").to_string(),
            "favorites" => tr("common.favourites").to_string(),
            "all_folders" => tr("common.allFolders").to_string(),
            other => match other.strip_prefix("folder:") {
                Some(path) => std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path)
                    .to_string(),
                None => tr("common.all").to_string(),
            },
        };

        skinned_button(
            "tlib/places",
            theme,
            &s.assets,
            if s.tones_lib_places_open {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-folder"),
            Some(&place),
            None,
            30.0,
            11.0,
            false,
            |s| s.tones_lib_places_open = !s.tones_lib_places_open,
        )
    });

    // Source button comes BEFORE search on compact layouts (tones-models.html:11-14)
    let toolbar = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .children(places)
        .child(
            row()
                .w(0.0)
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
                        .single_line()
                        .label(tr("common.searchModelsAndIrs"))
                        .placeholder(tr("library.searchModelsAndIrs"), theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| {
                            s.tones_lib_page = 0;
                            &mut s.tones_lib_search
                        }),
                ),
        )
        .child(kind_dd)
        .child(fav_toggle)
        .child(tags_dd)
        .child(sort_dd)
        .child(filters_dd)
        .child(more_dd)
        .child(
            text(count_label)
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_muted()),
        );

    // ── Active Filter Chips Row (only shown when filters are active, plus Save Filter) ──
    let mut chips: Vec<El> = Vec::new();
    let chip_el = |key: &str, lbl: String, on_rm: Box<dyn Fn(&mut AppState)>| {
        row()
            .key(key)
            .h(22.0)
            .pl(8.0)
            .pr(4.0)
            .gap(4.0)
            .center_y()
            .radius(999.0)
            .fill(theme.accent_tint())
            .border(1.0, set_alpha(theme.accent(), 0.45))
            .child(text(lbl).font(theme.ui_font(10.5, 500.0)).color(theme.text()))
            .child(
                el().size(16.0, 16.0)
                    .center()
                    .radius(8.0)
                    .hover_fill(set_alpha(theme.text(), 0.12))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| on_rm(s))
                    .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_secondary())),
            )
    };

    if extra.is_active() {
        chips.push(chip_el(
            "tlib/chip-extra",
            extra.describe(),
            Box::new(|s| {
                s.tones_lib_extra_filter = LibraryFilter::default();
                s.tones_lib_page = 0;
            }),
        ));
    }

    if !s.tones_lib_tag_filter.is_empty() {
        chips.push(chip_el(
            "tlib/chip-tag",
            format!("#{}", s.tones_lib_tag_filter),
            Box::new(|s| {
                s.tones_lib_tag_filter.clear();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }),
        ));
    }

    if !s.tones_lib_creator_filter.is_empty() {
        chips.push(chip_el(
            "tlib/chip-cr",
            tr_args("common.by", &[("author", &s.tones_lib_creator_filter)]),
            Box::new(|s| {
                s.tones_lib_creator_filter.clear();
                s.tones_lib_page = 0;
            }),
        ));
    }

    if s.tones_lib_arch != "any" && !s.tones_lib_arch.is_empty() {
        chips.push(chip_el(
            "tlib/chip-arch",
            s.tones_lib_arch.clone(),
            Box::new(|s| {
                s.tones_lib_arch = "any".to_string();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }),
        ));
    }

    if s.tones_lib_source_filter != "any" && !s.tones_lib_source_filter.is_empty() {
        chips.push(chip_el(
            "tlib/chip-src",
            s.tones_lib_source_filter.clone(),
            Box::new(|s| {
                s.tones_lib_source_filter = "any".to_string();
                s.tones_lib_page = 0;
            }),
        ));
    }

    if s.tones_lib_status_filter != "all" && !s.tones_lib_status_filter.is_empty() {
        chips.push(chip_el(
            "tlib/chip-stat",
            s.tones_lib_status_filter.clone(),
            Box::new(|s| {
                s.tones_lib_status_filter = "all".to_string();
                s.tones_lib_page = 0;
            }),
        ));
    }

    let has_any_filter =
        !chips.is_empty() || !query.is_empty() || s.tones_lib_kind != "all" || s.tones_lib_favorites_only;
    let chips_row = if !chips.is_empty() || has_any_filter {
        let mut crow = row().w_full().gap(6.0).center_y().flex_wrap().children(chips);

        if has_any_filter {
            crow = crow
                .child(
                    el().key("tlib/chip-clr")
                        .px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .hover_fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            s.tones_lib_search = crate::text_field::TextEdit::new("");
                            s.tones_lib_kind = "all".to_string();
                            s.tones_lib_arch = "any".to_string();
                            s.tones_lib_favorites_only = false;
                            s.tones_lib_tag_filter.clear();
                            s.tones_lib_creator_filter.clear();
                            s.tones_lib_source_filter = "any".to_string();
                            s.tones_lib_status_filter = "all".to_string();
                            s.tones_lib_extra_filter = LibraryFilter::default();
                            s.tones_lib_page = 0;
                            s.client.ext.local_index.last_query_sig.clear();
                        })
                        .child(
                            text(tr("common.clearAll"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.accent()),
                        ),
                )
                .child(spacer())
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            row()
                                .w(116.0)
                                .h(22.0)
                                .px(6.0)
                                .center_y()
                                .radius(4.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(
                                    text_input(&s.tones_lib_saved_filter_name, theme.ui_font(10.0, 400.0))
                                        .single_line()
                                        .label(tr("tones.saveCurrentFilter"))
                                        .placeholder(tr("tones.saveFilter"), theme.text_muted())
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.tones_lib_saved_filter_name),
                                ),
                        )
                        .child(skinned_button(
                            "tlib/sf-save",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-plus"),
                            None,
                            Some(22.0),
                            22.0,
                            9.5,
                            s.tones_lib_saved_filter_name.text.trim().is_empty(),
                            |s| {
                                let name = s.tones_lib_saved_filter_name.text.trim().to_string();

                                if !name.is_empty() {
                                    let filters = with_saved(s.saved_library_filters(), &name, s.library_filter());
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::RESOURCES_SAVED_FILTERS,
                                        to_setting(&filters),
                                    );
                                    s.tones_lib_saved_filter_name = crate::text_field::TextEdit::new("");
                                    s.client.set_toast(tr_args("tones.savedFilter", &[("name", &name)]));
                                }
                            },
                        )),
                );
        }

        crow
    } else {
        el()
    };

    // ── Manage Tags Panel (only when opened via ⋯ → Manage Tags) ──────────────
    let manage_tags_card = if !s.client.ext.resource_tag_facets.is_empty() {
        let mut mgr = col()
            .w_full()
            .padding(10.0)
            .gap(6.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(
                        text(tr_args(
                            "tones.manageTags",
                            &[("count", &s.client.ext.resource_tag_facets.len())],
                        ))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                    )
                    .child(spacer())
                    .child(skinned_button(
                        "tlib/mgr-close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        Some(tr("common.done")),
                        None,
                        22.0,
                        9.5,
                        false,
                        |s| {
                            s.client.ext.resource_tag_facets.clear();
                            s.client.ext.resource_tag_merges.clear();
                        },
                    )),
            );

        if !s.client.ext.resource_tag_merges.is_empty() {
            let mut merges_row = row().w_full().gap(6.0).flex_wrap();

            for (mi, (canon, vars)) in s.client.ext.resource_tag_merges.iter().take(6).enumerate() {
                let others: Vec<String> = vars.iter().map(|(t, _)| t.clone()).filter(|t| t != canon).collect();
                let canon_c = canon.clone();
                let others_c = others.clone();
                merges_row = merges_row.child(skinned_button(
                    &format!("tlib/merge/{mi}"),
                    theme,
                    &s.assets,
                    ButtonLook::Active,
                    None,
                    Some(&tr_args(
                        "tones.merge",
                        &[("others", &others.join(", ")), ("canon", &canon)],
                    )),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        for old in &others_c {
                            s.proto.send(
                                "batchUpdateLibraryResources",
                                json!({ "renameTag": { "from": old, "to": canon_c } }),
                            );
                        }

                        s.proto.get_resource_tag_facets("all");
                    },
                ));
            }

            mgr = mgr.child(merges_row);
        }

        let mut tchips = row().w_full().gap(5.0).flex_wrap();

        for (tg, cnt) in s.client.ext.resource_tag_facets.iter().take(24) {
            let tg_del = tg.clone();
            tchips = tchips.child(
                row()
                    .key(format!("tlib/mt/{tg}"))
                    .h(22.0)
                    .px(8.0)
                    .gap(5.0)
                    .center_y()
                    .radius(11.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text(format!("#{tg} ({cnt})"))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text()),
                    )
                    .child(
                        el().size(13.0, 13.0)
                            .center()
                            .cursor(Cursor::Pointer)
                            .help(tr("tones.deleteTagAcrossLibrary"))
                            .on_press(move |s: &mut AppState| {
                                s.proto
                                    .send("batchUpdateLibraryResources", json!({ "deleteTag": tg_del }));
                                s.proto.get_resource_tag_facets("all");
                            })
                            .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
                    ),
            );
        }

        mgr.child(tchips)
    } else {
        el()
    };

    // ── Folder Path Bar (`Up` + Breadcrumbs + Problem Chips) + Subdirectory Rows ──
    let mut path_bar = el();
    let mut subdir_rows: Vec<El> = Vec::new();

    if let Some(root_path) = s.tones_lib_source.strip_prefix("folder:") {
        let cur_dir = if !s.client.ext.folder_browser_path.is_empty() {
            s.client.ext.folder_browser_path.clone()
        } else if !s.tones_lib_browse_dir.is_empty() {
            s.tones_lib_browse_dir.clone()
        } else {
            root_path.to_string()
        };
        let parent_dir = if cur_dir != root_path {
            std::path::Path::new(&cur_dir)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
        } else {
            None
        };
        let up_target = parent_dir.clone();
        let root_c = root_path.to_string();
        let root_name = std::path::Path::new(root_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(root_path);
        let mut bc = row()
            .w_full()
            .gap(5.0)
            .center_y()
            .flex_wrap()
            .child(skinned_button(
                "tlib/dir-up",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-arrow-up"),
                Some(tr("common.up")),
                None,
                24.0,
                10.0,
                up_target.is_none(),
                move |s| {
                    if let Some(p) = &up_target {
                        s.tones_lib_browse_dir = p.clone();
                        s.client.ext.local_index.last_query_sig.clear();
                        s.proto.list_resource_folder(p);
                    }
                },
            ))
            .child(skinned_button(
                "tlib/bc/root",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(root_name),
                None,
                22.0,
                10.5,
                false,
                move |s| {
                    s.tones_lib_browse_dir = root_c.clone();
                    s.client.ext.local_index.last_query_sig.clear();
                    s.proto.list_resource_folder(&root_c);
                },
            ));

        if cur_dir != root_path {
            let rel = cur_dir
                .strip_prefix(root_path)
                .unwrap_or(&cur_dir)
                .trim_start_matches(['/', '\\']);
            let mut accum = root_path.to_string();

            for (ci, seg) in rel.split(['/', '\\']).filter(|x| !x.is_empty()).enumerate() {
                accum = format!("{}/{}", accum.trim_end_matches(['/', '\\']), seg);
                let target = accum.clone();
                bc = bc
                    .child(text("/").font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                    .child(skinned_button(
                        &format!("tlib/bc/{ci}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(seg),
                        None,
                        22.0,
                        10.5,
                        false,
                        move |s| {
                            s.tones_lib_browse_dir = target.clone();
                            s.client.ext.local_index.last_query_sig.clear();
                            s.proto.list_resource_folder(&target);
                        },
                    ));
            }
        }

        if idx.missing_locations > 0 {
            let active_nf = s.tones_lib_status_filter == "not_found";
            bc = bc.child(spacer()).child(skinned_button(
                "tlib/prob-nf",
                theme,
                &s.assets,
                if active_nf {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                None,
                Some(&format!(
                    "⚠ {}",
                    tr_args("library.notFound3", &[("count", &idx.missing_locations)])
                )),
                None,
                22.0,
                10.0,
                false,
                move |s| {
                    s.tones_lib_status_filter = if active_nf { "all" } else { "not_found" }.to_string();
                },
            ));
        }

        path_bar = bc;

        for (di, (sd_name, sd_path)) in s.client.ext.folder_browser_dirs.iter().enumerate() {
            let sd_path = sd_path.clone();
            let sd_label = if sd_name.is_empty() {
                std::path::Path::new(&sd_path)
                    .file_name()
                    .map(|x| x.to_string_lossy().into_owned())
                    .unwrap_or_else(|| sd_path.clone())
            } else {
                sd_name.clone()
            };
            subdir_rows.push(
                row()
                    .key(format!("tlib/subd/{di}"))
                    .role("button")
                    .focusable(true)
                    .w_full()
                    .h(36.0)
                    .px(12.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.card())
                    .hover_fill(theme.elevated())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.tones_lib_browse_dir = sd_path.clone();
                        s.client.ext.local_index.last_query_sig.clear();
                        s.proto.list_resource_folder(&sd_path);
                    })
                    .child(icon_el(&s.assets, "ui-folder", 14.0, theme.text_muted()))
                    .child(
                        text(sd_label)
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(icon_el(&s.assets, "ui-chevron-right", 11.0, theme.text_muted())),
            );
        }
    }

    // ── Pack Grouping (respects `group_packs_on`!) ────────────────────────────
    let mut pack_members: HashMap<&str, Vec<usize>> = HashMap::new();

    if group_packs_on {
        for (i, r) in combined.iter().enumerate() {
            if !r.pack_key.is_empty() {
                pack_members.entry(r.pack_key.as_str()).or_default().push(i);
            }
        }
    }

    let narrowed = !query.is_empty() || !tag_filter.is_empty() || fav_only;
    let mut lines: Vec<LibLine> = Vec::new();
    let mut packs_done: HashSet<&str> = HashSet::new();

    for (i, r) in combined.iter().enumerate() {
        let members = group_packs_on
            .then(|| pack_members.get(r.pack_key.as_str()).filter(|m| m.len() >= 2))
            .flatten();
        let Some(members) = members else {
            lines.push(LibLine::Row(i, None));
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
        let creator = {
            let named: Vec<&str> = members
                .iter()
                .map(|&m| combined[m].creator.trim())
                .filter(|c| !c.is_empty())
                .collect();

            if !named.is_empty() && named.iter().all(|c| *c == named[0]) {
                named[0].to_string()
            } else {
                String::new()
            }
        };
        let image_url = members
            .iter()
            .find_map(|&m| {
                let u = combined[m].image_url.trim();
                (!u.is_empty()).then(|| u.to_string())
            })
            .unwrap_or_default();
        let first_rtype = combined[members[0]].resource_type.as_str();
        let mixed = members
            .iter()
            .any(|&m| !combined[m].resource_type.eq_ignore_ascii_case(first_rtype));
        let rtype = if mixed {
            "mixed".to_string()
        } else {
            first_rtype.to_string()
        };
        let open = s.tones_lib_pack_open.get(&r.pack_key).copied().unwrap_or(narrowed);
        lines.push(LibLine::Pack {
            key: r.pack_key.clone(),
            title: title.clone(),
            count: members.len(),
            creator,
            rtype,
            image_url,
            open,
        });

        if open {
            for &m in members {
                lines.push(LibLine::Row(m, Some(title.clone())));
            }
        }
    }

    const PAGE_SIZE: usize = 50;
    let total_pages = lines.len().div_ceil(PAGE_SIZE);
    let page = if total_pages == 0 {
        0
    } else {
        s.tones_lib_page.min(total_pages - 1)
    };
    let start_i = page * PAGE_SIZE;

    let mut list_col = col().w_full().gap(3.0).children(subdir_rows);

    for line in lines.iter().skip(start_i).take(PAGE_SIZE) {
        let (ri, pack_title_opt) = match line {
            LibLine::Pack {
                key,
                title,
                count,
                creator,
                rtype,
                image_url,
                open,
            } => {
                let k = key.clone();
                let was_open = *open;
                list_col = list_col.child(build_pack_header_row(
                    s,
                    theme,
                    "tlib",
                    key,
                    title,
                    *count,
                    creator,
                    rtype,
                    image_url,
                    *open,
                    true,
                    move |s| {
                        s.tones_lib_pack_open.insert(k.clone(), !was_open);
                    },
                ));
                continue;
            }
            LibLine::Row(i, pt) => (*i, pt.as_deref()),
        };

        let r = &combined[ri];
        let is_checked = s.tones_lib_selected.contains(&r.key);
        let is_expanded = s.tones_lib_expanded_id.as_deref() == Some(r.key.as_str());
        let is_editing = s.tones_lib_editing_id.as_deref() == Some(r.key.as_str());
        let is_listening = s.audition.as_ref().is_some_and(|a| a.current_key == r.key);
        let can_listen = r.is_available() && library_load_target(s, &r.resource_type, &r.category).is_some();

        let display_title = match pack_title_opt {
            Some(pt) => name_within_pack(&r.name, pt),
            None => r.name.clone(),
        };

        let row_for_listen = r.clone();
        let rkey_chk = r.key.clone();
        let rkey_exp = r.key.clone();
        let rid_usage = r.library_id.clone();
        let rtype_usage = r.resource_type.clone();
        let rkey_ed = r.key.clone();
        let rname_ed = r.name.clone();
        let rtags_ed = r.tags.join(", ");
        let rcat_ed = r.category.clone();
        let creator_f = r.creator.clone();

        list_col = list_col.child(build_resource_row(
            s,
            theme,
            "tlib",
            r,
            &display_title,
            pack_title_opt.is_some(),
            false,
            is_expanded,
            is_editing,
            ResourceRowHost::LibraryPage {
                checked: is_checked,
                listening: is_listening,
                can_listen,
            },
            ResourceRowCallbacks {
                on_listen: Box::new(move |s| audition_row(s, &row_for_listen)),
                on_toggle_expand: Box::new(move |s| {
                    if s.tones_lib_expanded_id.as_deref() == Some(rkey_exp.as_str()) {
                        s.tones_lib_expanded_id = None;
                    } else {
                        s.tones_lib_expanded_id = Some(rkey_exp.clone());

                        if !rid_usage.is_empty() {
                            s.proto.query_resource_usage(&rtype_usage, &rid_usage);
                        }
                    }
                }),
                on_start_edit: Box::new(move |s| {
                    s.tones_lib_expanded_id = Some(rkey_ed.clone());
                    s.tones_lib_editing_id = Some(rkey_ed.clone());
                    s.tones_lib_edit_name = crate::text_field::TextEdit::new(&rname_ed);
                    s.tones_lib_edit_tags = crate::text_field::TextEdit::new(&rtags_ed);
                    s.tones_lib_edit_category = crate::text_field::TextEdit::new(&rcat_ed);
                }),
                on_filter_creator: Some(Box::new(move |s| {
                    s.tones_lib_creator_filter = creator_f.clone();
                    s.tones_lib_page = 0;
                })),
                on_filter_tag: Some(Box::new(|s, tg| {
                    s.tones_lib_tag_filter = tg;
                    s.tones_lib_page = 0;
                    s.client.ext.local_index.last_query_sig.clear();
                })),
                on_toggle_check: Some(Box::new(move |s| {
                    if s.tones_lib_selected.contains(&rkey_chk) {
                        s.tones_lib_selected.remove(&rkey_chk);
                    } else {
                        s.tones_lib_selected.insert(rkey_chk.clone());
                    }
                })),
            },
        ));
    }

    if total_pages > 1 || (include_index && idx.has_more) {
        let mut pager = row().w_full().pt(8.0).justify_center().center_y().gap(10.0);

        if total_pages > 1 {
            pager = pager
                .child(skinned_button(
                    "tlib/prev-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-prev"),
                    Some(tr("common.prev")),
                    None,
                    24.0,
                    10.0,
                    page == 0,
                    |s| s.tones_lib_page = s.tones_lib_page.saturating_sub(1),
                ))
                .child(
                    text(tr_args(
                        "common.page3",
                        &[("page", &(page + 1)), ("total", &total_pages)],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "tlib/next-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-next"),
                    Some(tr("common.next")),
                    None,
                    24.0,
                    10.0,
                    page + 1 >= total_pages,
                    |s| s.tones_lib_page += 1,
                ));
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
                Some(&tr_args("tones.loadMore200OfLeft", &[("remaining", &remaining)])),
                None,
                24.0,
                10.0,
                idx.loading,
                move |s| {
                    let (scope, folder_path, library_filter) =
                        if let Some(fp) = s.tones_lib_source.strip_prefix("folder:") {
                            ("subfolders", fp.to_string(), "")
                        } else if s.tones_lib_source == "all_folders" {
                            ("all", String::new(), "")
                        } else {
                            ("all", String::new(), "notIn")
                        };
                    let q = s.tones_lib_search.text.trim().to_string();

                    let kind = match s.tones_lib_kind.as_str() {
                        "nam" | "ir" => s.tones_lib_kind.as_str(),
                        "cat:cab" | "cat:reverb" => "ir",
                        k if k.starts_with("cat:") => "nam",
                        _ => "all",
                    };

                    let sort = match s.tones_lib_sort.as_str() {
                        "modified" | "newest" => "modified",
                        "size" => "size",
                        _ => "name",
                    };

                    let tags = library_query_tags(s);
                    s.proto.query_local_index(
                        &mut s.client,
                        scope,
                        &folder_path,
                        &q,
                        kind,
                        library_filter,
                        s.tones_lib_favorites_only,
                        sort,
                        &tags,
                        next_offset,
                        200,
                    );
                },
            ));
        }

        list_col = list_col.child(pager);
    }

    if combined.is_empty() && s.client.ext.folder_browser_dirs.is_empty() {
        let empty_msg = if idx.loading {
            tr("tones.searchingIndexedFiles")
        } else {
            tr("tones.noModelsOrIrsMatch")
        };
        let mut empty_box = col().w_full().py(32.0).items_center().gap(10.0).child(
            text(empty_msg)
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.text_muted()),
        );

        if has_active_filters && !idx.loading {
            empty_box = empty_box.child(skinned_button(
                "tlib/empty-clear",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("library.clearFilters2")),
                None,
                26.0,
                11.0,
                false,
                |s| {
                    s.tones_lib_search = crate::text_field::TextEdit::new("");
                    s.tones_lib_kind = "all".to_string();
                    s.tones_lib_arch = "any".to_string();
                    s.tones_lib_favorites_only = false;
                    s.tones_lib_tag_filter.clear();
                    s.tones_lib_creator_filter.clear();
                    s.tones_lib_source_filter = "any".to_string();
                    s.tones_lib_extra_filter = LibraryFilter::default();
                    s.tones_lib_status_filter = "all".to_string();
                    s.tones_lib_page = 0;
                    s.client.ext.local_index.last_query_sig.clear();
                },
            ));
        }

        list_col = list_col.child(empty_box);
    }

    // ── Docked Bottom Bulk Selection Bar (`tones-models.html:43`) ─────────────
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
                            .single_line()
                            .label(tr("tones.tagForTheSelectedRows"))
                            .placeholder("tag", theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.tones_lib_bulk_tag),
                    ),
            )
            .child(skinned_button(
                "tlib/bulk-tag-add",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-plus"),
                Some(tr("tones.tag")),
                None,
                24.0,
                9.5,
                tag_text.is_empty(),
                move |s| {
                    let tag = s.tones_lib_bulk_tag.text.trim().to_string();

                    if tag.is_empty() {
                        return;
                    }

                    s.proto
                        .batch_update_row_tags(&tl_add, &tf_add, std::slice::from_ref(&tag), &[]);
                    s.client.ext.local_index.last_query_sig.clear();
                    s.tones_lib_bulk_tag = crate::text_field::TextEdit::new("");
                    s.client.set_toast(tr_args(
                        "tones.addedToItemS",
                        &[("tag", &tag), ("count", &(tl_add.len() + tf_add.len()))],
                    ));
                },
            ))
            .child(skinned_button(
                "tlib/bulk-tag-rm",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("tones.untag")),
                None,
                24.0,
                9.5,
                tag_text.is_empty(),
                move |s| {
                    let tag = s.tones_lib_bulk_tag.text.trim().to_string();

                    if tag.is_empty() {
                        return;
                    }

                    s.proto
                        .batch_update_row_tags(&tl_rm, &tf_rm, &[], std::slice::from_ref(&tag));
                    s.client.ext.local_index.last_query_sig.clear();
                    s.tones_lib_bulk_tag = crate::text_field::TextEdit::new("");
                    s.client.set_toast(tr_args(
                        "tones.removedFromItemS",
                        &[("tag", &tag), ("count", &(tl_rm.len() + tf_rm.len()))],
                    ));
                },
            ));
        let sel_nam_ids: Vec<String> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && r.resource_type == "nam" && !r.library_id.is_empty())
            .map(|r| r.library_id.clone())
            .collect();
        let all_visible_keys: Vec<String> = combined.iter().map(|r| r.key.clone()).collect();
        let sel_fav_ids: Vec<String> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key))
            .filter_map(|r| {
                if !r.library_id.is_empty() {
                    Some(r.library_id.clone())
                } else if !r.index_entry_id.is_empty() {
                    Some(r.index_entry_id.clone())
                } else {
                    None
                }
            })
            .collect();
        let sel_cat_items: Vec<(String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.library_id.is_empty())
            .map(|r| (r.resource_type.clone(), r.library_id.clone()))
            .collect();
        let cat_opts = ["amp", "full-rig", "pedal", "preamp", "cab", "outboard"];
        fit_row(s, "tlib/bulk", || {
            row()
                .px(10.0)
                .py(6.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.accent_tint())
                .border(1.0, theme.accent())
                .child(
                    text(tr_args("library.selected3", &[("selected", &sel_cnt)]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.accent()),
                )
                .child(skinned_button(
                    "tlib/bulk-all",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-check"),
                    Some(tr("tones.selectAll")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        for k in &all_visible_keys {
                            s.tones_lib_selected.insert(k.clone());
                        }
                    },
                ))
                .child(if !sel_fav_ids.is_empty() {
                    skinned_button(
                        "tlib/bulk-fav",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-star-filled"),
                        Some(tr("common.favourite")),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            for rid in &sel_fav_ids {
                                s.client.ext.resource_favorites.insert(rid.clone());
                                s.proto
                                    .send("setResourceFavorite", json!({ "resourceId": rid, "favorite": true }));
                            }

                            s.client
                                .set_toast(tr_args("tones.favouritedItemS", &[("count", &sel_fav_ids.len())]));
                        },
                    )
                } else {
                    el()
                })
                .child(if !sel_cat_items.is_empty() {
                    dropdown(
                        "tlib/bulk-cat",
                        s,
                        theme,
                        tr("common.setCategory"),
                        Some(104.0),
                        24.0,
                        cat_opts.iter().map(|c| DropdownItem::new(*c, false)).collect(),
                        move |s, idx| {
                            if let Some(cat) = cat_opts.get(idx) {
                                for (rt, rid) in &sel_cat_items {
                                    s.proto.update_library_resource_category(rt, rid, cat);
                                }

                                s.client.set_toast(tr_args(
                                    "tones.updatedCategoryToForItem",
                                    &[("cat", &cat), ("count", &sel_cat_items.len())],
                                ));
                            }
                        },
                    )
                } else {
                    el()
                })
                .child(
                    if sel_nam_ids.len() >= 2 && s.client.ext.feature_enabled("blendTools") {
                        skinned_button(
                            "tlib/bulk-blend",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-sliders"),
                            Some(tr("common.createBlend")),
                            None,
                            24.0,
                            9.5,
                            false,
                            move |s| {
                                let mappings: Vec<crate::model_ext::BlendModelMapping> = sel_nam_ids
                                    .iter()
                                    .enumerate()
                                    .map(|(i, mid)| {
                                        let val = (i as f64 / (sel_nam_ids.len() - 1).max(1) as f64) * 10.0;
                                        let mut params = std::collections::BTreeMap::new();
                                        params.insert("gain".to_string(), val);
                                        crate::model_ext::BlendModelMapping {
                                            resource_id: mid.clone(),
                                            name: s
                                                .client
                                                .find_library_resource("nam", mid)
                                                .map(|r| r.name.clone())
                                                .unwrap_or_else(|| mid.clone()),
                                            parameter_id: "gain".to_string(),
                                            parameter_value: val,
                                            parameters: params,
                                            level_trim_db: 0.0,
                                        }
                                    })
                                    .collect();
                                let draft = crate::model_ext::BlendDefinition {
                                    id: format!(
                                        "blend-{}",
                                        std::time::SystemTime::now()
                                            .duration_since(std::time::UNIX_EPOCH)
                                            .map(|d| d.as_millis())
                                            .unwrap_or(1)
                                    ),
                                    name: tr("common.newNamBlend").to_string(),
                                    category: "amp".to_string(),
                                    mode: "interpolate".to_string(),
                                    axis: "params".to_string(),
                                    factory: false,
                                    parameters: vec!["gain".to_string()],
                                    models: sel_nam_ids.clone(),
                                    tone_group_id: String::new(),
                                    tone_group_title: String::new(),
                                    model_mappings: mappings,
                                };
                                s.blend_editor.name = crate::text_field::TextEdit::new(&draft.name);
                                s.blend_editor.draft = draft;
                                s.blend_editor.open = true;
                            },
                        )
                    } else {
                        el()
                    },
                )
                .child(spacer())
                .child(tag_box)
                .child(if !sel_rows_for_add.is_empty() {
                    skinned_button(
                        "tlib/bulk-add",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(&tr_args("library.addToLibrary2", &[("name", &sel_rows_for_add.len())])),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            for (fp, rt, nm) in &sel_rows_for_add {
                                s.proto.save_local_library_resource(fp, rt, nm, false);
                            }

                            s.tones_lib_selected.clear();
                            s.client.set_toast(tr_args(
                                "tones.addingFilesToLibrary",
                                &[("count", &sel_rows_for_add.len())],
                            ));
                        },
                    )
                } else {
                    el()
                })
                .child(if !sel_rows_for_del.is_empty() {
                    skinned_button(
                        "tlib/bulk-del",
                        theme,
                        &s.assets,
                        ButtonLook::Unsaved,
                        Some("ui-trash"),
                        Some(&tr_args(
                            "tones.deleteLibraryItems",
                            &[("count", &sel_rows_for_del.len())],
                        )),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            let n = sel_rows_for_del.len();
                            s.ask_confirm(
                                tr("tones.deleteLibraryItems2"),
                                tr_args("tones.deleteItemSFromYour", &[("value", &n)]),
                                tr_args("common.delete2", &[("name", &n)]),
                                ConfirmAction::DeleteLibraryResources(sel_rows_for_del.clone()),
                            );
                        },
                    )
                } else {
                    el()
                })
                .child(skinned_button(
                    "tlib/bulk-clr",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-close"),
                    Some(tr("tones.clearSelection")),
                    None,
                    24.0,
                    9.5,
                    false,
                    |s| s.tones_lib_selected.clear(),
                ))
        })
    } else {
        el()
    };

    let mut lib_center = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(8.0)
        .child(toolbar)
        .child(chips_row)
        .child(manage_tags_card)
        .child(path_bar)
        .child(build_audition_bar(s, theme, &combined));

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
                .child(
                    text(s.client.ext.resource_cleanup_summary.as_str())
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_secondary())
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "tlib/clr-sum",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(18.0),
                    18.0,
                    9.0,
                    false,
                    |s| s.client.ext.resource_cleanup_summary.clear(),
                )),
        );
    }

    lib_center = lib_center
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list_col),
        )
        .child(bulk_bar);

    if above && !s.tones_lib_places_open {
        row().w_full().grow(1.0).min_h(0.0).child(lib_center)
    } else {
        with_menu(theme, above, rail, lib_center)
    }
}
