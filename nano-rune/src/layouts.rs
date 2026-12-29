//! Custom Effect Layout data model, library lookup and uniform scaling (matching
//! `core/ui/ts/layoutTypes.ts` and `layoutScaling.ts`). `layout_parse` reads it from JSON and
//! `layout_rules` decides which layout an effect shows.

use crate::i18n::tr;
use crate::model::{EffectTypeInfo, GraphNode};
use serde_json::Value;
use std::collections::HashMap;

pub use crate::layout_parse::parse_layout_library;
pub use crate::layout_rules::{LayoutPreferenceRule, parse_preference_rules, resolve_layout_for_node};

/// The canvas sizes the designer allows (`MIN/MAX_LAYOUT_*` in `layoutTypes.ts`).
pub const LAYOUT_WIDTH_RANGE: (f32, f32) = (200.0, 4096.0);
pub const LAYOUT_HEIGHT_RANGE: (f32, f32) = (150.0, 4096.0);

#[derive(Clone, Debug, Default)]
pub struct LayoutImageStrip {
    pub image_id: String,
    pub frames: usize,
    pub columns: usize,
    /// One frame's height over its width, so the control is drawn at the frame's shape.
    pub aspect: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutKnobImage {
    pub image_id: String,
    pub base_image_id: String,
    pub glare_image_id: String,
    pub strip: Option<LayoutImageStrip>,
    pub start_angle: f32,
    pub end_angle: f32,
    pub clip: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutToggleImage {
    pub on_image_id: String,
    pub off_image_id: String,
    pub strip: Option<LayoutImageStrip>,
    pub aspect: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutSwitchImage {
    pub toggle: LayoutToggleImage,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutSliderImage {
    pub track_image_id: String,
    pub thumb_image_id: String,
    pub strip: Option<LayoutImageStrip>,
}

/// The light a layout's knobs and toggles cast shadows from (`layoutShadows.ts`). There is no "on"
/// field: a layout that has the object has the shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutControlShadow {
    /// Where the light stands, in degrees clockwise from the top.
    pub angle: f32,
    /// How high it stands, 15 to 80 degrees; a low light casts a long shadow.
    pub elevation: f32,
    /// 0 (a hard edge) to 1.
    pub softness: f32,
    pub opacity: f32,
}

impl Default for LayoutControlShadow {
    fn default() -> Self {
        Self {
            angle: 315.0,
            elevation: 45.0,
            softness: 0.4,
            opacity: 0.5,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LayoutBackground {
    pub layer_index: i32,
    pub bg_type: String, // "color" | "gradient" | "image"
    pub value: String,
    pub opacity: f32,
    pub size: String, // "cover" | "contain" | "stretch" | "tile" | "custom"
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutControlStyle {
    pub label_position: String, // "top" | "bottom" | "left" | "right" | "none"
    pub hide_label: bool,
    pub label_color: String,
    pub show_value: bool,
    pub value_color: String,
    pub value_position: String,
    pub knob_style: String,
    pub knob_image_id: String,
    pub accent_color: String,
    pub label_font_size: Option<f32>,
    pub value_font_size: Option<f32>,
    pub knob_diameter: Option<f32>,
    pub slider_length: Option<f32>,
    pub toggle_width: Option<f32>,
    pub toggle_height: Option<f32>,
    pub knob_image: Option<LayoutKnobImage>,
    pub toggle_image: Option<LayoutToggleImage>,
    pub slider_image: Option<LayoutSliderImage>,
    /// False keeps this control out of the layout's shadows.
    pub cast_shadow: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutControl {
    pub param_key: String,
    pub binding_type: String, // "parameter" | "resource"
    pub control_type: String, // "knob" | "toggle" | "slider" | "dropdown"
    pub resource_type: String,
    pub resource_index: i32,
    pub exposed_resource_id: String,
    pub x: f32,
    pub y: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub style: LayoutControlStyle,
    pub label_override: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutTextLabel {
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
    pub weight: f32,
    pub color: String,
    pub align: String,
    pub font_family: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutOverlay {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub visibility_mode: String, // "always" | "enabled" | "bypassed"
    pub toggle_bypass_on_click: bool,
    pub background_color: String,
    pub background_opacity: f32,
    pub border_color: String,
    pub border_width: f32,
    pub border_radius: f32,
    pub image_id: String,
    pub image_fit: String, // "contain" | "cover" | "stretch"
}

#[derive(Clone, Debug)]
pub struct LayoutScaling {
    pub mode: String, // "fit-width" | "fit" | "fixed"
    pub min_scale: f32,
    pub max_scale: f32,
    pub align: String, // "center" | "start"
}

impl Default for LayoutScaling {
    fn default() -> Self {
        Self {
            mode: "fit-width".to_string(),
            min_scale: 0.0,
            max_scale: 1.0,
            align: "center".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EffectLayout {
    pub effect_type: String,
    pub layout_id: String,
    pub blend_id: String,
    pub name: String,
    pub author: String,
    pub width: f32,
    pub height: f32,
    pub backgrounds: Vec<LayoutBackground>,
    pub controls: Vec<LayoutControl>,
    pub overlays: Vec<LayoutOverlay>,
    pub text_labels: Vec<LayoutTextLabel>,
    pub use_default_controls: bool,
    pub default_controls_offset: (f32, f32),
    pub default_controls_scale: (f32, f32),
    pub default_controls_area: Option<(f32, f32)>,
    pub default_controls_main_only: bool,
    /// False draws the default controls without their group headings and boxes.
    pub default_controls_panels: bool,
    pub container_theme: String,
    pub control_label_color: String,
    pub control_value_color: String,
    pub control_label_font_size: Option<f32>,
    pub control_value_font_size: Option<f32>,
    pub control_label_max_width: Option<f32>,
    pub control_font_family: String,
    pub knob_image: Option<LayoutKnobImage>,
    pub switch_image: Option<LayoutSwitchImage>,
    pub control_shadow: Option<LayoutControlShadow>,
    pub scaling: LayoutScaling,
    pub thumbnail_data_url: String,
    pub raw_json: Value,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutLibraryEntry {
    pub layout_id: String,
    pub is_default: bool,
    pub is_factory: bool,
    pub file_path: String,
    pub layout: EffectLayout,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutLibrary {
    pub by_effect_type: HashMap<String, Vec<LayoutLibraryEntry>>,
    pub defaults: HashMap<String, String>,
}

/// The blend an amp blend node plays, or empty.
pub fn node_blend_id(node: &GraphNode) -> String {
    node.config
        .get("blendId")
        .or_else(|| node.config.get("blendDefinitionId"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Returns candidate lookup keys for a node (most specific first): `effectType::blendId`, `effectType`.
pub fn lookup_keys_for_node(node: &GraphNode) -> Vec<String> {
    let eff = node.node_type.to_lowercase();
    let blend = node_blend_id(node).to_lowercase();

    if !blend.is_empty() {
        vec![format!("{eff}::{blend}"), eff]
    } else {
        vec![eff]
    }
}

/// The key a rule for `node` is stored under, in the case the node carries it: the WebView
/// compares these exactly.
pub fn rule_key_for_node(node: &GraphNode) -> String {
    let blend = node_blend_id(node);

    if blend.is_empty() {
        node.node_type.clone()
    } else {
        format!("{}::{blend}", node.node_type)
    }
}

/// Lists all available layout entries for `node` across its lookup keys (deduped by `layout_id`).
pub fn available_layouts_for_node<'a>(lib: &'a LayoutLibrary, node: &GraphNode) -> Vec<&'a LayoutLibraryEntry> {
    let mut out: Vec<&'a LayoutLibraryEntry> = Vec::new();

    for key in lookup_keys_for_node(node) {
        if let Some(entries) = lib.by_effect_type.get(&key) {
            for e in entries {
                if !out.iter().any(|x| x.layout_id == e.layout_id) {
                    out.push(e);
                }
            }
        }
    }

    out
}

/// The start of a layout control's key that stands for a resource slot rather than a parameter.
pub const RESOURCE_KEY: &str = "__resource__:";

/// A model, IR or plugin slot a layout can place, by the key both UIs' designers give it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutResourceSlot {
    pub key: String,
    pub name: String,
    pub resource_type: String,
    pub index: i32,
    /// Empty for the effect's own slot, which has no id.
    pub exposed_id: String,
}

/// The slots of an effect that a layout can place: those it exposes by name, else its own one.
pub fn layout_resource_slots(info: &EffectTypeInfo) -> Vec<LayoutResourceSlot> {
    if !info.exposed_resources.is_empty() {
        return info
            .exposed_resources
            .iter()
            .map(|r| LayoutResourceSlot {
                key: format!("{RESOURCE_KEY}{}:{}", r.resource_id, r.resource_index),
                name: if r.display_name.is_empty() {
                    r.resource_id.clone()
                } else {
                    r.display_name.clone()
                },
                resource_type: r.resource_type.clone(),
                index: r.resource_index,
                exposed_id: r.resource_id.clone(),
            })
            .collect();
    }

    if !info.requires_resource || info.resource_type.is_empty() {
        return Vec::new();
    }

    vec![LayoutResourceSlot {
        key: format!("{RESOURCE_KEY}primary:0"),
        name: tr(match info.resource_type.as_str() {
            "nam" => "common.model",
            "ir" => "common.ir",
            _ => "common.resource",
        })
        .to_string(),
        resource_type: info.resource_type.clone(),
        ..Default::default()
    }]
}

/// How big a layout is drawn, and where it sits (`computeLayoutScale`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutScale {
    pub scale: f32,
    /// Narrower than the panel, and sitting in the middle of it.
    pub centred: bool,
    /// Wider than the panel at this scale (a minimum scale, or "fixed").
    pub overflows: bool,
}

/// The scale and placement for a layout, from its design size, the space it has and its `scaling`.
/// `avail_h` counts only in "fit" mode, and not at all when it is zero.
pub fn compute_layout_scale(
    design_w: f32,
    design_h: f32,
    avail_w: f32,
    avail_h: f32,
    scaling: &LayoutScaling,
) -> LayoutScale {
    let dw = design_w.max(1.0);
    let dh = design_h.max(1.0);
    let max_s = if scaling.max_scale > 0.0 {
        scaling.max_scale
    } else {
        1.0
    }
    .min(8.0);
    let min_s = scaling.min_scale.max(0.0).min(max_s);
    let mut raw = avail_w / dw;

    if scaling.mode == "fit" && avail_h > 0.0 {
        raw = raw.min(avail_h / dh);
    }

    let scale = if scaling.mode == "fixed" {
        1.0
    } else {
        raw.clamp(min_s, max_s)
    };
    let drawn_w = dw * scale;
    let overflows = drawn_w > avail_w + 0.5;
    let narrower = drawn_w < avail_w - 0.5;
    LayoutScale {
        scale,
        centred: !overflows && scaling.align != "start" && (scale == 1.0 || narrower),
        overflows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scaling(mode: &str, min: f32, max: f32, align: &str) -> LayoutScaling {
        LayoutScaling {
            mode: mode.into(),
            min_scale: min,
            max_scale: max,
            align: align.into(),
        }
    }

    #[test]
    fn a_layout_without_scaling_shrinks_to_the_panel_and_never_grows() {
        let none = LayoutScaling::default();
        let shrunk = compute_layout_scale(1000.0, 500.0, 500.0, 0.0, &none);
        assert_eq!((shrunk.scale, shrunk.centred, shrunk.overflows), (0.5, false, false));
        // No floor: a very narrow panel still shows all of it.
        assert_eq!(compute_layout_scale(1000.0, 500.0, 100.0, 0.0, &none).scale, 0.1);
        let native = compute_layout_scale(500.0, 300.0, 1200.0, 0.0, &none);
        assert_eq!((native.scale, native.centred), (1.0, true));
    }

    #[test]
    fn scaling_modes_limits_and_alignment_follow_the_web_view() {
        let grows = compute_layout_scale(500.0, 300.0, 800.0, 0.0, &scaling("fit-width", 0.0, 2.0, "center"));
        assert_eq!(grows.scale, 1.6);
        assert_eq!(
            compute_layout_scale(500.0, 300.0, 800.0, 300.0, &scaling("fit", 0.0, 2.0, "center")).scale,
            1.0
        );
        let fixed = compute_layout_scale(500.0, 300.0, 400.0, 0.0, &scaling("fixed", 0.0, 3.0, "center"));
        assert_eq!((fixed.scale, fixed.overflows, fixed.centred), (1.0, true, false));
        assert!(!compute_layout_scale(500.0, 300.0, 800.0, 0.0, &scaling("fit-width", 0.5, 1.0, "start")).centred);
        assert_eq!(
            compute_layout_scale(10.0, 10.0, 9000.0, 0.0, &scaling("fit-width", 0.0, 50.0, "center")).scale,
            8.0
        );
    }
}
