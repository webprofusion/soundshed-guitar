mod amp_and_pitch;
mod analysis_and_spatial;
mod dynamics_and_mb;
mod graphic_eq;
mod ir_cab;
mod ir_cab_post;
mod pitch_and_custom;
mod routing_and_plugins;

use amp_and_pitch::*;
pub use amp_and_pitch::{BlendKnob, blend_knobs};
use analysis_and_spatial::*;
use dynamics_and_mb::*;
use graphic_eq::*;
use ir_cab::*;
pub use ir_cab_post::build_ir_cab_post_params;
use pitch_and_custom::*;
use routing_and_plugins::*;

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model::*;
use crate::model_ext::*;
use crate::theme::{Theme, apply_control_box, mix, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::widgets::{
    ButtonLook, FloatChangeCb, fill_circle, icon_el, param_knob, rotary_knob_editable, rotary_knob_editable_drawn,
    skinned_button, toggle_switch, with_midi_learn,
};
use crate::ui_shared;
use rune::{
    Color, Cursor, Drag, El, LineCap, Path, Phase, Shape, SurfaceFit, Tx, canvas, col, el, row, spacer, text,
    text_input,
};
use serde_json::json;

/// Returns a custom effect body/panel for specialized effects (matching `core/ui/ts/signalPath/paramsPanel/`).
/// Returns `(Option<top_custom_panel>, bool_replace_standard_params)`. `in_layout` is for a panel
/// beside a custom layout, which has the blend's knobs.
pub fn build_custom_effect_section(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    in_layout: bool,
    theme: &Theme,
) -> (Option<El>, bool) {
    match node.effect_kind() {
        EffectKind::IrCab => (Some(build_ir_cab_panel(s, node, info, theme)), false),
        EffectKind::GraphicEq => (Some(build_graphic_eq_rack(s, node, info, theme)), true),
        EffectKind::SimpleCab => (Some(build_simple_cab_actions(s, node, theme)), false),
        EffectKind::DynamicsGate => (Some(build_gate_learn_panel(s, node, theme, false)), false),
        EffectKind::MultibandGate => (Some(build_gate_learn_panel(s, node, theme, true)), false),
        EffectKind::MultibandComp => (Some(build_multiband_plot(s, node, theme, false)), false),
        EffectKind::MultibandDist => (Some(build_multiband_plot(s, node, theme, true)), false),
        EffectKind::InputAnalyzer => (Some(build_signal_analyzer_panel(s, node, theme)), true),
        EffectKind::Spatial3d => (Some(build_spatial_3d_panel(s, node, theme)), false),
        EffectKind::Mixer => (Some(build_mixer_inputs_panel(s, node, theme)), false),
        EffectKind::PluginHost => (Some(build_hosted_plugin_panel(s, node, theme)), false),
        EffectKind::NamBlend => (Some(build_nam_blend_panel(s, node, !in_layout, theme)), false),
        EffectKind::PickupMatch => (Some(build_pickup_match_panel(s, node, info, theme)), false),
        EffectKind::PitchShift => (Some(build_pitch_shift_range_panel(s, node, theme)), false),
        EffectKind::WasmHost => (Some(build_wasm_effect_panel(s, node, theme)), false),
        _ if info.name.to_lowercase().contains("graphic eq") => {
            (Some(build_graphic_eq_rack(s, node, info, theme)), true)
        }
        _ if node.node_type.starts_with("composite:") => (Some(build_composite_effect_banner(s, node, theme)), false),
        _ => (None, false),
    }
}

// ── 1. IR Cabinet A/B + Dual-IR Alignment (`irAbPanel.ts`, `irAlignmentPanel.ts`) ──
