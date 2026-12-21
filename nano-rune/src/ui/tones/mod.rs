mod community;
mod community_card;
mod community_feed;
mod library_bar;
mod local_folders;
mod local_presets;
mod ts_auth;
mod ts_packs_profile;
mod ts_publish;

use community::*;
pub use library_bar::build_library_drop_strip;
pub(crate) use library_bar::{audition_row, build_audition_bar, library_load_target};
pub(crate) use local_folders::find_folder_recursive;
pub use local_folders::folder_path_for;
use local_presets::*;
pub use ts_auth::{build_ts_auth_modal_overlay, open_publish_modal};
pub use ts_packs_profile::{
    build_ts_pack_detail_modal_overlay, build_ts_pack_modal_overlay, build_ts_profile_modal_overlay,
};
pub use ts_publish::build_ts_publish_modal_overlay;

use crate::app_config;
use crate::app_state::{
    AppState, CommunitySection, ConfirmAction, DropdownItem, PendingPresetAction, PresetFilter, T3kMode, TonesTab,
};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model_ext::InstalledToneSharing;
use crate::name_order::compare_names;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{as_icons, fit_row, icons_only, narrow_icon};
use crate::ui::resource_rows::{ResourceRowData, copy_text_to_clipboard};
use crate::ui::setlist;
use crate::ui::side_menu::{tab_strip, with_menu};
use crate::ui::tones_library::build_models_library_tab;
use crate::ui::tones_t3k::{build_tone3000_tab, format_compact_count};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, pill_tab, pill_tab_with, segmented, skinned_button};
use crate::ui_shared;
use rune::{Align, Color, Cursor, El, GrowthSpec, Key, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Deterministic HSL(hue, 62%, 55%) accent colour matching `core/ui/ts/utils.ts::idAccentColor`.
pub fn id_accent_color(id: &str) -> Color {
    let mut hash: u32 = 5381;

    for ch in id.encode_utf16() {
        hash = hash.wrapping_mul(33) ^ (ch as u32);
    }

    crate::theme::hsl_to_color((hash % 360) as f32, 0.62, 0.55)
}

/// Full 4-tab WebView Tones Panel (`sharing-panel.html` + `tones-local-presets.html` + `tones-tone3000.html` + `tones-models.html`).
pub fn build_tones_page(s: &AppState, theme: &Theme) -> El {
    let on_tab = |tab: TonesTab| {
        move |s: &mut AppState| {
            s.tones_tab = tab;

            match tab {
                TonesTab::Community if s.client.ext.community_items.is_empty() && !s.client.ext.community_loading => {
                    let sec = s.tones_community_section.wire_key();
                    let q = s.tones_community_search.text.clone();
                    s.proto.fetch_community(&mut s.client, sec, &q);
                }
                TonesTab::YourPresets if s.client.preset_list.is_empty() => {
                    s.proto.send("getPresetList", json!({}));
                    s.proto.send("getPresetFolders", json!({}));
                }
                TonesTab::Tone3000 => {
                    if s.tones_t3k_mode == T3kMode::Discover {
                        s.proto.fetch_tone3000_discover(&mut s.client, false);
                    } else if s.client.ext.t3k_tones.is_empty() && !s.client.ext.t3k_loading {
                        let q = s.tones_t3k_search.text.clone();
                        let sort = s.tones_t3k_sort.clone();
                        let cat = s.tones_t3k_category.clone();
                        let cr = s
                            .t3k_creator_filter
                            .as_ref()
                            .map(|(u, _)| u.clone())
                            .unwrap_or_default();
                        let mode = if s.tones_t3k_mode == T3kMode::Favorites {
                            "favorites"
                        } else {
                            "search"
                        };
                        s.proto
                            .fetch_tone3000_with_creator(&mut s.client, mode, &q, &sort, &cat, &cr);
                    }
                }
                TonesTab::Library => {
                    s.proto.get_local_index_status();
                    s.client.ext.local_index.last_query_sig.clear();
                }
                _ => {}
            }
        }
    };
    let tab_btn = |tab: TonesTab, label: &'static str| {
        pill_tab(
            &format!("tones/tab/{}", tab.as_usize()),
            theme,
            label,
            s.tones_tab == tab,
            on_tab(tab),
        )
    };
    // The TONE3000 tab shows the TONE3000 wordmark, as in the WebView.
    let t3k_tab = || {
        let logo = match s.assets.image_sized("images/icons/tone3000-logo.svg", 90.0, 2.0) {
            Some(px) => el().w(84.0).h(13.0).pixels_fit(&px, SurfaceFit::Fit).label("TONE3000"),
            None => text("TONE3000")
                .font(theme.ui_font(12.5, 700.0))
                .color(theme.text_secondary()),
        };

        pill_tab_with(
            "tones/tab/2",
            theme,
            logo,
            s.tones_tab == TonesTab::Tone3000,
            on_tab(TonesTab::Tone3000),
        )
    };

    let show_community = s.client.ext.feature_enabled("toneSharing");
    let show_t3k = s.client.ext.feature_enabled("tone3000");

    let mut tabs = Vec::new();

    if show_community {
        tabs.push(tab_btn(TonesTab::Community, tr("common.communityPresets")));
    }

    tabs.push(tab_btn(TonesTab::YourPresets, tr("common.yourPresets")));

    if show_t3k {
        tabs.push(t3k_tab());
    }

    // Always keep Library (Models & IRs) accessible (matching WebView Tones panel)
    tabs.push(tab_btn(TonesTab::Library, tr("common.library")));
    let playing = if !s.client.ext.previewing_community_title.is_empty() {
        row()
            .px(10.0)
            .py(4.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(
                text(tr_args(
                    "common.previewing3",
                    &[("title", &s.client.ext.previewing_community_title)],
                ))
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.accent()),
            )
            .child(skinned_button(
                "tones/stop-prev",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(18.0),
                18.0,
                9.0,
                false,
                |s| {
                    s.stop_community_preview();
                },
            ))
    } else if s.client.ext.t3k_preview_active {
        let preview_label = if s.client.ext.t3k_preview_loading {
            tr_args(
                "tone3000.downloadingPreviewing",
                &[("mname", &s.client.ext.t3k_preview_name)],
            )
        } else {
            tr_args("tones.auditioning", &[("name", &s.client.ext.t3k_preview_name)])
        };
        row()
            .px(10.0)
            .py(4.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(
                text(preview_label)
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent()),
            )
            .child(skinned_button(
                "tones/stop-t3k-prev",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(18.0),
                18.0,
                9.0,
                false,
                |s| {
                    let nid = s.client.ext.t3k_preview_node_id.clone();
                    s.client.ext.t3k_preview_active = false;
                    s.client.ext.t3k_preview_loading = false;
                    s.client.ext.t3k_preview_node_id.clear();
                    s.client.ext.t3k_preview_name.clear();
                    s.proto.cancel_preview_resource(&nid, 0);
                },
            ))
    } else {
        el()
    };

    let effective_tab = match s.tones_tab {
        TonesTab::Community if show_community => TonesTab::Community,
        TonesTab::Tone3000 if show_t3k => TonesTab::Tone3000,
        TonesTab::Library => TonesTab::Library,
        _ => TonesTab::YourPresets,
    };

    let narrow = s.is_narrow();
    let side = if narrow { 10.0 } else { 24.0 };
    let tab_bar = if narrow {
        let strip = tab_strip("tones/tabs", format!("tones/tab/{}", effective_tab.as_usize()), tabs);
        col().w_full().px(side).pt(6.0).gap(4.0).child(strip).child(playing)
    } else {
        row()
            .w_full()
            .h(46.0)
            .px(side)
            .pt(10.0)
            .gap(6.0)
            .center_y()
            .children(tabs)
            .child(spacer())
            .child(playing)
    };

    let body = match effective_tab {
        TonesTab::Community => build_community_tab(s, theme),
        TonesTab::YourPresets => build_your_presets_tab(s, theme),
        TonesTab::Tone3000 => build_tone3000_tab(s, theme),
        TonesTab::Library => build_models_library_tab(s, theme),
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(tab_bar)
        .child(
            row()
                .w_full()
                .px(side)
                .pt(6.0)
                .child(el().w_full().h(1.0).fill(theme.border_medium())),
        )
        .child(body)
}

// ── Tab 0: Community Presets (Tone Sharing) ────────────────────────────────────

/// The Models & IRs tag filter as `queryLocalIndex` takes it.
pub fn library_query_tags(s: &AppState) -> Vec<String> {
    let t = s.tones_lib_tag_filter.trim();

    if t.is_empty() { Vec::new() } else { vec![t.to_string()] }
}
