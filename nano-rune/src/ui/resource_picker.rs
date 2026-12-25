//! WebView-parity Effect Resource Picker modal (`resource-browser-modal.html`).
//!
//! Two underline tabs (`Library` consolidated with the `LIBRARY` / `FOLDERS` source rail, and
//! `Tone3000` with right-aligned `"Powered by [TONE3000 logo]"`), shared `ResourceRow` rows,
//! pack grouping, live folder browsing with breadcrumbs & subdirectory rows, active filter chips,
//! and an always-visible Cancel / OK footer that properly reverts library, folder, and remote previews.

use rune::{Color, Cursor, El, SurfaceFit, col, el, row, spacer, text};

use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::tr;
use crate::model::{ResourcePickerState, ResourceRef};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::library::{self, Surface};
use crate::ui::widgets::{ButtonLook, skinned_button};

/// What the slot holds now: (library id, path).
pub(crate) fn current_slot_ref(s: &AppState, rp: &ResourcePickerState) -> (String, String) {
    s.client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&rp.node_id))
        .and_then(|n| n.resource_at(rp.resource_index.max(0) as usize))
        .map(|r| (r.resource_id.clone(), r.file_path.clone()))
        .unwrap_or_else(|| (rp.original_resource_id.clone(), rp.original_file_path.clone()))
}

/// Stops a TONE3000 model being heard in the slot, which puts back what was there.
pub(crate) fn stop_remote_preview(s: &mut AppState) {
    if s.client.ext.t3k_preview_active {
        let nid = s.client.ext.t3k_preview_node_id.clone();
        let slot = s
            .resource_picker
            .as_ref()
            .filter(|rp| rp.node_id == nid)
            .map_or(0, |rp| rp.resource_index);
        s.lib_ui.t3k_heard.clear();
        s.client.ext.t3k_preview_active = false;
        s.client.ext.t3k_preview_loading = false;
        s.client.ext.t3k_preview_node_id.clear();
        s.client.ext.t3k_preview_name.clear();
        s.proto.cancel_preview_resource(&nid, slot);
    }
}

/// Closes the picker and puts back what the slot held when it opened.
pub(crate) fn revert_picker(s: &mut AppState) {
    stop_remote_preview(s);
    s.lib_ui.cab_pick = None;

    if let Some(p) = s.resource_picker.take()
        && !s.resource_picker_for_cab_match
    {
        let (cur_id, cur_fp) = current_slot_ref(s, &p);

        if cur_id != p.original_resource_id || cur_fp != p.original_file_path {
            let original = ResourceRef {
                resource_type: p.resource_type,
                resource_id: p.original_resource_id,
                file_path: p.original_file_path,
                source: p.original_source,
                ..Default::default()
            };
            s.proto
                .put_node_resource(&mut s.client, &p.node_id, original, p.resource_index);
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
    let show_t3k_tab =
        s.client.ext.feature_enabled("onlineTones") && (rp.resource_type == "nam" || rp.resource_type == "ir");
    use crate::app_state::ResourcePickerTab;
    let active_tab = if s.resource_picker_tab == ResourcePickerTab::Tone3000 && show_t3k_tab {
        ResourcePickerTab::Tone3000
    } else {
        ResourcePickerTab::Library
    };

    let (cur_slot_id, cur_slot_fp) = current_slot_ref(s, &rp);
    let on_t3k = active_tab == ResourcePickerTab::Tone3000;
    let has_selection = if on_t3k {
        s.lib_ui.cab_remote.is_some()
    } else if s.resource_picker_for_cab_match {
        s.lib_ui.cab_pick.is_some()
    } else {
        !cur_slot_id.is_empty() || !cur_slot_fp.is_empty()
    };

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
                }),
            ))
            .child(u_tab(
                "rp/tab-t3k",
                tr("common.tone3000"),
                active_tab == ResourcePickerTab::Tone3000,
                Box::new(|s| s.resource_picker_tab = ResourcePickerTab::Tone3000),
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
        library::picker_t3k::build(s, theme, &rp)
    } else {
        library::view::build(s, theme, Surface::Picker)
    };

    // 4. Always-visible Raised Modal Footer (`modal-footer`: a hint, Cancel, and what takes the choice)
    let footer = row()
        .w_full()
        .px(18.0)
        .py(11.0)
        .gap(10.0)
        .center_y()
        .fill(theme.modal_bg_raised())
        .child(
            text(if on_t3k {
                ""
            } else {
                tr("library.selectAnItemToPreview")
            })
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
            Some(tr(if rp.resource_type == "ir" {
                "common.useThisIr"
            } else {
                "common.useThisModel"
            })),
            None,
            28.0,
            11.5,
            !has_selection,
            move |s| {
                if on_t3k {
                    library::picker_t3k_act::confirm_match(s);
                } else {
                    library::view::confirm_picker(s);
                }
            },
        ));

    let card_w = s.fit_w(900.0);
    let card_h = s.fit_h((s.viewport[1] * 0.85).clamp(420.0, 740.0));
    let card = col()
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
        .child(body)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(footer);

    el().key("res-picker/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| revert_picker(s))
        .child(card)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::GraphNode;
    use serde_json::json;

    #[test]
    fn cancel_puts_back_all_the_slot_held() {
        let mut s = AppState::for_ui_tests();
        let held = |id: &str, path: &str| ResourceRef {
            resource_type: "ir".into(),
            resource_id: id.into(),
            file_path: path.into(),
            source: json!({ "provider": "tone3000", "providerKey": "9" }),
            ..Default::default()
        };

        for original in [
            held("gone", ""),
            held("", "D:/irs/mine.wav"),
            held("gone", "D:/irs/mine.wav"),
        ] {
            let graph = &mut s.client.active_preset.as_mut().unwrap().graph;
            graph.nodes.retain(|n| n.id != "cab-test");
            graph.nodes.push(GraphNode {
                id: "cab-test".into(),
                resources: vec![original.clone()],
                ..Default::default()
            });
            s.resource_picker = Some(ResourcePickerState {
                node_id: "cab-test".into(),
                resource_type: "ir".into(),
                original_resource_id: original.resource_id.clone(),
                original_file_path: original.file_path.clone(),
                original_source: original.source.clone(),
                ..Default::default()
            });
            s.proto.set_node_resource(&mut s.client, "cab-test", "ir", "heard", 0);
            revert_picker(&mut s);
            let node = s.client.active_preset.as_ref().unwrap().graph.find_node("cab-test");
            assert_eq!(node.unwrap().resources[0], original);
        }
    }
}
