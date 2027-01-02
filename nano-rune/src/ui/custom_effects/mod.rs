mod amp_and_pitch;
mod analyzer;
mod gate_learn;
mod graphic_eq;
mod ir_align;
mod ir_cab;
mod ir_slot_list;
mod multiband_plot;
mod routing_and_plugins;
mod simple_cab;
mod spatial;
mod wasm_module;

use amp_and_pitch::*;
pub use amp_and_pitch::{BlendKnob, blend_knobs};
pub(crate) use amp_and_pitch::{design_summary, is_custom_side, is_pickup_design_param, pickup_design_params};
use analyzer::*;
pub use gate_learn::gate_learn_status;
use gate_learn::*;
use graphic_eq::*;
use ir_align::build_ir_alignment;
use ir_cab::*;
use multiband_plot::*;
use routing_and_plugins::*;
pub(crate) use simple_cab::build_simple_cab_tools;
use spatial::*;
use wasm_module::*;

use crate::app_state::{AppState, DropdownItem, IrListDrag};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model::*;
use crate::model_ext::*;
use crate::theme::{Theme, apply_control_box, argb, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::widgets::{
    ButtonLook, FloatChangeCb, dropdown, fill_circle, rotary_knob_art, rotary_knob_editable,
    rotary_knob_editable_drawn, skinned_button, toggle_switch, with_midi_learn,
};
use crate::ui_shared;
use rune::{
    Color, Cursor, Drag, El, LineCap, Path, Phase, Shape, SurfaceFit, Tx, canvas, col, el, row, spacer, text,
    text_input,
};
use serde_json::json;

/// What is special to an effect in its panel.
#[derive(Default)]
pub struct SpecialPanel {
    pub panel: Option<El>,
    /// It belongs in the card with the tabs and controls, not over it.
    pub in_card: bool,
    /// It has every control the effect has.
    pub replaces_params: bool,
}

/// The panel an effect has of its own (`core/ui/ts/signalPath/paramsPanel/`), if it has one.
pub fn build_custom_effect_section(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
) -> SpecialPanel {
    let above = |panel: El| SpecialPanel {
        panel: Some(panel),
        ..Default::default()
    };
    let in_card = |panel: El| SpecialPanel {
        in_card: true,
        ..above(panel)
    };
    let whole = |panel: El| SpecialPanel {
        replaces_params: true,
        ..above(panel)
    };

    match node.effect_kind() {
        EffectKind::IrCab => in_card(build_ir_cab_panel(s, node, info, theme)),
        EffectKind::GraphicEq => whole(build_graphic_eq_rack(s, node, info, theme)),
        EffectKind::DynamicsGate => above(build_gate_learn_panel(s, node, info, theme, false)),
        EffectKind::MultibandGate => above(build_gate_learn_panel(s, node, info, theme, true)),
        EffectKind::MultibandComp => above(build_multiband_plot(s, node, info, theme, false)),
        EffectKind::MultibandDist => above(build_multiband_plot(s, node, info, theme, true)),
        EffectKind::InputAnalyzer => whole(build_signal_analyzer_panel(s, node, theme)),
        EffectKind::Spatial3d => above(build_spatial_3d_panel(s, node, theme)),
        EffectKind::Mixer => above(build_mixer_inputs_panel(s, node, theme)),
        EffectKind::PluginHost => above(build_hosted_plugin_panel(s, node, theme)),
        EffectKind::NamBlend => in_card(build_nam_blend_panel(s, node, theme)),
        EffectKind::WasmHost => SpecialPanel {
            panel: build_wasm_effect_panel(s, node, theme),
            ..Default::default()
        },
        _ if info.name.to_lowercase().contains("graphic eq") => whole(build_graphic_eq_rack(s, node, info, theme)),
        _ => SpecialPanel::default(),
    }
}

/// The note a cabinet has when a full-rig capture already has one in its signal path.
pub fn full_rig_note(s: &AppState, node: &GraphNode, theme: &Theme) -> Option<El> {
    let [fill, line, ink] = if theme.is_light() {
        [0xE6FFF7E8, 0x57B45309, 0xFF463015]
    } else {
        [0xB8261C0F, 0x6BF59E0B, 0xEBFFF5E6]
    }
    .map(argb);
    (node.effect_kind() == EffectKind::IrCab && has_full_rig_nam_in_path(s, node)).then(|| {
        row()
            .w_full()
            .px(10.0)
            .py(8.0)
            .radius(theme.corner(12.0))
            .fill(fill)
            .border(1.0, line)
            .child(
                text(tr("effects.signalChainAlreadyIncludesA"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(ink)
                    .wrap(),
            )
    })
}

/// What comes under the tabs and controls, whichever tab is open.
pub fn build_after_params(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    own_controls: bool,
    theme: &Theme,
) -> Vec<El> {
    match node.effect_kind() {
        EffectKind::IrCab => build_ir_alignment(s, node, own_controls, theme).into_iter().collect(),
        EffectKind::PickupMatch => build_pickup_design(s, node, info, theme),
        _ => Vec::new(),
    }
}
