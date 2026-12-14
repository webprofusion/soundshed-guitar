//! Custom GPU/canvas island registry (<Custom island="..." />) for compiled SSUI templates.

use super::UiViewModel;
use crate::app_state::AppState;
use crate::custom::{
    chain_canvas, effect_visuals, fretboard, layout_view, plots, tuner_dial,
    widgets::{build_dropdown_overlay, icon_el},
};
use crate::model_ext::GUID_MULTIBAND_DIST;
use crate::theme::{THEMES, Theme, apply_control_box, argb, backdrop_layers, set_alpha};
use crate::ui::generated::tokens as tok;
use rune::{Cursor, El, LineCap, Shape, SurfaceFit, canvas, col, el, row, text};

pub fn render_island(
    s: &AppState,
    _vm: &UiViewModel,
    theme: &Theme,
    island: &str,
    arg: Option<&str>,
) -> El {
    match island {
        "chain_dag" => chain_canvas::build_chain_rows(s, theme),
        "global_eq_plot" => plots::build_global_eq_plot(s, theme),
        "effect_plot" => {
            if let Some(node) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&s.selected_node_id)) {
                if let Some(info) = s.client.find_effect_type(&node.node_type) {
                    return plots::build_effect_visualisation(s, node, info, theme).unwrap_or_else(el);
                }
            }
            el()
        }
        "geq_rack" => {
            if let Some(node) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&s.selected_node_id)) {
                if let Some(info) = s.client.find_effect_type(&node.node_type) {
                    return effect_visuals::build_graphic_eq_rack(s, node, info, theme);
                }
            }
            el()
        }
        "multiband_plot" => {
            if let Some(node) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&s.selected_node_id)) {
                let is_dist = node.node_type.eq_ignore_ascii_case(GUID_MULTIBAND_DIST);
                return effect_visuals::build_multiband_plot(s, node, theme, is_dist);
            }
            el()
        }
        "analyzer_spectrum" => effect_visuals::build_analyzer_spectrogram_and_bark(s, theme),
        "spatial_radar" => {
            if let Some(node) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&s.selected_node_id)) {
                return effect_visuals::build_spatial_3d_radar(s, node, theme);
            }
            el()
        }
        "fretboard" => fretboard::build_fretboard(s, theme),
        "chord_box" => fretboard::build_chord_box(s, theme),
        "chord_wheel" => fretboard::build_chord_wheel(s, theme),
        "practice_waveform" => fretboard::build_practice_waveform(s, theme),
        "tuner_dial" => tuner_dial::build_tuner_pitch_track(s, theme),
        "looper_waveform" => {
            let peaks = arg
                .and_then(|id| s.client.ext.looper.layers.iter().find(|l| l.id == id))
                .map(|l| l.peaks.as_slice())
                .unwrap_or(&[]);
            let prog = if s.client.ext.looper.length_sec > 0.0 {
                (s.client.ext.looper.position_sec / s.client.ext.looper.length_sec).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            tuner_dial::build_looper_waveform_strip(peaks, prog, true, theme)
        }
        "dropdown_overlay" => build_dropdown_overlay(s, theme),
        "theme_thumbnail" => {
            let tid = arg.unwrap_or("dark");
            let bg_col = THEMES
                .iter()
                .find(|t| t.id == tid)
                .map(|t| argb(t.tokens.bg_primary))
                .unwrap_or_else(|| theme.bg());
            let rel = format!("images/themes/thumbnails/{tid}.jpg");
            let mut preview = el().w(122.0).h(58.0).fill(bg_col);
            if let Some(px) = s.assets.image_sized(&rel, 144.0, 1.5) {
                preview = preview.pixels_fit(&px, SurfaceFit::Fill);
            }
            preview
        }
        "preset_pill" => build_skinned_preset_pill(s, theme, if arg == Some("compact") { 30.0 } else { 34.0 }),
        "dsp_load_plot" => build_dsp_load_plot(s, theme),
        "effect_layout_canvas" => {
            if let Some(node) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&s.selected_node_id)) {
                let info = s.client.find_effect_type(&node.node_type);
                let rules = crate::layouts::parse_preference_rules(
                    s.client.ext.app_settings.get("ui.effectLayoutPreferences"),
                );
                let disp = s.client.node_display_name(node);
                if let (Some(info_ref), Some(entry)) = (
                    info,
                    crate::layouts::resolve_layout_for_node(
                        &s.client.ext.layout_library,
                        &rules,
                        node,
                        info,
                        &disp,
                        &s.client.active_preset_id,
                    ),
                ) {
                    return layout_view::build_custom_layout_view(
                        s,
                        node,
                        info_ref,
                        &entry.layout,
                        (s.viewport[0] - 48.0).max(360.0),
                        theme,
                        None,
                    );
                }
            }
            el()
        }
        _ => el(),
    }
}


/// Custom-skinned Preset LCD/Pill display (matches Studio 2003 backlit LCD & Studio 1973 badge).
fn build_skinned_preset_pill(s: &AppState, theme: &Theme, h: f32) -> El {
    let name = s
        .client
        .active_preset
        .as_ref()
        .map(|p| p.name.as_str())
        .unwrap_or("Untitled Preset");
    let dirty = s.client.active_preset_dirty;
    let is_fav = s.client.favorite_preset_ids.contains(&s.client.active_preset_id);
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory");

    let disp = &theme.skin.preset_display;
    let mut pill = row()
        .key("ctrl/preset-pill")
        .role("button")
        .label(format!("Active preset: {name}"))
        .has_popup(rune::HasPopup::Dialog)
        .expanded(s.preset_chooser_open)
        .focusable(true)
        .h(h)
        .min_w(160.0)
        .grow(1.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.preset_chooser_open;
            s.close_all_popovers();
            s.preset_chooser_open = open;
        });

    if disp.face.drawn {
        let r = disp.face.box_.radius.min(h * 0.5);
        pill = apply_control_box(pill, &disp.face.box_, Some(r));
        for layer in backdrop_layers(&theme.skin.backdrops.preset_display, r, |rel| s.assets.image(rel)) {
            pill = pill.child(layer);
        }
    } else {
        pill = pill
            .radius(tok::RADIUS_CARD)
            .fill(theme.input())
            .border(tok::BORDER_HAIRLINE, if dirty { theme.preset_unsaved_border() } else { theme.border() })
            .hover_border(theme.accent());
    }

    let ink = if disp.face.drawn && (disp.text.colour >> 24) != 0 {
        argb(disp.text.colour)
    } else {
        theme.text()
    };

    if dirty {
        pill = pill.child(
            el().size(tok::SPACE_SM, tok::SPACE_SM)
                .radius(tok::SPACE_SM * 0.5)
                .fill(theme.preset_unsaved_ink()),
        );
    }
    pill = pill.child(
        text(name)
            .font(if disp.face.drawn {
                theme.control_text_style(&disp.text)
            } else {
                theme.ui_font(tok::FONT_MD, tok::WEIGHT_SEMIBOLD)
            })
            .color(ink)
            .truncate()
            .grow(1.0)
            .min_w(0.0),
    );
    if is_factory {
        pill = pill.child(
            el().px(tok::SPACE_SM)
                .py(1.0)
                .radius(tok::RADIUS_XS)
                .fill(set_alpha(theme.text(), 0.08))
                .child(text("FACTORY").font(theme.ui_font(tok::FONT_XXS, tok::WEIGHT_BOLD)).color(theme.text_muted())),
        );
    }
    let pid = s.client.active_preset_id.clone();
    pill = pill
        .child(
            el().key("ctrl/preset-fav")
                .role("button")
                .label("Toggle favourite preset")
                .checked(is_fav)
                .size(tok::BTN_SQ_XS, tok::BTN_SQ_XS)
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if !pid.is_empty() {
                        let next_fav = !s.client.favorite_preset_ids.contains(&pid);
                        s.proto.set_preset_favorite(&mut s.client, &pid, next_fav);
                    }
                })
                .child(icon_el(
                    &s.assets,
                    if is_fav { "ui-heart-filled" } else { "ui-heart" },
                    tok::ICON_SM,
                    if is_fav { theme.preset_favorite() } else { theme.text_muted() },
                )),
        )
        .child(icon_el(&s.assets, "ui-chevron-down", tok::ICON_XXS, theme.text_muted()));

    pill
}

/// Live DSP CPU load history chart (Settings -> DSP Performance).
fn build_dsp_load_plot(s: &AppState, theme: &Theme) -> El {
    let w = 640.0_f32;
    let h = 110.0_f32;
    let mut sh = Shape::new().view_box(w, h);
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = h * frac;
        sh = sh.line([0.0, y], [w, y], 1.0, LineCap::Butt, theme.plot_grid());
    }
    let hist = &s.client.ext.dsp_perf.load_history;
    if hist.len() >= 2 {
        let mut p = rune::Path::new();
        let n = hist.len();
        for (i, &pct) in hist.iter().enumerate() {
            let x = (i as f32 / (n - 1) as f32) * w;
            let y = h * (1.0 - (pct / 100.0).clamp(0.0, 1.0));
            p = if i == 0 { p.move_to([x, y]) } else { p.line_to([x, y]) };
        }
        sh = sh.stroke_path(&p, 2.0, LineCap::Round, theme.accent());
    }
    col()
        .role("img")
        .label(format!("DSP CPU load history ({:.1}%)", s.client.ext.dsp_perf.dsp_load_percent))
        .w_full()
        .h(h)
        .radius(tok::RADIUS_LG)
        .fill(theme.input())
        .border(tok::BORDER_HAIRLINE, theme.border())
        .child(canvas(sh).w_full().h(h))
}