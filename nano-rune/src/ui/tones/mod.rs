mod community;
mod community_actions;
mod community_card;
mod community_feed;
mod library_bar;
mod local_folders;
mod local_presets;
mod phone;
mod ts_admin_edit;
mod ts_auth;
mod ts_dialog;
mod ts_pack_detail;
mod ts_pack_editor;
mod ts_publish;

pub(crate) use community::refetch_community;
use community::*;
pub use library_bar::build_library_drop_strip;
pub(crate) use library_bar::{audition_row, build_audition_bar};
pub(crate) use local_folders::find_folder_recursive;
pub use local_folders::folder_path_for;
use local_presets::*;
pub(crate) use phone::tones_bar;
pub use ts_admin_edit::build_ts_admin_edit_modal_overlay;
pub use ts_auth::{build_ts_auth_modal_overlay, open_publish_modal};
pub use ts_pack_detail::build_ts_pack_detail_modal_overlay;
pub use ts_pack_editor::build_ts_pack_modal_overlay;
pub use ts_publish::{build_ts_publish_modal_overlay, build_ts_terms_modal_overlay};

use crate::app_config;
use crate::app_state::sharing::{FolderEntry, Picture, PictureFor};
use crate::app_state::{AppState, CommunitySection, ConfirmAction, DropdownItem, OpenForm, TonesTab};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model_ext::InstalledToneSharing;
use crate::name_order::compare_names;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{as_icons, fit_row};
use crate::ui::setlist;
use crate::ui::side_menu::{tab_strip, with_menu};
use crate::ui::tones_library::build_models_library_tab;
use crate::ui::tones_t3k::{build_tone3000_tab, format_compact_count};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, pill_tab, pill_tab_with, skinned_button};
use crate::ui_shared;
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Deterministic HSL(hue, 62%, 55%) accent colour matching `core/ui/ts/utils.ts::idAccentColor`.
pub fn id_accent_color(id: &str) -> Color {
    let mut hash: u32 = 5381;

    for ch in id.encode_utf16() {
        hash = hash.wrapping_mul(33) ^ (ch as u32);
    }

    crate::theme::hsl_to_color((hash % 360) as f32, 0.62, 0.55)
}

/// The margin at the sides of the tabs.
const SIDE: f32 = 24.0;

/// The tabs there are, in order, with their names.
fn tones_tabs(s: &AppState) -> Vec<(TonesTab, &'static str)> {
    let online = s.client.ext.feature_enabled("onlineTones");
    [
        (TonesTab::Community, tr("common.communityPresets")),
        (TonesTab::YourPresets, tr("common.yourPresets")),
        (TonesTab::Tone3000, tr("common.tone3000Caps")),
        (TonesTab::Library, tr("library.modelsIrs")),
    ]
    .into_iter()
    .filter(|(tab, _)| online || !matches!(tab, TonesTab::Community | TonesTab::Tone3000))
    .collect()
}

/// The tab on show: Your Presets in place of one that is switched off.
fn open_tones_tab(s: &AppState) -> TonesTab {
    let there = tones_tabs(s).iter().any(|(tab, _)| *tab == s.tones_tab);

    if there { s.tones_tab } else { TonesTab::YourPresets }
}

fn show_tones_tab(s: &mut AppState, tab: TonesTab) {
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
        TonesTab::Tone3000 => crate::ui::tones_t3k::show_tab(s),
        TonesTab::Library => {
            s.proto.get_local_index_status();
        }
        _ => {}
    }
}

/// The TONE3000 tab shows the TONE3000 wordmark, as in the WebView.
fn t3k_wordmark(s: &AppState, theme: &Theme) -> El {
    match s.assets.image_sized("images/icons/tone3000-logo.svg", 90.0, 2.0) {
        Some(px) => el().w(84.0).h(13.0).pixels_fit(&px, SurfaceFit::Fit).label("TONE3000"),
        None => text("TONE3000")
            .font(theme.ui_font(12.5, 700.0))
            .color(theme.text_secondary()),
    }
}

/// What is said of a TONE3000 model or IR being tried out.
fn preview_text(s: &AppState) -> String {
    let name = &s.client.ext.t3k_preview_name;

    if s.client.ext.t3k_preview_loading {
        tr_args("tone3000.downloadingPreviewing", &[("mname", name)])
    } else {
        tr_args("tones.auditioning", &[("name", name)])
    }
}

fn stop_t3k_preview(s: &mut AppState) {
    let nid = s.client.ext.t3k_preview_node_id.clone();
    s.client.ext.t3k_preview_active = false;
    s.client.ext.t3k_preview_loading = false;
    s.client.ext.t3k_preview_node_id.clear();
    s.client.ext.t3k_preview_name.clear();
    s.proto.cancel_preview_resource(&nid, 0, true);
}

/// Full 4-tab WebView Tones Panel (`sharing-panel.html` + `tones-local-presets.html` + `tones-tone3000.html` + `tones-models.html`).
pub fn build_tones_page(s: &AppState, theme: &Theme) -> El {
    let shown = open_tones_tab(s);

    let body = match shown {
        TonesTab::Community => build_community_tab(s, theme),
        TonesTab::YourPresets => build_your_presets_tab(s, theme),
        TonesTab::Tone3000 => build_tone3000_tab(s, theme),
        TonesTab::Library => build_models_library_tab(s, theme),
    };

    // There, each page has its own bar with a menu of these.
    if s.is_phone() {
        return col().w_full().h_full().min_h(0.0).child(body);
    }

    let tabs: Vec<El> = tones_tabs(s)
        .into_iter()
        .map(|(tab, label)| {
            let key = format!("tones/tab/{}", tab.as_usize());
            let on = shown == tab;

            if tab == TonesTab::Tone3000 {
                pill_tab_with(&key, theme, t3k_wordmark(s, theme), on, move |s| show_tones_tab(s, tab))
            } else {
                pill_tab(&key, theme, label, on, move |s| show_tones_tab(s, tab))
            }
        })
        .collect();
    // Community preset preview is already shown in the top control bar banner (A4-12);
    // only show the inline chip here for TONE3000 model/IR auditioning.
    let playing = if s.client.ext.t3k_preview_active {
        row()
            .px(10.0)
            .py(4.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(
                text(preview_text(s))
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
                stop_t3k_preview,
            ))
    } else {
        el()
    };

    let tab_bar = row()
        .w_full()
        .h(46.0)
        .px(SIDE)
        .pt(10.0)
        .gap(6.0)
        .center_y()
        .children(tabs)
        .child(spacer())
        .child(playing);

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(tab_bar)
        .child(
            row()
                .w_full()
                .px(SIDE)
                .pt(6.0)
                .child(el().w_full().h(1.0).fill(theme.border_medium())),
        )
        .child(body)
}

// ── Tab 0: Community Presets (Tone Sharing) ────────────────────────────────────
