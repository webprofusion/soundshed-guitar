//! WebView-parity Effect Resource Picker modal (`resource-browser-modal.html`).
//!
//! Two underline tabs (`Library` consolidated with the `LIBRARY` / `FOLDERS` source rail, and
//! `Tone3000` with right-aligned `"Powered by [TONE3000 logo]"`), shared `ResourceRow` rows,
//! pack grouping, live folder browsing with breadcrumbs & subdirectory rows, active filter chips,
//! and an always-visible Cancel / OK footer that properly reverts library, folder, and remote previews.

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args};
use crate::model::{LibraryResource, ResourcePickerState};
use crate::name_order::compare_names;
use crate::saved_filters::SavedFilter;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::resource_rows::{
    ResourceRowCallbacks, ResourceRowData, ResourceRowHost, build_pack_header_row, build_resource_row,
    build_resource_thumbnail, format_kind_name, name_within_pack,
};
use crate::ui::tones_t3k::{describe_t3k_gear, format_compact_count};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, segmented, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;
use std::collections::{HashMap, HashSet};

use crate::ui::resource_rows::pack_title_from_names;

fn owned_tone3000_model_ids(s: &AppState) -> HashSet<String> {
    let mut out = HashSet::new();

    for list in s.client.resources.values() {
        for r in list {
            if !r.file_missing && r.provider.eq_ignore_ascii_case("tone3000") && !r.provider_key.is_empty() {
                out.insert(r.provider_key.clone());
            }
        }
    }

    out
}

fn count_hash_copies(list: &[LibraryResource]) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();

    for r in list {
        let h = r.content_hash.trim();

        if !h.is_empty() {
            *counts.entry(h.to_string()).or_insert(0) += 1;
        }
    }

    counts
}

fn current_slot_ref(s: &AppState, rp: &ResourcePickerState) -> (String, String) {
    s.client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&rp.node_id))
        .and_then(|n| n.resource_at(rp.resource_index.max(0) as usize))
        .map(|r| (r.resource_id.clone(), r.file_path.clone()))
        .unwrap_or_else(|| (rp.original_resource_id.clone(), rp.original_file_path.clone()))
}

fn revert_picker(s: &mut AppState) {
    if s.client.ext.t3k_preview_active {
        let nid = s.client.ext.t3k_preview_node_id.clone();
        s.client.ext.t3k_preview_active = false;
        s.client.ext.t3k_preview_loading = false;
        s.client.ext.t3k_preview_node_id.clear();
        s.client.ext.t3k_preview_name.clear();
        s.proto.cancel_preview_resource(&nid, 0);
    }

    if let Some(p) = s.resource_picker.take()
        && !s.resource_picker_for_cab_match
    {
        let (cur_id, cur_fp) = current_slot_ref(s, &p);

        if cur_id != p.original_resource_id || cur_fp != p.original_file_path {
            if !p.original_resource_id.is_empty() || p.original_file_path.is_empty() {
                s.proto.set_node_resource(
                    &mut s.client,
                    &p.node_id,
                    &p.resource_type,
                    &p.original_resource_id,
                    p.resource_index,
                );
            } else {
                s.proto.set_node_resource_with_path(
                    &mut s.client,
                    &p.node_id,
                    &p.resource_type,
                    &p.original_resource_id,
                    &p.original_file_path,
                    p.resource_index,
                );
            }

            s.request_response_if_needed();
        }
    }

    s.resource_picker_for_cab_match = false;
}

/// WebView-parity Resource Browser / Picker modal (`resource-browser-modal.html`).
pub fn build_resource_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(rp) = s.resource_picker.clone() else {
        return el();
    };
    let show_t3k_tab = s.client.ext.feature_enabled("tone3000")
        && (rp.resource_type == "nam" || rp.resource_type == "ir")
        && !s.resource_picker_for_cab_match;
    use crate::app_state::ResourcePickerTab;
    let active_tab = if s.resource_picker_tab == ResourcePickerTab::Tone3000 && show_t3k_tab {
        ResourcePickerTab::Tone3000
    } else {
        ResourcePickerTab::Library
    };

    let (cur_slot_id, cur_slot_fp) = current_slot_ref(s, &rp);
    let has_selection = !cur_slot_id.is_empty() || !cur_slot_fp.is_empty();

    let modal_title = if s.resource_picker_for_cab_match {
        tr("effects.matchAnIr2")
    } else if rp.resource_type == "ir" {
        if rp.category.eq_ignore_ascii_case("reverb") {
            tr("library.selectReverbIr")
        } else {
            tr("library.selectIrCabinet")
        }
    } else if rp.resource_type == "nam" {
        if rp.category.eq_ignore_ascii_case("pedal") {
            tr("library.selectPedalModel")
        } else {
            tr("library.selectAmpModel")
        }
    } else {
        tr("library.selectResource")
    };

    // 1. Raised Header (`modal-header`)
    let header = row()
        .w_full()
        .px(18.0)
        .py(12.0)
        .center_y()
        .gap(8.0)
        .fill(theme.modal_bg_raised())
        .child(
            text(modal_title)
                .font(theme.ui_font(15.0, 600.0))
                .color(theme.modal_text()),
        )
        .child(spacer())
        .child(
            el().key("res-picker/close")
                .role("button")
                .focusable(true)
                .size(28.0, 28.0)
                .center()
                .radius(6.0)
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| revert_picker(s))
                .child(
                    text("×")
                        .font(theme.ui_font(22.0, 400.0))
                        .color(theme.modal_text_muted()),
                ),
        );

    // 2. Underline Tabs (`Library` | `Tone3000` + right-aligned "Powered by [TONE3000 logo]")
    let tab_bar = if show_t3k_tab {
        let rp_type_for_t3k = rp.resource_type.clone();
        let u_tab = |key: &str, label: &str, active: bool, on_click: Box<dyn Fn(&mut AppState)>| {
            col()
                .key(key)
                .role("tab")
                .focusable(true)
                .px(18.0)
                .pt(8.0)
                .gap(7.0)
                .items_center()
                .cursor(Cursor::Pointer)
                .hover_fill(set_alpha(theme.modal_text(), 0.04))
                .on_press(move |s: &mut AppState| on_click(s))
                .child(
                    text(label)
                        .font(theme.ui_font(12.5, if active { 600.0 } else { 500.0 }))
                        .color(if active {
                            theme.accent()
                        } else {
                            theme.modal_text_secondary()
                        }),
                )
                .child(
                    el().w_full()
                        .h(2.0)
                        .fill(if active { theme.accent() } else { Color::TRANSPARENT }),
                )
        };

        let mut bar = row()
            .w_full()
            .px(4.0)
            .center_y()
            .fill(theme.modal_bg_raised())
            .child(u_tab(
                "rp/tab-lib",
                tr("common.library"),
                active_tab == ResourcePickerTab::Library,
                Box::new(|s| {
                    s.resource_picker_tab = ResourcePickerTab::Library;
                    s.resource_picker_index_sig.clear();
                }),
            ))
            .child(u_tab(
                "rp/tab-t3k",
                tr("common.tone3000"),
                active_tab == ResourcePickerTab::Tone3000,
                Box::new(move |s| {
                    s.resource_picker_tab = ResourcePickerTab::Tone3000;
                    s.rp_t3k_category = if rp_type_for_t3k == "ir" {
                        "ir".to_string()
                    } else {
                        "amp".to_string()
                    };

                    if rp_type_for_t3k == "nam" && s.client.ext.t3k_arch.is_empty() {
                        s.client.ext.t3k_arch = "2".to_string();
                    }

                    s.client.ext.t3k_page = 1;
                    s.rp_t3k_sig.clear();
                }),
            ))
            .child(spacer());

        if active_tab == ResourcePickerTab::Tone3000 {
            let logo = match s.assets.image_sized("images/icons/tone3000-logo.svg", 92.0, 2.0) {
                Some(px) => el().w(84.0).h(14.0).pixels_fit(&px, SurfaceFit::Fit),
                None => text(tr("common.tone3000Caps"))
                    .font(theme.ui_font(11.0, 700.0))
                    .color(theme.modal_text()),
            };

            bar = bar.child(
                row()
                    .key("rp/t3k-brand")
                    .px(14.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .hover_fill(set_alpha(theme.modal_text(), 0.05))
                    .help(tr("common.visitTone3000"))
                    .on_press(|s: &mut AppState| s.proto.open_url(app_config::LINK_TONE3000))
                    .child(
                        text(tr("common.poweredBy"))
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.modal_text_muted()),
                    )
                    .child(logo),
            );
        }

        col()
            .w_full()
            .child(bar)
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
    } else {
        el()
    };

    // 3. Active tab body
    let body = if active_tab == ResourcePickerTab::Tone3000 {
        build_t3k_picker_panel(s, theme, &rp)
    } else {
        build_library_picker_panel(s, theme, &rp, &cur_slot_id, &cur_slot_fp)
    };

    // 4. Always-visible Raised Modal Footer (`modal-footer`: hint + Cancel + OK)
    let footer = row()
        .w_full()
        .px(18.0)
        .py(11.0)
        .gap(10.0)
        .center_y()
        .fill(theme.modal_bg_raised())
        .child(
            text(tr("library.selectAnItemToPreview"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
        .child(skinned_button(
            "res-picker/cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.cancel")),
            None,
            28.0,
            11.5,
            false,
            revert_picker,
        ))
        .child(skinned_button(
            "res-picker/ok",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.ok")),
            None,
            28.0,
            11.5,
            !s.resource_picker_for_cab_match && !has_selection,
            |s| {
                s.resource_picker = None;
                s.resource_picker_for_cab_match = false;
            },
        ));

    let card_w = s.fit_w(900.0);
    let card_h = s.fit_h((s.viewport[1] * 0.85).clamp(420.0, 740.0));
    let mut card = col()
        .key("res-picker/card")
        .w(card_w)
        .h(card_h)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(tab_bar)
        .child(body);

    if active_tab == ResourcePickerTab::Library {
        card = card
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(footer);
    }

    el().key("res-picker/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| revert_picker(s))
        .child(card)
}

// ── Consolidated Library + Folders Picker Tab (`models-shell`) ─────────────────

fn build_library_picker_panel(
    s: &AppState,
    theme: &Theme,
    rp: &ResourcePickerState,
    cur_slot_id: &str,
    cur_slot_fp: &str,
) -> El {
    let query = s.resource_search.text.trim().to_lowercase();
    let src = s.rp_source.as_str();
    let idx = &s.client.ext.local_index;
    let all_lib = s
        .client
        .resources
        .get(&rp.resource_type)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let copy_counts = count_hash_copies(all_lib);

    let total_lib_count = all_lib.len();
    let fav_lib_count = all_lib
        .iter()
        .filter(|r| s.client.ext.resource_favorites.contains(&r.id))
        .count();

    let include_lib = src == "all" || src == "library" || src == "favorites";
    let include_idx = src == "all" || src == "all_folders" || src.starts_with("folder:");

    let mut cats_seen: HashSet<String> = HashSet::new();
    let mut cats: Vec<String> = Vec::new();
    let mut tags_seen: HashSet<String> = HashSet::new();
    let mut all_tags: Vec<String> = Vec::new();

    for r in all_lib {
        let c = r.category.trim();

        if !c.is_empty() && cats_seen.insert(c.to_ascii_lowercase()) {
            cats.push(c.to_string());
        }

        for t in &r.tags {
            let tt = t.trim();

            if !tt.is_empty() && tags_seen.insert(tt.to_ascii_lowercase()) {
                all_tags.push(tt.to_string());
            }
        }
    }

    cats.sort_by_key(|c| c.to_lowercase());
    all_tags.sort_by_key(|t| t.to_lowercase());

    // Build combined filtered rows (library + deduplicated index entries)
    let mut lib_rows: Vec<ResourceRowData> = Vec::new();
    let mut seen_lib_ids: HashSet<String> = HashSet::new();
    let arch_filter_lower = s.rp_arch_filter.to_lowercase();

    if include_lib {
        for r in all_lib {
            seen_lib_ids.insert(r.id.clone());

            if !s.resource_picker_for_cab_match && !crate::model_ext::in_resource_category(r, &rp.category) {
                continue;
            }

            let fav_req = src == "favorites" || s.rp_favorites_only;

            if fav_req && !s.client.ext.resource_favorites.contains(&r.id) {
                continue;
            }

            if !s.rp_tag_filter.is_empty() && !r.tags.iter().any(|t| t.eq_ignore_ascii_case(&s.rp_tag_filter)) {
                continue;
            }

            if !s.rp_creator_filter.is_empty() && !r.creator.eq_ignore_ascii_case(&s.rp_creator_filter) {
                continue;
            }

            if s.rp_arch_filter != "any"
                && !s.rp_arch_filter.is_empty()
                && !r.architecture_version.eq_ignore_ascii_case(&s.rp_arch_filter)
                && !r.architecture.to_lowercase().contains(&arch_filter_lower)
            {
                continue;
            }

            if s.rp_source_filter != "any"
                && !s.rp_source_filter.is_empty()
                && !r.origin.eq_ignore_ascii_case(&s.rp_source_filter)
            {
                continue;
            }

            match s.rp_status_filter.as_str() {
                "in_use" if !r.in_use => continue,
                "unused" if r.in_use => continue,
                "not_found" if !r.file_missing => continue,
                _ => {}
            }

            if !query.is_empty()
                && !r.name.to_lowercase().contains(&query)
                && !r.creator.to_lowercase().contains(&query)
                && !r.category.to_lowercase().contains(&query)
                && !r.gear.to_lowercase().contains(&query)
                && !r.architecture.to_lowercase().contains(&query)
                && !r.tags.iter().any(|t| t.to_lowercase().contains(&query))
            {
                continue;
            }

            let copies = if r.content_hash.trim().is_empty() {
                1
            } else {
                copy_counts.get(r.content_hash.trim()).copied().unwrap_or(1)
            };
            lib_rows.push(ResourceRowData::from_library(r, copies));
        }
    }

    let mut idx_rows: Vec<ResourceRowData> = Vec::new();

    if include_idx {
        let lib_by_id: HashMap<&str, &crate::model::LibraryResource> =
            all_lib.iter().map(|r| (r.id.as_str(), r)).collect();
        let lim = s.rp_index_limit.max(120);

        for item in idx.items.iter().take(lim) {
            if !item.resource_type.eq_ignore_ascii_case(&rp.resource_type) {
                continue;
            }

            if src == "all"
                && (item.already_in_library || (!item.library_id.is_empty() && seen_lib_ids.contains(&item.library_id)))
            {
                continue;
            }

            if !s.rp_creator_filter.is_empty() && !item.creator.eq_ignore_ascii_case(&s.rp_creator_filter) {
                continue;
            }

            if s.rp_arch_filter != "any"
                && !s.rp_arch_filter.is_empty()
                && !item.architecture_version.eq_ignore_ascii_case(&s.rp_arch_filter)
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

    let mut combined: Vec<ResourceRowData> = Vec::with_capacity(lib_rows.len() + idx_rows.len());
    combined.extend(lib_rows);
    combined.extend(idx_rows);

    match s.rp_sort.as_str() {
        "newest" | "modified" => combined.sort_by(|a, b| {
            b.modified_ms
                .cmp(&a.modified_ms)
                .then_with(|| compare_names(&a.name, &b.name))
        }),
        "creator" => {
            combined.sort_by(|a, b| compare_names(&a.creator, &b.creator).then_with(|| compare_names(&a.name, &b.name)))
        }
        "in_use" => combined.sort_by(|a, b| b.in_use.cmp(&a.in_use).then_with(|| compare_names(&a.name, &b.name))),
        "size" => combined.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| compare_names(&a.name, &b.name))
        }),
        _ => combined.sort_by(|a, b| compare_names(&a.name, &b.name)),
    }

    // Prev/Next stepping through the currently visible list
    let cur_pos = combined.iter().position(|r| {
        (!cur_slot_id.is_empty() && r.library_id == cur_slot_id)
            || (!cur_slot_fp.is_empty() && r.file_path == cur_slot_fp)
    });
    let prev_target = if !combined.is_empty() {
        let i = cur_pos
            .map(|p| if p == 0 { combined.len() - 1 } else { p - 1 })
            .unwrap_or(0);
        Some((
            combined[i].library_id.clone(),
            combined[i].file_path.clone(),
            combined[i].origin_is_library,
        ))
    } else {
        None
    };
    let next_target = if !combined.is_empty() {
        let i = cur_pos.map(|p| (p + 1) % combined.len()).unwrap_or(0);
        Some((
            combined[i].library_id.clone(),
            combined[i].file_path.clone(),
            combined[i].origin_is_library,
        ))
    } else {
        None
    };

    // ── Left Source Rail (`models-rail`, 200px wide, folds when narrow) ────────
    let narrow_rail = s.viewport[0] < 760.0;
    let rail_heading = |t: &str| {
        text(t.to_uppercase())
            .font(theme.ui_font(9.5, 700.0).tracking(0.7))
            .color(theme.modal_text_muted())
            .px(8.0)
            .pt(8.0)
            .pb(2.0)
    };
    let src_btn = |id: String, lbl: String, badge: Option<usize>| {
        let active = s.rp_source == id;
        let id_c = id.clone();
        let mut r = row()
            .key(format!("rp/rail/{id}"))
            .role("button")
            .focusable(true)
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(5.0)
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
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.rp_source = id_c.clone();
                s.rp_browse_dir.clear();
                s.rp_places_open = false;
                s.resource_picker_index_sig.clear();
            })
            .child(
                text(lbl)
                    .font(theme.ui_font(11.5, 500.0))
                    .color(if active {
                        theme.modal_text()
                    } else {
                        theme.modal_text_secondary()
                    })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );

        if let Some(cnt) = badge {
            r = r.child(
                text(format!("{cnt}"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.modal_text_muted()),
            );
        }

        r
    };

    let all_count = if idx.total_entries == 0 {
        Some(total_lib_count)
    } else {
        Some(total_lib_count.max(idx.total_entries))
    };
    let mut rail = if narrow_rail {
        col().w(s.fit_w(860.0)).h(168.0)
    } else {
        col().w(196.0).h_full()
    }
    .min_h(0.0)
    .py(8.0)
    .px(8.0)
    .gap(2.0)
    .scroll(ScrollSpec::default())
    .child(src_btn("all".into(), tr("common.all").into(), all_count))
    .child(rail_heading(tr("common.library")))
    .child(src_btn(
        "library".into(),
        tr("common.allLibrary").into(),
        Some(total_lib_count),
    ))
    .child(src_btn(
        "favorites".into(),
        tr("common.favourites").into(),
        Some(fav_lib_count),
    ));

    // Saved filters under LIBRARY (matching view.ts:63-73)
    for SavedFilter { name, filter } in s.saved_library_filters() {
        let name_del = name.clone();
        let desc = filter.describe();
        let tag_f = filter.tags.first().cloned().unwrap_or_default();
        let arch_f = filter.architecture.clone();
        let fav_f = filter.favorites_only;
        rail = rail.child(
            row()
                .key(format!("rp/rail-sf/{name}"))
                .w_full()
                .h(26.0)
                .px(8.0)
                .gap(4.0)
                .center_y()
                .radius(5.0)
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .help(desc)
                .on_press(move |s: &mut AppState| {
                    s.rp_source = "library".to_string();
                    s.rp_tag_filter = tag_f.clone();
                    s.rp_arch_filter = if arch_f.is_empty() {
                        "any".to_string()
                    } else {
                        arch_f.clone()
                    };
                    s.rp_favorites_only = fav_f;
                    s.rp_places_open = false;
                })
                .child(
                    text(&name)
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    el().size(18.0, 18.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.1))
                        .help(tr("library.deleteThisSavedFilter"))
                        .on_press(move |s: &mut AppState| {
                            s.ask_confirm(
                                tr("library.deleteSavedFilter"),
                                tr_args("library.deleteTheSavedFilter", &[("name", &name_del)]),
                                tr("common.delete"),
                                ConfirmAction::DeleteSavedFilter(name_del.clone()),
                            );
                        })
                        .child(icon_el(&s.assets, "ui-close", 8.5, theme.modal_text_muted())),
                ),
        );
    }

    if !s.resource_picker_for_cab_match {
        let nid_file = rp.node_id.clone();
        let rt_file = rp.resource_type.clone();
        let ridx_file = rp.resource_index;
        rail = rail.child(
            row()
                .key("rp/rail/add-file")
                .role("button")
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .help(tr("library.addAFileFromDisk"))
                .on_press(move |s: &mut AppState| {
                    s.rp_places_open = false;
                    s.proto.browse_node_resource(&nid_file, &rt_file, ridx_file);
                })
                .child(
                    text(tr("library.addFile"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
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
        let id = format!("folder:{wf_path}");
        let active = s.rp_source == id;
        let id_c = id.clone();
        let wf_click = wf_path.clone();
        rail = rail.child(
            row()
                .key(format!("rp/rail/{id}"))
                .role("button")
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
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
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.rp_source = id_c.clone();
                    s.rp_browse_dir = wf_click.clone();
                    s.rp_places_open = false;
                    s.resource_picker_index_sig.clear();
                    s.proto.list_resource_folder(&wf_click);
                })
                .child(icon_el(
                    &s.assets,
                    "ui-folder",
                    11.5,
                    if active {
                        theme.accent()
                    } else {
                        theme.modal_text_muted()
                    },
                ))
                .child(
                    text(wf_lbl)
                        .font(theme.ui_font(11.0, if active { 600.0 } else { 500.0 }))
                        .color(if !wf_exists {
                            theme.warning()
                        } else if active {
                            theme.modal_text()
                        } else {
                            theme.modal_text_secondary()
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
                })),
        );
    }

    rail = rail.child(
        row()
            .key("rp/rail/add-folder")
            .role("button")
            .focusable(true)
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.proto.send("browseResourceFolder", json!({})))
            .child(
                text(tr("library.addFolder"))
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.modal_text_muted()),
            ),
    );

    // ── Unified Toolbar (`models-toolbar`) ────────────────────────────────────
    let source_place_lbl = match s.rp_source.as_str() {
        "library" => tr("common.library").to_string(),
        "favorites" => tr("common.favourites").to_string(),
        "all_folders" => tr("common.allFolders").to_string(),
        other => match other.strip_prefix("folder:") {
            Some(p) => std::path::Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(p)
                .to_string(),
            None => tr("common.all").to_string(),
        },
    };

    // Category dropdown
    let mut cat_opts: Vec<(String, String)> = vec![("all".to_string(), tr("library.allCategories").to_string())];

    for c in &cats {
        cat_opts.push((c.clone(), format_kind_name(c)));
    }

    let cat_cur = cat_opts
        .iter()
        .position(|(v, _)| v.eq_ignore_ascii_case(&rp.category))
        .unwrap_or(0);
    let cat_opts_pick = cat_opts.clone();
    let cat_dd = dropdown(
        "rp/cat",
        s,
        theme,
        &cat_opts[cat_cur].1,
        None,
        30.0,
        cat_opts
            .iter()
            .enumerate()
            .map(|(i, (_, l))| DropdownItem::new(l.clone(), i == cat_cur))
            .collect(),
        move |s, i| {
            if let Some(p) = s.resource_picker.as_mut()
                && let Some((val, _)) = cat_opts_pick.get(i)
            {
                p.category = val.clone();
            }
        },
    );

    // Favourites toggle
    let fav_toggle = if src != "favorites" {
        skinned_button(
            "rp/fav-only",
            theme,
            &s.assets,
            if s.rp_favorites_only {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some(if s.rp_favorites_only {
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
                s.rp_favorites_only = !s.rp_favorites_only;
                s.resource_picker_index_sig.clear();
            },
        )
        .help(tr("common.favouritesOnly"))
    } else {
        el()
    };

    // Tags dropdown
    let tag_cur = all_tags.iter().position(|t| t.eq_ignore_ascii_case(&s.rp_tag_filter));
    let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
    tag_items.extend(
        all_tags
            .iter()
            .enumerate()
            .map(|(i, t)| DropdownItem::new(format!("#{t}"), tag_cur == Some(i))),
    );
    let tags_pick = all_tags.clone();
    let tags_dd = dropdown(
        "rp/tags",
        s,
        theme,
        &tag_cur
            .map(|i| format!("#{}", all_tags[i]))
            .unwrap_or_else(|| tr("common.tags").to_string()),
        None,
        30.0,
        tag_items,
        move |s, i| {
            s.rp_tag_filter = if i == 0 {
                String::new()
            } else {
                tags_pick.get(i - 1).cloned().unwrap_or_default()
            };
            s.resource_picker_index_sig.clear();
        },
    );

    // Sort dropdown
    let sorts: [(&str, &str); 5] = [
        ("name", tr("common.nameAZ")),
        ("newest", tr("common.newest")),
        ("creator", tr("common.creator")),
        ("size", tr("tones.largest")),
        ("in_use", tr("library.inUseFirst")),
    ];
    let sort_cur = sorts
        .iter()
        .position(|(k, _)| *k == s.rp_sort || (s.rp_sort == "modified" && *k == "newest"))
        .unwrap_or(0);
    let sort_dd = dropdown(
        "rp/sort",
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
                s.rp_sort = k.to_string();
                s.resource_picker_index_sig.clear();
            }
        },
    );

    // Filters dropdown (Architecture + Source + Status + Group packs + Reset)
    let archs: [(&str, &str); 3] = [
        ("any", tr("tones.anyArchitecture")),
        ("A2", tr("tones.a2Models")),
        ("A1", tr("tones.a1Models")),
    ];
    let arch_cur = archs.iter().position(|(k, _)| *k == s.rp_arch_filter).unwrap_or(0);
    let origins: [(&str, &str); 4] = [
        ("any", tr("common.all")),
        ("built-in", tr("library.builtIn")),
        ("tone3000", tr("common.tone3000")),
        ("imported", tr("library.local")),
    ];
    let origin_cur = origins.iter().position(|(k, _)| *k == s.rp_source_filter).unwrap_or(0);
    let statuses: [(&str, &str); 4] = [
        ("all", tr("common.all")),
        ("in_use", tr("common.inUse2")),
        ("unused", tr("common.unused")),
        ("not_found", tr("library.notFound")),
    ];
    let status_cur = statuses.iter().position(|(k, _)| *k == s.rp_status_filter).unwrap_or(0);
    let group_packs_on = s.client.ext.setting_bool(
        app_config::RESOURCES_LIBRARY_GROUP_PACKS,
        app_config::RESOURCES_LIBRARY_GROUP_PACKS_DEFAULT,
    );
    let active_filter_cnt = usize::from(arch_cur > 0) + usize::from(origin_cur > 0) + usize::from(status_cur > 0);
    let filters_lbl = if active_filter_cnt > 0 {
        format!("{} ({active_filter_cnt})", tr("common.filters"))
    } else {
        tr("common.filters").to_string()
    };
    let filters_dd = dropdown(
        "rp/filters",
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
                s.rp_arch_filter = archs[i - 1].0.to_string();
                s.resource_picker_index_sig.clear();
            }
            5..=8 => {
                s.rp_source_filter = origins[i - 5].0.to_string();
            }
            10..=13 => {
                s.rp_status_filter = statuses[i - 10].0.to_string();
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
                s.resource_search = crate::text_field::TextEdit::new("");
                s.rp_favorites_only = false;
                s.rp_tag_filter.clear();
                s.rp_creator_filter.clear();
                s.rp_arch_filter = "any".to_string();
                s.rp_source_filter = "any".to_string();
                s.rp_status_filter = "all".to_string();
                s.resource_picker_index_sig.clear();
            }
            _ => {}
        },
    );

    // Prev / Next quick-step buttons
    let nid_prev = rp.node_id.clone();
    let rt_prev = rp.resource_type.clone();
    let ridx_prev = rp.resource_index;
    let nid_next = rp.node_id.clone();
    let rt_next = rp.resource_type.clone();
    let ridx_next = rp.resource_index;
    let nav_pair = if !s.resource_picker_for_cab_match {
        row()
            .gap(2.0)
            .center_y()
            .child(
                skinned_button(
                    "rp/step-prev",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-chevron-left"),
                    None,
                    Some(28.0),
                    30.0,
                    12.0,
                    prev_target.is_none(),
                    move |s| {
                        if let Some((rid, fp, is_lib)) = &prev_target {
                            if *is_lib && !rid.is_empty() {
                                s.proto
                                    .set_node_resource(&mut s.client, &nid_prev, &rt_prev, rid, ridx_prev);
                            } else {
                                s.proto.set_node_resource_with_path(
                                    &mut s.client,
                                    &nid_prev,
                                    &rt_prev,
                                    rid,
                                    fp,
                                    ridx_prev,
                                );
                            }

                            s.request_response_if_needed();
                        }
                    },
                )
                .help(tr("common.previous")),
            )
            .child(
                skinned_button(
                    "rp/step-next",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-chevron-right"),
                    None,
                    Some(28.0),
                    30.0,
                    12.0,
                    next_target.is_none(),
                    move |s| {
                        if let Some((rid, fp, is_lib)) = &next_target {
                            if *is_lib && !rid.is_empty() {
                                s.proto
                                    .set_node_resource(&mut s.client, &nid_next, &rt_next, rid, ridx_next);
                            } else {
                                s.proto.set_node_resource_with_path(
                                    &mut s.client,
                                    &nid_next,
                                    &rt_next,
                                    rid,
                                    fp,
                                    ridx_next,
                                );
                            }

                            s.request_response_if_needed();
                        }
                    },
                )
                .help(tr("common.next")),
            )
    } else {
        el()
    };

    // Tools ⋯ dropdown
    let tools_dd = crate::ui::widgets::icon_dropdown(
        "rp/tools",
        s,
        theme,
        "ui-more",
        30.0,
        30.0,
        14.0,
        vec![
            DropdownItem::new(tr("tones.rescanLibrary"), false),
            DropdownItem::new(tr("common.addFolder"), false),
        ],
        |s, i| match i {
            0 => {
                s.proto.request_resource_library();
                s.proto.reindex_local_folders();
                s.proto.get_local_index_status();
                s.resource_picker_index_sig.clear();
            }
            _ => s.proto.send("browseResourceFolder", json!({})),
        },
    );

    let toolbar = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .children(narrow_rail.then(|| {
            skinned_button(
                "rp/places",
                theme,
                &s.assets,
                if s.rp_places_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some("ui-folder"),
                Some(&source_place_lbl),
                None,
                30.0,
                11.0,
                false,
                |s| s.rp_places_open = !s.rp_places_open,
            )
        }))
        .child(
            row()
                .w(0.0)
                .grow(1.0)
                .min_w(140.0)
                .h(30.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
                .child(
                    text_input(&s.resource_search, theme.ui_font(12.0, 400.0))
                        .single_line()
                        .label(tr("effects.searchResources"))
                        .placeholder(
                            if rp.resource_type == "ir" {
                                tr("library.searchIrs")
                            } else {
                                tr("common.searchModels")
                            },
                            theme.modal_text_muted(),
                        )
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.resource_search),
                ),
        )
        .child(cat_dd)
        .child(fav_toggle)
        .child(tags_dd)
        .child(sort_dd)
        .child(filters_dd)
        .child(nav_pair)
        .child(tools_dd)
        .child(
            text(if combined.len() < total_lib_count {
                tr_args("common.of", &[("count", &combined.len()), ("total", &total_lib_count)])
            } else {
                format!("{}", combined.len())
            })
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.modal_text_muted()),
        );

    // ── Active Filter Chips Row (only shown when filters are active) ──────────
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
            .child(text(lbl).font(theme.ui_font(10.5, 500.0)).color(theme.modal_text()))
            .child(
                el().size(16.0, 16.0)
                    .center()
                    .radius(8.0)
                    .hover_fill(set_alpha(theme.modal_text(), 0.12))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| on_rm(s))
                    .child(icon_el(&s.assets, "ui-close", 8.0, theme.modal_text_secondary())),
            )
    };

    if !s.rp_tag_filter.is_empty() {
        chips.push(chip_el(
            "rp/chip-tag",
            format!("#{}", s.rp_tag_filter),
            Box::new(|s| {
                s.rp_tag_filter.clear();
                s.resource_picker_index_sig.clear();
            }),
        ));
    }

    if !s.rp_creator_filter.is_empty() {
        chips.push(chip_el(
            "rp/chip-creator",
            tr_args("common.by", &[("author", &s.rp_creator_filter)]),
            Box::new(|s| s.rp_creator_filter.clear()),
        ));
    }

    if s.rp_arch_filter != "any" && !s.rp_arch_filter.is_empty() {
        chips.push(chip_el(
            "rp/chip-arch",
            s.rp_arch_filter.clone(),
            Box::new(|s| {
                s.rp_arch_filter = "any".to_string();
                s.resource_picker_index_sig.clear();
            }),
        ));
    }

    if s.rp_source_filter != "any" && !s.rp_source_filter.is_empty() {
        chips.push(chip_el(
            "rp/chip-src",
            s.rp_source_filter.clone(),
            Box::new(|s| s.rp_source_filter = "any".to_string()),
        ));
    }

    if s.rp_status_filter != "all" && !s.rp_status_filter.is_empty() {
        chips.push(chip_el(
            "rp/chip-stat",
            s.rp_status_filter.clone(),
            Box::new(|s| s.rp_status_filter = "all".to_string()),
        ));
    }

    let chips_row = if !chips.is_empty() {
        row().w_full().gap(6.0).center_y().flex_wrap().children(chips).child(
            el().key("rp/chip-clear")
                .px(6.0)
                .py(2.0)
                .radius(4.0)
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    s.rp_tag_filter.clear();
                    s.rp_creator_filter.clear();
                    s.rp_arch_filter = "any".to_string();
                    s.rp_source_filter = "any".to_string();
                    s.rp_status_filter = "all".to_string();
                    s.resource_picker_index_sig.clear();
                })
                .child(
                    text(tr("common.clearAll"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.accent()),
                ),
        )
    } else {
        el()
    };

    // ── Folder Path Breadcrumbs Bar (when inside a watch folder) ──────────────
    let mut path_bar = el();
    let mut subdir_rows: Vec<El> = Vec::new();

    if let Some(root_path) = s.rp_source.strip_prefix("folder:") {
        let cur_dir = if !s.rp_browse_dir.is_empty() {
            s.rp_browse_dir.clone()
        } else if !s.client.ext.folder_browser_path.is_empty() {
            s.client.ext.folder_browser_path.clone()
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
        let mut bc = row().w_full().gap(5.0).center_y().flex_wrap();
        let up_target = parent_dir.clone();
        bc = bc.child(skinned_button(
            "rp/dir-up",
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
                    s.rp_browse_dir = p.clone();
                    s.resource_picker_index_sig.clear();
                    s.proto.list_resource_folder(p);
                }
            },
        ));
        let root_c = root_path.to_string();
        let root_name = std::path::Path::new(root_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(root_path);
        bc = bc.child(skinned_button(
            "rp/bc/root",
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
                s.rp_browse_dir = root_c.clone();
                s.resource_picker_index_sig.clear();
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
                    .child(
                        text("/")
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                    )
                    .child(skinned_button(
                        &format!("rp/bc/{ci}"),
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
                            s.rp_browse_dir = target.clone();
                            s.resource_picker_index_sig.clear();
                            s.proto.list_resource_folder(&target);
                        },
                    ));
            }
        }

        path_bar = bc;

        // Subdirectory rows at top of list (matching WebView folderRows.ts)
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
                    .key(format!("rp/subd/{di}"))
                    .role("button")
                    .focusable(true)
                    .w_full()
                    .h(36.0)
                    .px(12.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(set_alpha(theme.modal_bg_raised(), 0.55))
                    .hover_fill(set_alpha(theme.modal_text(), 0.06))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.rp_browse_dir = sd_path.clone();
                        s.resource_picker_index_sig.clear();
                        s.proto.list_resource_folder(&sd_path);
                    })
                    .child(icon_el(&s.assets, "ui-folder", 14.0, theme.modal_text_muted()))
                    .child(
                        text(sd_label)
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(icon_el(&s.assets, "ui-chevron-right", 11.0, theme.modal_text_muted())),
            );
        }
    }

    // ── Pack Grouping + Unified ResourceRows ──────────────────────────────────
    let mut rows = col().w_full().gap(2.0).children(subdir_rows);
    let mut pack_members: HashMap<&str, Vec<usize>> = HashMap::new();

    if group_packs_on {
        for (i, r) in combined.iter().enumerate() {
            if !r.pack_key.is_empty() {
                pack_members.entry(r.pack_key.as_str()).or_default().push(i);
            }
        }
    }

    let narrowed = !query.is_empty() || !s.rp_tag_filter.is_empty() || s.rp_favorites_only || src == "favorites";
    let mut packs_done: HashSet<&str> = HashSet::new();
    let emit_row = |rows_acc: El, r: &ResourceRowData, display_title: &str, group_member: bool| -> El {
        let is_selected = (!cur_slot_id.is_empty() && r.library_id == cur_slot_id)
            || (!cur_slot_fp.is_empty() && r.file_path == cur_slot_fp);
        let expanded = s.rp_expanded_id.as_deref() == Some(r.key.as_str());
        let editing = s.rp_editing_meta_id.as_deref() == Some(r.key.as_str());

        let nid_l = rp.node_id.clone();
        let rt_l = rp.resource_type.clone();
        let ridx_l = rp.resource_index;
        let rid_l = r.library_id.clone();
        let fp_l = r.file_path.clone();
        let is_lib_l = r.origin_is_library;
        let cab_match = s.resource_picker_for_cab_match;

        let rkey_exp = r.key.clone();
        let rid_usage = r.library_id.clone();
        let rtype_usage = r.resource_type.clone();

        let rkey_ed = r.key.clone();
        let rname_ed = r.name.clone();
        let rtags_ed = r.tags.join(", ");
        let rcat_ed = r.category.clone();
        let creator_f = r.creator.clone();

        rows_acc.child(build_resource_row(
            s,
            theme,
            "rp",
            r,
            display_title,
            group_member,
            true,
            expanded,
            editing,
            ResourceRowHost::EffectPicker {
                node_id: rp.node_id.clone(),
                resource_type: rp.resource_type.clone(),
                resource_index: rp.resource_index,
                selected: is_selected,
                for_cab_match: cab_match,
            },
            ResourceRowCallbacks {
                on_listen: Box::new(move |s| {
                    if cab_match {
                        s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();

                        if !rid_l.is_empty() {
                            s.proto.match_simple_cab_to_ir(&rid_l);
                        } else {
                            s.proto.send(
                                "matchSimpleCabToIr",
                                json!({ "requestId": "match-cab", "filePath": fp_l }),
                            );
                        }

                        s.resource_picker_for_cab_match = false;
                        s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                        s.resource_picker = None;
                    } else if is_lib_l && !rid_l.is_empty() {
                        s.proto.set_node_resource(&mut s.client, &nid_l, &rt_l, &rid_l, ridx_l);
                        s.request_response_if_needed();
                    } else {
                        s.proto
                            .set_node_resource_with_path(&mut s.client, &nid_l, &rt_l, &rid_l, &fp_l, ridx_l);
                        s.request_response_if_needed();
                    }
                }),
                on_toggle_expand: Box::new(move |s| {
                    if s.rp_expanded_id.as_deref() == Some(rkey_exp.as_str()) {
                        s.rp_expanded_id = None;
                    } else {
                        s.rp_expanded_id = Some(rkey_exp.clone());

                        if !rid_usage.is_empty() {
                            s.proto.query_resource_usage(&rtype_usage, &rid_usage);
                        }
                    }
                }),
                on_start_edit: Box::new(move |s| {
                    s.rp_expanded_id = Some(rkey_ed.clone());
                    s.rp_editing_meta_id = Some(rkey_ed.clone());
                    s.rp_edit_name = crate::text_field::TextEdit::new(&rname_ed);
                    s.rp_edit_tags = crate::text_field::TextEdit::new(&rtags_ed);
                    s.rp_edit_category = crate::text_field::TextEdit::new(&rcat_ed);
                }),
                on_filter_creator: Some(Box::new(move |s| {
                    s.rp_creator_filter = creator_f.clone();
                })),
                on_filter_tag: Some(Box::new(|s, tg| {
                    s.rp_tag_filter = tg;
                    s.resource_picker_index_sig.clear();
                })),
                on_toggle_check: None,
            },
        ))
    };

    let single_pack = pack_members.values().filter(|m| m.len() >= 2).count() == 1;

    for r in &combined {
        let members = group_packs_on
            .then(|| pack_members.get(r.pack_key.as_str()).filter(|m| m.len() >= 2))
            .flatten();
        let Some(members) = members else {
            rows = emit_row(rows, r, &r.name, false);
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
        let img = members
            .iter()
            .find_map(|&m| {
                let u = combined[m].image_url.trim();
                (!u.is_empty()).then_some(u)
            })
            .unwrap_or("");
        let open = s
            .rp_pack_open
            .get(&r.pack_key)
            .copied()
            .unwrap_or(narrowed || single_pack);
        let first_rtype = combined[members[0]].resource_type.as_str();
        let mixed = members
            .iter()
            .any(|&m| !combined[m].resource_type.eq_ignore_ascii_case(first_rtype));
        let pack_rtype = if mixed { "mixed" } else { first_rtype };
        let pk_key = r.pack_key.clone();
        rows = rows.child(build_pack_header_row(
            s,
            theme,
            "rp",
            &r.pack_key,
            &title,
            members.len(),
            &creator,
            pack_rtype,
            img,
            open,
            false,
            move |s| {
                s.rp_pack_open.insert(pk_key.clone(), !open);
            },
        ));

        if open {
            for &m in members {
                let member = &combined[m];
                let short = name_within_pack(&member.name, &title);
                rows = emit_row(rows, member, &short, true);
            }
        }
    }

    if include_idx && idx.query_total > idx.items.len() && !idx.loading {
        let remaining = idx.query_total.saturating_sub(idx.items.len());
        rows = rows.child(el().w_full().py(8.0).center().child(skinned_button(
            "rp-idx/load-more",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(&tr_args("effects.loadMoreMore", &[("remaining", &remaining)])),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.rp_index_limit = s.rp_index_limit.saturating_add(120);
                s.resource_picker_index_sig.clear();
            },
        )));
    }

    if combined.is_empty() && s.client.ext.folder_browser_dirs.is_empty() {
        let rp_has_filters = !s.resource_search.text.trim().is_empty()
            || s.rp_favorites_only
            || !s.rp_tag_filter.is_empty()
            || !s.rp_creator_filter.is_empty()
            || s.rp_arch_filter != "any"
            || s.rp_source_filter != "any"
            || s.rp_status_filter != "all";
        let mut empty_box = col().w_full().py(32.0).items_center().gap(10.0).child(
            text(if include_idx && idx.loading {
                tr("effects.searchingLocalIndex")
            } else {
                tr("library.nothingMatches")
            })
            .font(theme.ui_font(12.0, 500.0))
            .color(theme.modal_text_muted()),
        );

        if rp_has_filters && !(include_idx && idx.loading) {
            empty_box = empty_box.child(skinned_button(
                "rp/empty-clear",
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
                    s.resource_search = crate::text_field::TextEdit::new("");
                    s.rp_favorites_only = false;
                    s.rp_tag_filter.clear();
                    s.rp_creator_filter.clear();
                    s.rp_arch_filter = "any".to_string();
                    s.rp_source_filter = "any".to_string();
                    s.rp_status_filter = "all".to_string();
                    s.resource_picker_index_sig.clear();
                },
            ));
        }

        rows = rows.child(empty_box);
    }

    let main_col = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(12.0)
        .gap(8.0)
        .child(toolbar)
        .child(chips_row)
        .child(path_bar)
        .child(
            col()
                .key("rp/lib-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        );

    if narrow_rail {
        let mut stacked = col().w_full().grow(1.0).min_h(0.0);

        if s.rp_places_open {
            stacked = stacked
                .child(rail)
                .child(el().w_full().h(1.0).fill(theme.modal_border()));
        }

        stacked.child(main_col)
    } else {
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(rail)
            .child(el().w(1.0).h_full().fill(theme.modal_border()))
            .child(main_col)
    }
}

// ── Tone3000 Tab inside Resource Picker (`tone3000Tab.ts`) ────────────────────

fn build_t3k_picker_panel(s: &AppState, theme: &Theme, rp: &ResourcePickerState) -> El {
    let is_ir = rp.resource_type.eq_ignore_ascii_case("ir");
    let cat_val = if s.rp_t3k_category.is_empty() {
        if is_ir { "ir" } else { "amp" }
    } else {
        s.rp_t3k_category.as_str()
    };

    let cats: Vec<(&str, &str)> = if is_ir {
        vec![
            ("ir", tr("library.allIrs")),
            ("cab", tr("common.cabIr")),
            ("space", tr("tone3000.roomReverbIr")),
        ]
    } else {
        vec![
            ("amp", tr("common.amps")),
            ("pedal", tr("common.pedalsFx")),
            ("preamp", tr("common.preamps")),
            ("full-rig", tr("common.fullRigs")),
            ("outboard", tr("common.outboard")),
            ("all", tr("common.allGear")),
        ]
    };
    let cat_cur = cats.iter().position(|(v, _)| *v == cat_val).unwrap_or(0);
    let cats_pick = cats.clone();

    let sorts: [(&str, &str); 3] = [
        ("popular", tr("common.popular")),
        ("newest", tr("common.recent")),
        ("trending", tr("common.trending")),
    ];
    let sort_cur = sorts
        .iter()
        .position(|(v, _)| *v == s.rp_t3k_sort.as_str())
        .unwrap_or(0);

    let archs: [(&str, &str); 4] = [
        ("2", "A2"),
        ("1", "A1"),
        ("custom", tr("common.custom")),
        ("", tr("common.any")),
    ];
    let arch_cur = archs
        .iter()
        .position(|(v, _)| *v == s.client.ext.t3k_arch.as_str())
        .unwrap_or(3);

    let rp_type_sub = rp.resource_type.clone();
    let rp_type_go = rp.resource_type.clone();
    let rp_type_ref = rp.resource_type.clone();
    use crate::app_state::{RpT3kDetailTab, RpT3kMode};
    let trigger_search = move |s: &mut AppState, rt: &str| {
        s.client.ext.t3k_page = 1;
        let mode = if s.rp_t3k_mode == RpT3kMode::Favorites {
            "favorites"
        } else {
            "search"
        };
        let q = s.resource_search.text.trim().to_string();
        let cat = if s.rp_t3k_category.is_empty() {
            if rt == "ir" { "ir" } else { "amp" }.to_string()
        } else {
            s.rp_t3k_category.clone()
        };
        let sort = s.rp_t3k_sort.clone();
        s.rp_t3k_sig.clear();
        s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
    };

    let toolbar = fit_row(s, "rp/t3k-bar", || {
        let mut r = row()
            .gap(6.0)
            .center_y()
            .child(segmented(
                "rp-t3k/mode",
                theme,
                &[
                    tr("common.browse").to_string(),
                    tr("common.byAudio").to_string(),
                    tr("common.favourites").to_string(),
                ],
                Some(s.rp_t3k_mode.as_usize()),
                30.0,
                |s, idx| {
                    s.rp_t3k_mode = RpT3kMode::from_usize_clamped(idx);
                    s.client.ext.t3k_page = 1;
                    s.rp_t3k_sig.clear();
                },
            ))
            .child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(140.0)
                    .h(30.0)
                    .px(8.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
                    .child(
                        text_input(&s.resource_search, theme.ui_font(12.0, 400.0))
                            .single_line()
                            .label(tr("effects.searchResources"))
                            .placeholder(tr("library.searchAmpsAndPedals"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.resource_search)
                            .on_submit(move |s: &mut AppState, _tx| trigger_search(s, &rp_type_sub)),
                    ),
            )
            .child(skinned_button(
                "rp-t3k/search-go",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.search")),
                None,
                30.0,
                11.5,
                false,
                move |s| trigger_search(s, &rp_type_go),
            ))
            .child(dropdown(
                "rp-t3k/cat",
                s,
                theme,
                cats[cat_cur].1,
                None,
                30.0,
                cats.iter()
                    .enumerate()
                    .map(|(i, (_, l))| DropdownItem::new(*l, i == cat_cur))
                    .collect(),
                move |s, idx| {
                    if let Some((v, _)) = cats_pick.get(idx) {
                        s.rp_t3k_category = (*v).to_string();
                        s.client.ext.t3k_page = 1;
                        s.rp_t3k_sig.clear();
                    }
                },
            ))
            .child(dropdown(
                "rp-t3k/sort",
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
                move |s, idx| {
                    if let Some(&(k, _)) = sorts.get(idx) {
                        s.rp_t3k_sort = k.to_string();
                        s.client.ext.t3k_page = 1;
                        s.rp_t3k_sig.clear();
                    }
                },
            ));

        if !is_ir {
            r = r.child(dropdown(
                "rp-t3k/arch",
                s,
                theme,
                archs[arch_cur].1,
                Some(78.0),
                30.0,
                archs
                    .iter()
                    .enumerate()
                    .map(|(i, (_, l))| DropdownItem::new(*l, i == arch_cur))
                    .collect(),
                move |s, idx| {
                    if let Some(&(k, _)) = archs.get(idx) {
                        s.client.ext.t3k_arch = k.to_string();
                        s.client.ext.t3k_page = 1;
                        s.rp_t3k_sig.clear();
                    }
                },
            ));
        }

        r
    });

    let owned_ids = owned_tone3000_model_ids(s);
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .trim()
        .is_empty()
        && !s.client.ext.t3k_auth_expired;
    let t3k_signed_in = signed_in;
    let mut list = col().w_full().gap(4.0);

    if s.rp_t3k_mode == RpT3kMode::ByAudio {
        list = list.child(crate::ui::tones_t3k::build_audio_search_view(s, theme));
    } else if s.rp_t3k_mode == RpT3kMode::Favorites && !t3k_signed_in {
        list = list.child(
            col()
                .w_full()
                .py(44.0)
                .items_center()
                .gap(12.0)
                .child(icon_el(&s.assets, "ui-heart", 24.0, theme.modal_text_muted()))
                .child(
                    text(tr("library.signInWithYourTone3000"))
                        .font(theme.ui_font(12.5, 500.0))
                        .color(theme.modal_text_secondary())
                        .wrap(),
                )
                .child(skinned_button(
                    "rp-t3k/fav-signin",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-external"),
                    Some(tr("common.signInWithTone3000")),
                    None,
                    30.0,
                    11.5,
                    false,
                    |s| {
                        s.proto.start_tone3000_oauth();
                        s.client.set_toast(tr("tone3000.completeSignInInYour"));
                    },
                )),
        );
    } else if s.client.ext.t3k_loading {
        list = list.child(
            el().w_full().py(36.0).center().child(
                text(tr("effects.searchingTone3000"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    } else if !s.client.ext.t3k_error.is_empty() {
        list = list.child(
            el().w_full().py(24.0).px(12.0).center().child(
                text(s.client.ext.t3k_error.as_str())
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.warning())
                    .wrap(),
            ),
        );
    } else if s.client.ext.t3k_tones.is_empty() {
        list = list.child(
            el().w_full().py(36.0).center().child(
                text(tr("effects.noTone3000TonesFoundTry"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    } else {
        for tone in &s.client.ext.t3k_tones {
            let is_exp = s.rp_t3k_expanded_tone_id.as_deref() == Some(tone.id.as_str());
            let tid_toggle = tone.id.clone();
            let need_models = tone.models.is_empty();
            let is_fav = s.client.ext.t3k_favorites_ids.contains(&tone.id);
            let tid_fav = tone.id.clone();

            let mut meta_parts: Vec<String> = Vec::new();

            if !tone.creator.is_empty() {
                meta_parts.push(tr_args("common.by", &[("author", &tone.creator)]));
            }

            if !tone.gear.is_empty() {
                meta_parts.push(describe_t3k_gear(&tone.gear).to_string());
            }

            if tone.models_count > 0 {
                meta_parts.push(tr_args("library.modelCount", &[("count", &tone.models_count)]));
            }

            if tone.downloads > 0 {
                meta_parts.push(tr_args(
                    "common.downloads",
                    &[("count", &format_compact_count(tone.downloads))],
                ));
            }

            let meta = meta_parts.join(" · ");
            let thumb = build_resource_thumbnail(s, theme, &rp.resource_type, &tone.thumbnail_url);

            let mut head = row()
                .key(format!("rp-t3k/hdr/{}", tone.id))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(10.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .hover_fill(set_alpha(theme.modal_text(), 0.05))
                .on_press(move |s: &mut AppState| {
                    if s.rp_t3k_expanded_tone_id.as_deref() == Some(tid_toggle.as_str()) {
                        s.rp_t3k_expanded_tone_id = None;
                    } else {
                        s.rp_t3k_expanded_tone_id = Some(tid_toggle.clone());
                        s.rp_t3k_detail_tab = RpT3kDetailTab::Models;

                        if need_models {
                            s.proto.fetch_tone3000_models(&tid_toggle);
                        }
                    }
                })
                .child(thumb)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(tone.title.as_str())
                                .font(theme.ui_font(12.5, 500.0))
                                .color(theme.modal_text())
                                .truncate(),
                        )
                        .child(
                            text(meta)
                                .font(theme.ui_font(10.5, 400.0))
                                .color(theme.modal_text_muted())
                                .truncate(),
                        ),
                );

            if !tone.architecture.is_empty() {
                head = head.child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.16))
                        .child(
                            text(tone.architecture.as_str())
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.accent()),
                        ),
                );
            }

            if signed_in {
                head = head.child(
                    el().key(format!("rp-t3k/fav/{}", tone.id))
                        .role("button")
                        .focusable(true)
                        .size(28.0, 28.0)
                        .center()
                        .radius(5.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| s.proto.toggle_tone3000_favorite(&mut s.client, &tid_fav))
                        .child(icon_el(
                            &s.assets,
                            if is_fav { "ui-heart-filled" } else { "ui-heart" },
                            13.0,
                            if is_fav {
                                theme.preset_favorite()
                            } else {
                                theme.modal_text_muted()
                            },
                        )),
                );
            }

            head = head.child(icon_el(
                &s.assets,
                if is_exp { "ui-chevron-down" } else { "ui-chevron-right" },
                11.0,
                theme.modal_text_muted(),
            ));

            let mut tone_box = col()
                .key(format!("rp-t3k/tone/{}", tone.id))
                .w_full()
                .radius(7.0)
                .fill(if is_exp {
                    theme.modal_bg_raised()
                } else {
                    set_alpha(theme.modal_bg_raised(), 0.55)
                })
                .border(
                    1.0,
                    if is_exp {
                        set_alpha(theme.accent(), 0.45)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .child(head);

            if is_exp {
                let inner_tabs = row()
                    .w_full()
                    .px(12.0)
                    .py(6.0)
                    .gap(8.0)
                    .center_y()
                    .child(segmented(
                        &format!("rp-t3k/dtabs/{}", tone.id),
                        theme,
                        &[tr("common.models").to_string(), tr("common.details").to_string()],
                        Some(s.rp_t3k_detail_tab.as_usize()),
                        24.0,
                        |s, idx| s.rp_t3k_detail_tab = RpT3kDetailTab::from_usize_clamped(idx),
                    ))
                    .child(spacer())
                    .children((!tone.models.is_empty()).then(|| {
                        let tone_all = tone.clone();
                        let rt_all = rp.resource_type.clone();
                        skinned_button(
                            &format!("rp-t3k/imp-all/{}", tone.id),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-download"),
                            Some(tr("common.importAll")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                let rt_s = if rt_all == "ir" { "ir" } else { "nam" };
                                let mut queued = 0usize;

                                for m in &tone_all.models {
                                    if !m.download_url.is_empty() {
                                        s.proto.send(
                                            "importRemoteResource",
                                            crate::model_ext::tone3000_import_request(
                                                &tone_all,
                                                m,
                                                rt_s,
                                                &format!("rp-t3k-all-{}", m.id),
                                            ),
                                        );
                                        queued += 1;
                                    }
                                }

                                s.client.set_toast(tr_args(
                                    "tone3000.importingCapturesFrom",
                                    &[("count", &queued), ("title", &tone_all.title)],
                                ));
                            },
                        )
                    }));

                tone_box = tone_box
                    .child(el().w_full().h(1.0).fill(theme.modal_border()))
                    .child(inner_tabs);

                if s.rp_t3k_detail_tab == RpT3kDetailTab::Details {
                    let mut det = col().w_full().px(12.0).pb(10.0).gap(6.0);

                    if !tone.description.trim().is_empty() {
                        det = det.child(
                            text(tone.description.trim())
                                .font(theme.ui_font(11.0, 400.0))
                                .color(theme.modal_text_secondary())
                                .w_full()
                                .wrap(),
                        );
                    }

                    if !tone.tags.is_empty() {
                        let mut tg_row = row().w_full().gap(5.0).flex_wrap();

                        for tg in tone.tags.iter().take(10) {
                            tg_row = tg_row.child(
                                el().px(7.0)
                                    .py(2.0)
                                    .radius(10.0)
                                    .fill(set_alpha(theme.modal_text(), 0.08))
                                    .child(
                                        text(tg.as_str())
                                            .font(theme.ui_font(9.5, 500.0))
                                            .color(theme.modal_text_secondary()),
                                    ),
                            );
                        }

                        det = det.child(tg_row);
                    }

                    tone_box = tone_box.child(det);
                } else {
                    let mut mlist = col().w_full().px(12.0).pb(10.0).gap(4.0);

                    if tone.models.is_empty() {
                        mlist = mlist.child(
                            text(tr("common.loadingModels2"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_muted()),
                        );
                    } else {
                        for m in &tone.models {
                            let is_owned = owned_ids.contains(&m.id);
                            let is_prev = s.client.ext.t3k_preview_active && s.client.ext.t3k_preview_name == m.name;
                            let rtype = rp.resource_type.clone();
                            let rtype_imp = rp.resource_type.clone();
                            let rtype_dbl = rp.resource_type.clone();
                            let nid_prev = rp.node_id.clone();
                            let nid_imp = rp.node_id.clone();
                            let nid_dbl = rp.node_id.clone();
                            let ridx = rp.resource_index;
                            let mid = m.id.clone();
                            let mid_imp = m.id.clone();
                            let mid_dbl = m.id.clone();
                            let mname = m.name.clone();
                            let mname_imp = m.name.clone();
                            let mname_dbl = m.name.clone();
                            let murl = m.download_url.clone();
                            let murl_imp = m.download_url.clone();
                            let creator = tone.creator.clone();
                            let gear = tone.gear.clone();
                            let tone_imp = tone.clone();
                            let tone_dbl = tone.clone();
                            let model_imp = m.clone();
                            let model_dbl = m.clone();
                            let arch_txt = if !m.architecture.is_empty() {
                                m.architecture.as_str()
                            } else {
                                tone.architecture.as_str()
                            };

                            mlist = mlist.child(
                                row()
                                    .key(format!("rp-t3k/m/{}", m.id))
                                    .w_full()
                                    .px(10.0)
                                    .py(6.0)
                                    .gap(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(if is_prev { theme.accent_tint() } else { theme.surface() })
                                    .border(1.0, if is_prev { theme.accent() } else { theme.modal_border() })
                                    .cursor(Cursor::Pointer)
                                    .on_double_press(move |s: &mut AppState| {
                                        if murl.is_empty() {
                                            return;
                                        }

                                        let req_id = format!("rp-t3k-load-{mid_dbl}");
                                        s.client.ext.pending_resource_assign =
                                            Some(crate::model_ext::PendingResourceAssign {
                                                request_id: req_id.clone(),
                                                node_id: nid_dbl.clone(),
                                                resource_type: rtype_dbl.clone(),
                                                resource_index: ridx,
                                                for_cab_match: s.resource_picker_for_cab_match,
                                                preset_id: s.client.active_preset_id.clone(),
                                            });
                                        let rt_s = if rtype_dbl == "ir" { "ir" } else { "nam" };
                                        s.proto.send(
                                            "importRemoteResource",
                                            crate::model_ext::tone3000_import_request(
                                                &tone_dbl, &model_dbl, rt_s, &req_id,
                                            ),
                                        );
                                        s.client.set_toast(tr_args(
                                            "effects.downloadingLoading",
                                            &[("mnameImp", &mname_dbl)],
                                        ));
                                        s.resource_picker = None;
                                    })
                                    .child(
                                        text(m.name.as_str())
                                            .font(theme.ui_font(11.5, 500.0))
                                            .color(theme.modal_text())
                                            .truncate()
                                            .grow(1.0)
                                            .min_w(0.0),
                                    )
                                    .children(is_owned.then(|| {
                                        text(tr("library.inLibrary"))
                                            .font(theme.ui_font(9.5, 600.0))
                                            .color(theme.success())
                                    }))
                                    .children((!arch_txt.is_empty()).then(|| {
                                        el().px(5.0)
                                            .py(1.0)
                                            .radius(3.0)
                                            .fill(set_alpha(theme.accent(), 0.14))
                                            .child(text(arch_txt).font(theme.ui_font(8.5, 700.0)).color(theme.accent()))
                                    }))
                                    .child(
                                        skinned_button(
                                            &format!("rp-t3k/prev/{}", m.id),
                                            theme,
                                            &s.assets,
                                            if is_prev { ButtonLook::Active } else { ButtonLook::Edged },
                                            Some(if is_prev { "ui-stop" } else { "ui-play" }),
                                            None,
                                            Some(28.0),
                                            24.0,
                                            11.0,
                                            murl_imp.is_empty(),
                                            move |s| {
                                                if is_prev {
                                                    s.client.ext.t3k_preview_active = false;
                                                    s.client.ext.t3k_preview_loading = false;
                                                    s.client.ext.t3k_preview_node_id.clear();
                                                    s.client.ext.t3k_preview_name.clear();
                                                    s.proto.cancel_preview_resource(&nid_prev, ridx);
                                                } else {
                                                    s.client.ext.t3k_preview_active = true;
                                                    s.client.ext.t3k_preview_loading = true;
                                                    s.client.ext.t3k_preview_node_id = nid_prev.clone();
                                                    s.client.ext.t3k_preview_name = mname.clone();
                                                    s.proto.send(
                                                        "previewRemoteResource",
                                                        json!({
                                                            "resourceType": rtype,
                                                            "tempResourceId": format!("preview:tone3000:{mid}"),
                                                            "nodeId": nid_prev,
                                                            "resourceIndex": ridx,
                                                            "url": murl_imp,
                                                            "name": mname,
                                                            "source": "tone3000",
                                                            "sourceId": mid,
                                                            "creator": creator,
                                                            "gear": gear,
                                                        }),
                                                    );
                                                    s.client
                                                        .set_toast(tr_args("effects.previewing", &[("mname", &mname)]));
                                                }
                                            },
                                        )
                                        .help(if is_prev {
                                            tr("common.stop")
                                        } else {
                                            tr("common.preview")
                                        }),
                                    )
                                    .children((!is_ir).then(|| {
                                        let tone_sim = tone.clone();
                                        let model_sim = m.clone();
                                        skinned_button(
                                            &format!("rp-t3k/sim/{}", m.id),
                                            theme,
                                            &s.assets,
                                            ButtonLook::Tool,
                                            Some("ui-waveform"),
                                            Some(tr("tone3000.similar")),
                                            None,
                                            24.0,
                                            10.0,
                                            false,
                                            move |s| {
                                                s.rp_t3k_mode = RpT3kMode::ByAudio;
                                                s.proto.fetch_tone3000_similar_model(
                                                    &mut s.client,
                                                    &tone_sim,
                                                    &model_sim,
                                                );
                                            },
                                        )
                                        .help(tr("common.similarTones"))
                                    }))
                                    .child(skinned_button(
                                        &format!("rp-t3k/load/{}", m.id),
                                        theme,
                                        &s.assets,
                                        ButtonLook::Primary,
                                        None,
                                        Some(tr("common.select2")),
                                        None,
                                        24.0,
                                        10.0,
                                        m.download_url.is_empty(),
                                        move |s| {
                                            let req_id = format!("rp-t3k-load-{mid_imp}");
                                            s.client.ext.pending_resource_assign =
                                                Some(crate::model_ext::PendingResourceAssign {
                                                    request_id: req_id.clone(),
                                                    node_id: nid_imp.clone(),
                                                    resource_type: rtype_imp.clone(),
                                                    resource_index: ridx,
                                                    for_cab_match: s.resource_picker_for_cab_match,
                                                    preset_id: s.client.active_preset_id.clone(),
                                                });
                                            let rt_s = if rtype_imp == "ir" { "ir" } else { "nam" };
                                            s.proto.send(
                                                "importRemoteResource",
                                                crate::model_ext::tone3000_import_request(
                                                    &tone_imp, &model_imp, rt_s, &req_id,
                                                ),
                                            );
                                            s.client.set_toast(tr_args(
                                                "effects.downloadingLoading",
                                                &[("mnameImp", &mname_imp)],
                                            ));
                                            s.resource_picker = None;
                                        },
                                    )),
                            );
                        }
                    }

                    tone_box = tone_box.child(mlist);
                }
            }

            list = list.child(tone_box);
        }
    }

    let cur_p = s.client.ext.t3k_page.max(1);
    let tot_p = s.client.ext.t3k_total_pages.max(1);
    let pagination = row()
        .w_full()
        .pt(6.0)
        .center_y()
        .gap(8.0)
        .child(skinned_button(
            "rp-t3k/refresh",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-refresh"),
            Some(tr("common.refresh")),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                s.client.ext.t3k_query_cache.clear();
                trigger_search(s, &rp_type_ref);
            },
        ))
        .child(spacer())
        .child(skinned_button(
            "rp-t3k/prev-pg",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-chevron-left"),
            Some(tr("common.prev")),
            None,
            26.0,
            10.5,
            cur_p <= 1,
            |s| {
                if s.client.ext.t3k_page > 1 {
                    s.client.ext.t3k_page -= 1;
                    s.rp_t3k_sig.clear();
                }
            },
        ))
        .child(
            text(tr_args("common.page3", &[("page", &cur_p), ("total", &tot_p)]))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.modal_text_secondary()),
        )
        .child(skinned_button(
            "rp-t3k/next-pg",
            theme,
            &s.assets,
            ButtonLook::Edged,
            narrow_icon("ui-chevron-right"),
            Some(tr("common.next")),
            None,
            26.0,
            10.5,
            cur_p >= tot_p,
            |s| {
                if s.client.ext.t3k_page < s.client.ext.t3k_total_pages {
                    s.client.ext.t3k_page += 1;
                    s.rp_t3k_sig.clear();
                }
            },
        ));

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(toolbar)
        .child(
            col()
                .key("rp/t3k-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(pagination)
}
