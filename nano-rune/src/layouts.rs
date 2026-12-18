//! Custom Effect Layout data model, JSON parser, preference resolver, and uniform scaling
//! (matching `core/ui/ts/layoutTypes.ts`, `layoutPreferences.ts`, and `layoutScaling.ts`).

#![allow(dead_code)]

use crate::i18n::tr;
use crate::model::{EffectTypeInfo, GraphNode};
use serde_json::{Value, json};
use std::collections::HashMap;

pub const STANDARD_LAYOUT_ID: &str = "__standard__";

#[derive(Clone, Debug, Default)]
pub struct LayoutImageStrip {
    pub image_id: String,
    pub frames: usize,
    pub columns: usize,
    pub orientation: String, // "vertical" | "horizontal"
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
    pub orientation: String, // "horizontal" | "vertical"
    pub strip: Option<LayoutImageStrip>,
}

#[derive(Clone, Debug)]
pub struct LayoutControlShadow {
    pub enabled: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub color: String,
    pub opacity: f32,
}

impl Default for LayoutControlShadow {
    fn default() -> Self {
        Self {
            enabled: false,
            offset_x: 0.0,
            offset_y: 4.0,
            blur: 8.0,
            color: "#000000".to_string(),
            opacity: 0.45,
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
    pub cast_shadow: Option<bool>,
    pub control_shadow: Option<LayoutControlShadow>,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutControl {
    pub param_key: String,
    pub binding_type: String, // "parameter" | "resource"
    pub control_type: String, // "knob" | "toggle" | "slider" | "dropdown"
    pub resource_type: String,
    pub resource_index: i32,
    pub x: f32,
    pub y: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub style: LayoutControlStyle,
    pub label_override: String,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutTextLabel {
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
    pub bold: bool,
    pub color: String,
    pub align: String,
}

#[derive(Clone, Debug, Default)]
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
    pub align: String, // "center" | "left"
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
    pub fit_default_controls: bool,
    pub container_theme: String,
    pub control_label_color: String,
    pub control_value_color: String,
    pub control_label_font_size: Option<f32>,
    pub control_value_font_size: Option<f32>,
    pub knob_image: Option<LayoutKnobImage>,
    pub switch_image: Option<LayoutSwitchImage>,
    pub slider_image: Option<LayoutSliderImage>,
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

#[derive(Clone, Debug, Default)]
pub struct LayoutPreferenceRule {
    pub id: String,
    pub lookup_key: String,
    pub scope: String, // "effectType" | "keyword" | "preset"
    pub layout_id: String,
    pub keyword: String,
    pub preset_id: String,
    pub preset_name: String,
    pub created_at: i64,
}

impl LayoutPreferenceRule {
    pub fn to_json(&self) -> Value {
        let mut obj = serde_json::Map::new();
        obj.insert("id".into(), json!(self.id));
        obj.insert("lookupKey".into(), json!(self.lookup_key));
        obj.insert("scope".into(), json!(self.scope));
        obj.insert("layoutId".into(), json!(self.layout_id));

        if !self.keyword.is_empty() {
            obj.insert("keyword".into(), json!(self.keyword));
        }

        if !self.preset_id.is_empty() {
            obj.insert("presetId".into(), json!(self.preset_id));
        }

        if !self.preset_name.is_empty() {
            obj.insert("presetName".into(), json!(self.preset_name));
        }

        if self.created_at > 0 {
            obj.insert("createdAt".into(), json!(self.created_at));
        }

        Value::Object(obj)
    }
}

pub fn parse_preference_rules(val: Option<&Value>) -> Vec<LayoutPreferenceRule> {
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let lookup_key = item.get("lookupKey").and_then(|v| v.as_str())?.to_string();
            let scope = item.get("scope").and_then(|v| v.as_str())?.to_string();
            let layout_id = item.get("layoutId").and_then(|v| v.as_str())?.to_string();
            Some(LayoutPreferenceRule {
                id: item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                lookup_key,
                scope,
                layout_id,
                keyword: item.get("keyword").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                preset_id: item.get("presetId").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                preset_name: item
                    .get("presetName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                created_at: item.get("createdAt").and_then(|v| v.as_i64()).unwrap_or(0),
            })
        })
        .collect()
}

fn parse_strip(v: &Value) -> Option<LayoutImageStrip> {
    let image_id = v.get("imageId").and_then(|x| x.as_str()).unwrap_or("").to_string();

    if image_id.is_empty() {
        return None;
    }

    let frames = v.get("frames").and_then(|x| x.as_u64()).unwrap_or(1).max(1) as usize;
    let columns = v.get("columns").and_then(|x| x.as_u64()).unwrap_or(1).max(1) as usize;
    let orientation = v
        .get("orientation")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if columns >= frames && frames > 1 {
                "horizontal".to_string()
            } else {
                "vertical".to_string()
            }
        });
    Some(LayoutImageStrip {
        image_id,
        frames,
        columns,
        orientation,
    })
}

fn parse_knob_image(v: &Value) -> Option<LayoutKnobImage> {
    let image_id = v.get("imageId").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mode = v.get("mode").and_then(|x| x.as_str()).unwrap_or("");
    let strip = v.get("strip").and_then(parse_strip).or_else(|| {
        if mode.eq_ignore_ascii_case("filmstrip") && !image_id.is_empty() {
            let frames = v.get("frames").and_then(|x| x.as_u64()).unwrap_or(1).max(1) as usize;
            let columns = v.get("columns").and_then(|x| x.as_u64()).unwrap_or(1).max(1) as usize;
            let orientation = if columns >= frames && frames > 1 {
                "horizontal".to_string()
            } else {
                "vertical".to_string()
            };
            Some(LayoutImageStrip {
                image_id: image_id.clone(),
                frames,
                columns,
                orientation,
            })
        } else {
            None
        }
    });

    if image_id.is_empty() && strip.is_none() {
        return None;
    }

    let start_angle = v
        .get("minAngle")
        .or_else(|| v.get("startAngle"))
        .and_then(|x| x.as_f64())
        .unwrap_or(-135.0) as f32;
    let end_angle = v
        .get("maxAngle")
        .or_else(|| v.get("endAngle"))
        .and_then(|x| x.as_f64())
        .unwrap_or(135.0) as f32;
    Some(LayoutKnobImage {
        image_id,
        base_image_id: v.get("baseImageId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        glare_image_id: v.get("glareImageId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        strip,
        start_angle,
        end_angle,
        clip: v.get("clip").and_then(|x| x.as_bool()).unwrap_or(false),
    })
}

fn parse_toggle_image(v: &Value) -> Option<LayoutToggleImage> {
    let on_id = v.get("onImageId").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let off_id = v.get("offImageId").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let strip = v.get("strip").and_then(parse_strip);

    if on_id.is_empty() && off_id.is_empty() && strip.is_none() {
        return None;
    }

    Some(LayoutToggleImage {
        on_image_id: on_id,
        off_image_id: off_id,
        strip,
        aspect: v.get("aspect").and_then(|x| x.as_f64()).map(|f| f as f32),
    })
}

fn parse_slider_image(v: &Value) -> Option<LayoutSliderImage> {
    let track_id = v
        .get("trackImageId")
        .or_else(|| v.get("imageId"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let thumb_id = v
        .get("thumbImageId")
        .or_else(|| v.get("handleImageId"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mode = v.get("mode").and_then(|x| x.as_str()).unwrap_or("");
    let strip = v.get("strip").and_then(parse_strip).or_else(|| {
        if mode.eq_ignore_ascii_case("filmstrip") && !track_id.is_empty() {
            let frames = v.get("frames").and_then(|x| x.as_u64()).unwrap_or(1).max(1) as usize;
            let columns = v.get("columns").and_then(|x| x.as_u64()).unwrap_or(1).max(1) as usize;
            let orientation = if columns >= frames && frames > 1 {
                "horizontal".to_string()
            } else {
                "vertical".to_string()
            };
            Some(LayoutImageStrip {
                image_id: track_id.clone(),
                frames,
                columns,
                orientation,
            })
        } else {
            None
        }
    });

    if track_id.is_empty() && thumb_id.is_empty() && strip.is_none() {
        return None;
    }

    let orientation = v
        .get("orientation")
        .and_then(|x| x.as_str())
        .unwrap_or("horizontal")
        .to_string();
    Some(LayoutSliderImage {
        track_image_id: track_id,
        thumb_image_id: thumb_id,
        orientation,
        strip,
    })
}

fn parse_control_shadow(v: &Value) -> Option<LayoutControlShadow> {
    if let Some(b) = v.as_bool() {
        return Some(LayoutControlShadow {
            enabled: b,
            ..Default::default()
        });
    }

    let obj = v.as_object()?;
    let enabled = obj.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
    Some(LayoutControlShadow {
        enabled,
        offset_x: obj
            .get("offsetX")
            .or_else(|| obj.get("x"))
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0) as f32,
        offset_y: obj
            .get("offsetY")
            .or_else(|| obj.get("y"))
            .and_then(|x| x.as_f64())
            .unwrap_or(4.0) as f32,
        blur: obj
            .get("blur")
            .or_else(|| obj.get("radius"))
            .and_then(|x| x.as_f64())
            .unwrap_or(8.0) as f32,
        color: obj
            .get("color")
            .and_then(|x| x.as_str())
            .unwrap_or("#000000")
            .to_string(),
        opacity: obj.get("opacity").and_then(|x| x.as_f64()).unwrap_or(0.45) as f32,
    })
}

pub fn parse_layout_library(val: &Value) -> LayoutLibrary {
    let mut lib = LayoutLibrary::default();

    if let Some(defs) = val.get("defaults").and_then(|v| v.as_object()) {
        for (k, v) in defs {
            if let Some(s) = v.as_str() {
                lib.defaults.insert(k.to_lowercase(), s.to_string());
            }
        }
    }

    if let Some(by_eff) = val.get("byEffectType").and_then(|v| v.as_object()) {
        for (lookup_key, arr_val) in by_eff {
            let Some(arr) = arr_val.as_array() else { continue };
            let mut entries = Vec::new();

            for item in arr {
                let Some(lv) = item.get("layout").filter(|x| x.is_object()) else {
                    continue;
                };
                let layout_id = item
                    .get("layoutId")
                    .or_else(|| lv.get("layoutId"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let dims = lv.get("dimensions");
                let width = dims
                    .and_then(|d| d.get("width"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(600.0)
                    .max(120.0) as f32;
                let height = dims
                    .and_then(|d| d.get("height"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(360.0)
                    .max(80.0) as f32;

                let mut backgrounds = Vec::new();

                if let Some(bgs) = lv.get("backgrounds").and_then(|x| x.as_array()) {
                    for b in bgs {
                        backgrounds.push(LayoutBackground {
                            layer_index: b.get("layerIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                            bg_type: b.get("type").and_then(|x| x.as_str()).unwrap_or("color").to_string(),
                            value: b.get("value").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            opacity: b.get("opacity").and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                            size: b.get("size").and_then(|x| x.as_str()).unwrap_or("cover").to_string(),
                            scale: b.get("scale").and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                            offset_x: b.get("offsetX").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                            offset_y: b.get("offsetY").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                        });
                    }
                }

                backgrounds.sort_by_key(|b| b.layer_index);

                let mut controls = Vec::new();

                if let Some(ctrls) = lv.get("controls").and_then(|x| x.as_array()) {
                    for c in ctrls {
                        let st = c.get("style");
                        let style = LayoutControlStyle {
                            label_position: st
                                .and_then(|s| s.get("labelPosition"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("bottom")
                                .to_string(),
                            hide_label: st
                                .and_then(|s| s.get("hideLabel"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false),
                            label_color: st
                                .and_then(|s| s.get("labelColor"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            show_value: st
                                .and_then(|s| s.get("showValue"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(true),
                            value_color: st
                                .and_then(|s| s.get("valueColor"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            value_position: st
                                .and_then(|s| s.get("valuePosition"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("bottom")
                                .to_string(),
                            knob_style: st
                                .and_then(|s| s.get("knobStyle"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("default")
                                .to_string(),
                            knob_image_id: st
                                .and_then(|s| s.get("knobImageId"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            accent_color: st
                                .and_then(|s| s.get("accentColor"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            label_font_size: st
                                .and_then(|s| s.get("labelFontSize"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            value_font_size: st
                                .and_then(|s| s.get("valueFontSize"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            knob_diameter: st
                                .and_then(|s| s.get("knobDiameter"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            slider_length: st
                                .and_then(|s| s.get("sliderLength"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            toggle_width: st
                                .and_then(|s| s.get("toggleWidth"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            toggle_height: st
                                .and_then(|s| s.get("toggleHeight"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            knob_image: st.and_then(|s| s.get("knobImage")).and_then(parse_knob_image),
                            toggle_image: st.and_then(|s| s.get("toggleImage")).and_then(parse_toggle_image),
                            slider_image: st.and_then(|s| s.get("sliderImage")).and_then(parse_slider_image),
                            cast_shadow: st.and_then(|s| s.get("castShadow")).and_then(|x| x.as_bool()),
                            control_shadow: st.and_then(|s| s.get("controlShadow")).and_then(parse_control_shadow),
                        };
                        controls.push(LayoutControl {
                            param_key: c.get("paramKey").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            binding_type: c
                                .get("bindingType")
                                .and_then(|x| x.as_str())
                                .unwrap_or("parameter")
                                .to_string(),
                            control_type: c.get("type").and_then(|x| x.as_str()).unwrap_or("knob").to_string(),
                            resource_type: c.get("resourceType").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            resource_index: c.get("resourceIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                            x: c.get("position")
                                .and_then(|p| p.get("x"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            y: c.get("position")
                                .and_then(|p| p.get("y"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            width: c
                                .get("size")
                                .and_then(|s| s.get("width"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            height: c
                                .get("size")
                                .and_then(|s| s.get("height"))
                                .and_then(|x| x.as_f64())
                                .map(|f| f as f32),
                            style,
                            label_override: c
                                .get("labelOverride")
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                        });
                    }
                }

                let mut overlays = Vec::new();

                if let Some(ovs) = lv.get("overlays").and_then(|x| x.as_array()) {
                    for o in ovs {
                        let st = o.get("style");
                        overlays.push(LayoutOverlay {
                            id: o.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            x: o.get("position")
                                .and_then(|p| p.get("x"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            y: o.get("position")
                                .and_then(|p| p.get("y"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            width: o
                                .get("size")
                                .and_then(|s| s.get("width"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(40.0) as f32,
                            height: o
                                .get("size")
                                .and_then(|s| s.get("height"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(40.0) as f32,
                            visibility_mode: st
                                .and_then(|s| s.get("visibilityMode"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("always")
                                .to_string(),
                            toggle_bypass_on_click: st
                                .and_then(|s| s.get("toggleBypassOnClick"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false),
                            background_color: st
                                .and_then(|s| s.get("backgroundColor"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            background_opacity: st
                                .and_then(|s| s.get("backgroundOpacity"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.25) as f32,
                            border_color: st
                                .and_then(|s| s.get("borderColor"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            border_width: st
                                .and_then(|s| s.get("borderWidth"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            border_radius: st
                                .and_then(|s| s.get("borderRadius"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            image_id: st
                                .and_then(|s| s.get("imageId"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            image_fit: st
                                .and_then(|s| s.get("imageFit"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("contain")
                                .to_string(),
                        });
                    }
                }

                let mut text_labels = Vec::new();

                if let Some(lbls) = lv.get("textLabels").and_then(|x| x.as_array()) {
                    for tl in lbls {
                        text_labels.push(LayoutTextLabel {
                            id: tl.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            text: tl.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            x: tl
                                .get("position")
                                .and_then(|p| p.get("x"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            y: tl
                                .get("position")
                                .and_then(|p| p.get("y"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0) as f32,
                            font_size: tl.get("fontSize").and_then(|x| x.as_f64()).unwrap_or(14.0) as f32,
                            bold: tl.get("fontWeight").and_then(|x| x.as_str()) == Some("bold"),
                            color: tl
                                .get("color")
                                .and_then(|x| x.as_str())
                                .unwrap_or("#ffffff")
                                .to_string(),
                            align: tl
                                .get("textAlign")
                                .and_then(|x| x.as_str())
                                .unwrap_or("left")
                                .to_string(),
                        });
                    }
                }

                let dc_off = lv.get("defaultControlsOffset");
                let dc_scale = lv.get("defaultControlsScale");
                let dc_area = lv.get("defaultControlsArea").and_then(|a| {
                    let w = a.get("width").and_then(|x| x.as_f64())? as f32;
                    let h = a.get("height").and_then(|x| x.as_f64())? as f32;
                    Some((w, h))
                });
                let scaling = if let Some(sc) = lv.get("scaling") {
                    LayoutScaling {
                        mode: sc
                            .get("mode")
                            .and_then(|x| x.as_str())
                            .unwrap_or("fit-width")
                            .to_string(),
                        min_scale: sc.get("minScale").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                        max_scale: sc.get("maxScale").and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                        align: sc.get("align").and_then(|x| x.as_str()).unwrap_or("center").to_string(),
                    }
                } else {
                    LayoutScaling::default()
                };
                let switch_image = lv.get("switchImage").and_then(|sw| {
                    let toggle = parse_toggle_image(sw)?;
                    Some(LayoutSwitchImage {
                        toggle,
                        width: sw.get("width").and_then(|x| x.as_f64()).map(|f| f as f32),
                        height: sw.get("height").and_then(|x| x.as_f64()).map(|f| f as f32),
                    })
                });

                let layout = EffectLayout {
                    effect_type: lv.get("effectType").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    layout_id: layout_id.clone(),
                    blend_id: lv.get("blendId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    name: lv
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.customLayout"))
                        .to_string(),
                    author: lv.get("author").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    width,
                    height,
                    backgrounds,
                    controls,
                    overlays,
                    text_labels,
                    use_default_controls: lv.get("useDefaultControls").and_then(|x| x.as_bool()).unwrap_or(false),
                    default_controls_offset: (
                        dc_off.and_then(|o| o.get("x")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                        dc_off.and_then(|o| o.get("y")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                    ),
                    default_controls_scale: (
                        dc_scale
                            .and_then(|o| o.get("x"))
                            .and_then(|x| x.as_f64())
                            .unwrap_or(1.0) as f32,
                        dc_scale
                            .and_then(|o| o.get("y"))
                            .and_then(|x| x.as_f64())
                            .unwrap_or(1.0) as f32,
                    ),
                    default_controls_area: dc_area,
                    default_controls_main_only: lv
                        .get("defaultControlsMainOnly")
                        .and_then(|x| x.as_bool())
                        .unwrap_or(false),
                    fit_default_controls: lv.get("fitDefaultControls").and_then(|x| x.as_bool()).unwrap_or(false),
                    container_theme: lv
                        .get("containerTheme")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    control_label_color: lv
                        .get("controlLabelColor")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    control_value_color: lv
                        .get("controlValueColor")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    control_label_font_size: lv
                        .get("controlLabelFontSize")
                        .and_then(|x| x.as_f64())
                        .map(|f| f as f32),
                    control_value_font_size: lv
                        .get("controlValueFontSize")
                        .and_then(|x| x.as_f64())
                        .map(|f| f as f32),
                    knob_image: lv.get("knobImage").and_then(parse_knob_image),
                    switch_image,
                    slider_image: lv.get("sliderImage").and_then(parse_slider_image),
                    control_shadow: lv.get("controlShadow").and_then(parse_control_shadow),
                    scaling,
                    thumbnail_data_url: lv
                        .get("thumbnailDataUrl")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    raw_json: lv.clone(),
                };

                entries.push(LayoutLibraryEntry {
                    layout_id,
                    is_default: item.get("isDefault").and_then(|x| x.as_bool()).unwrap_or(false),
                    is_factory: item.get("isFactory").and_then(|x| x.as_bool()).unwrap_or(false),
                    file_path: item.get("filePath").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    layout,
                });
            }

            if !entries.is_empty() {
                lib.by_effect_type.insert(lookup_key.to_lowercase(), entries);
            }
        }
    }

    lib
}

/// Returns candidate lookup keys for a node (most specific first): `effectType::blendId`, `effectType`.
pub fn lookup_keys_for_node(node: &GraphNode) -> Vec<String> {
    let eff = node.node_type.to_lowercase();
    let blend = node
        .config
        .get("blendId")
        .or_else(|| node.config.get("blendDefinitionId"))
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();

    if !blend.is_empty() {
        vec![format!("{eff}::{blend}"), eff]
    } else {
        vec![eff]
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

/// Resolves the active custom layout (if any) for `node` using `ui.effectLayoutPreferences` rules
/// and library defaults (`layoutPreferences.ts` precedence: preset -> longest keyword -> effectType -> default).
pub fn resolve_layout_for_node<'a>(
    lib: &'a LayoutLibrary,
    rules: &[LayoutPreferenceRule],
    node: &GraphNode,
    info: Option<&EffectTypeInfo>,
    display_name: &str,
    active_preset_id: &str,
) -> Option<&'a LayoutLibraryEntry> {
    let keys = lookup_keys_for_node(node);
    let available = available_layouts_for_node(lib, node);

    if available.is_empty() {
        return None;
    }

    let mut match_parts = vec![
        node.title.to_lowercase(),
        node.label.to_lowercase(),
        display_name.to_lowercase(),
    ];

    if let Some(i) = info {
        match_parts.push(i.name.to_lowercase());
    }

    if let Some(r) = node.resource_at(0) {
        match_parts.push(r.resource_id.to_lowercase());
        match_parts.push(r.file_path.to_lowercase());
    }

    let match_text = match_parts.join(" ");

    let find_entry = |lid: &str| -> Option<&'a LayoutLibraryEntry> {
        if lid == STANDARD_LAYOUT_ID || lid.is_empty() {
            return None;
        }

        available.iter().copied().find(|e| e.layout_id == lid)
    };

    for key in &keys {
        // 1. Preset-scoped rule
        if !active_preset_id.is_empty() {
            if let Some(rule) = rules.iter().find(|r| {
                r.lookup_key.eq_ignore_ascii_case(key) && r.scope == "preset" && r.preset_id == active_preset_id
            }) {
                return find_entry(&rule.layout_id);
            }
        }

        // 2. Keyword-scoped rule (longest keyword wins)
        let kw_rule = rules
            .iter()
            .filter(|r| {
                r.lookup_key.eq_ignore_ascii_case(key)
                    && r.scope == "keyword"
                    && !r.keyword.trim().is_empty()
                    && match_text.contains(&r.keyword.trim().to_lowercase())
            })
            .max_by_key(|r| r.keyword.trim().len());

        if let Some(rule) = kw_rule {
            return find_entry(&rule.layout_id);
        }

        // 3. Effect-type scoped rule
        if let Some(rule) = rules
            .iter()
            .find(|r| r.lookup_key.eq_ignore_ascii_case(key) && r.scope == "effectType")
        {
            return find_entry(&rule.layout_id);
        }

        // 4. Library default
        if let Some(def_id) = lib.defaults.get(key) {
            if let Some(e) = find_entry(def_id) {
                return Some(e);
            }
        }
    }

    // 5. Fallback: entry marked isDefault
    available.iter().copied().find(|e| e.is_default)
}

/// Computes uniform display scale factor and alignment (`layoutScaling.ts`).
pub fn compute_layout_scale(
    design_w: f32,
    design_h: f32,
    avail_w: f32,
    avail_h: f32,
    scaling: &LayoutScaling,
) -> (f32, bool) {
    let dw = design_w.max(1.0);
    let dh = design_h.max(1.0);

    let raw = match scaling.mode.as_str() {
        "fixed" => 1.0,
        "fit" => (avail_w / dw).min(avail_h / dh),
        _ => avail_w / dw, // "fit-width"
    };

    let min_s = if scaling.min_scale > 0.0 {
        scaling.min_scale
    } else {
        0.25
    };
    let max_s = if scaling.max_scale > 0.0 {
        scaling.max_scale
    } else {
        1.0
    };
    let scale = raw.clamp(min_s, max_s.max(min_s));
    let centred = scaling.align != "left" && scaling.align != "start";
    (scale, centred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_filmstrip_knob_min_max_angles_and_start_align() {
        let ki = parse_knob_image(&json!({
            "mode": "filmstrip",
            "imageId": "knob-sheet",
            "frames": 64,
            "columns": 8,
            "minAngle": -150.0,
            "maxAngle": 150.0,
            "clip": true
        }))
        .unwrap();
        let strip = ki.strip.as_ref().unwrap();
        assert_eq!(strip.image_id, "knob-sheet");
        assert_eq!(strip.frames, 64);
        assert_eq!(strip.columns, 8);
        assert_eq!(ki.start_angle, -150.0);
        assert_eq!(ki.end_angle, 150.0);
        assert!(ki.clip);

        let (_, centred_start) = compute_layout_scale(
            500.0,
            300.0,
            800.0,
            500.0,
            &LayoutScaling {
                mode: "fit-width".into(),
                min_scale: 0.5,
                max_scale: 1.0,
                align: "start".into(),
            },
        );
        assert!(!centred_start);

        let sh = parse_control_shadow(&json!({
            "enabled": true,
            "offsetY": 6.0,
            "blur": 12.0,
            "color": "#112233",
            "opacity": 0.6
        }))
        .unwrap();
        assert!(sh.enabled);
        assert_eq!(sh.offset_y, 6.0);
        assert_eq!(sh.blur, 12.0);
        assert_eq!(sh.color, "#112233");

        let sl = parse_slider_image(&json!({
            "trackImageId": "fader-track",
            "thumbImageId": "fader-cap",
            "orientation": "vertical"
        }))
        .unwrap();
        assert_eq!(sl.track_image_id, "fader-track");
        assert_eq!(sl.thumb_image_id, "fader-cap");
        assert_eq!(sl.orientation, "vertical");
    }
}
