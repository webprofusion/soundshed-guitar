//! Reads the engine's layout library and single layouts from JSON. A layout may come from a file
//! someone else made, so every field falls back to what the WebView draws without it
//! (`layoutRenderer.ts`, `layoutControlImages.ts`, `layoutKnobImages.ts`).

use crate::i18n::tr;
use crate::layouts::*;
use serde_json::Value;

/// The most frames a strip may have, and the fewest that make one (`filmstripFrameCount`).
const FRAMES: std::ops::RangeInclusive<u64> = 2..=1024;

fn text(v: Option<&Value>, key: &str) -> String {
    v.and_then(|v| v.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn text_or(v: Option<&Value>, key: &str, fallback: &str) -> String {
    match v.and_then(|v| v.get(key)).and_then(Value::as_str) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => fallback.to_string(),
    }
}

fn num(v: Option<&Value>, key: &str) -> Option<f32> {
    v.and_then(|v| v.get(key))
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map(|n| n as f32)
}

fn flag(v: Option<&Value>, key: &str) -> Option<bool> {
    v.and_then(|v| v.get(key)).and_then(Value::as_bool)
}

fn point(v: &Value, key: &str) -> (f32, f32) {
    let p = v.get(key);
    (num(p, "x").unwrap_or(0.0), num(p, "y").unwrap_or(0.0))
}

/// The frame count of `v`, when it is one a strip can have.
fn frames(v: &Value) -> Option<usize> {
    v.get("frames")
        .and_then(Value::as_u64)
        .filter(|n| FRAMES.contains(n))
        .map(|n| n as usize)
}

fn parse_strip(v: &Value) -> Option<LayoutImageStrip> {
    let image_id = text(Some(v), "imageId");

    if image_id.is_empty() {
        return None;
    }

    let frames = frames(v)?;
    Some(LayoutImageStrip {
        image_id,
        frames,
        columns: v
            .get("columns")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, frames as u64) as usize,
        aspect: num(Some(v), "aspect").filter(|a| *a > 0.0),
    })
}

/// A knob's image setup when it can be drawn: a face to turn, or a strip with a usable frame count.
pub fn parse_knob_image(v: &Value) -> Option<LayoutKnobImage> {
    let image_id = text(Some(v), "imageId");

    if image_id.is_empty() {
        return None;
    }

    let strip = match v.get("mode").and_then(Value::as_str)? {
        "rotate" => None,
        "filmstrip" => Some(parse_strip(v)?),
        _ => return None,
    };

    Some(LayoutKnobImage {
        image_id,
        base_image_id: text(Some(v), "baseImageId"),
        glare_image_id: text(Some(v), "glareImageId"),
        strip,
        start_angle: num(Some(v), "minAngle").unwrap_or(-135.0),
        end_angle: num(Some(v), "maxAngle").unwrap_or(135.0),
        clip: flag(Some(v), "clip").unwrap_or(true),
    })
}

/// A toggle's pictures when they can be drawn: a strip, or both an on and an off picture.
pub fn parse_toggle_image(v: &Value) -> Option<LayoutToggleImage> {
    let on_image_id = text(Some(v), "onImageId");
    let off_image_id = text(Some(v), "offImageId");
    let strip = v.get("strip").and_then(parse_strip);

    if strip.is_none() && (on_image_id.is_empty() || off_image_id.is_empty()) {
        return None;
    }

    Some(LayoutToggleImage {
        on_image_id,
        off_image_id,
        strip,
        aspect: num(Some(v), "aspect").filter(|a| *a > 0.0),
    })
}

pub fn parse_slider_image(v: &Value) -> Option<LayoutSliderImage> {
    let track_image_id = text(Some(v), "trackImageId");
    let thumb_image_id = text(Some(v), "thumbImageId");
    let strip = v.get("strip").and_then(parse_strip);

    if track_image_id.is_empty() && thumb_image_id.is_empty() && strip.is_none() {
        return None;
    }

    Some(LayoutSliderImage {
        track_image_id,
        thumb_image_id,
        strip,
    })
}

/// The light of `controlShadow`; any object at all turns the shadows on (`usableControlShadow`).
pub fn parse_control_shadow(v: &Value) -> Option<LayoutControlShadow> {
    if !v.is_object() {
        return None;
    }

    let d = LayoutControlShadow::default();
    Some(LayoutControlShadow {
        angle: num(Some(v), "angle").unwrap_or(d.angle),
        elevation: num(Some(v), "elevation").unwrap_or(d.elevation).clamp(15.0, 80.0),
        softness: num(Some(v), "softness").unwrap_or(d.softness).clamp(0.0, 1.0),
        opacity: num(Some(v), "opacity").unwrap_or(d.opacity).clamp(0.0, 1.0),
    })
}

fn parse_background(b: &Value) -> LayoutBackground {
    let b = Some(b);
    LayoutBackground {
        layer_index: num(b, "layerIndex").unwrap_or(0.0) as i32,
        bg_type: text(b, "type"),
        value: text(b, "value"),
        opacity: num(b, "opacity").unwrap_or(1.0).clamp(0.0, 1.0),
        size: text_or(b, "size", "cover"),
        scale: num(b, "scale").unwrap_or(1.0),
        offset_x: num(b, "offsetX").unwrap_or(0.0),
        offset_y: num(b, "offsetY").unwrap_or(0.0),
    }
}

pub fn parse_control(c: &Value) -> LayoutControl {
    let st = c.get("style");
    let part = |key: &str| st.and_then(|s| s.get(key));
    let (x, y) = point(c, "position");
    let size = c.get("size");
    LayoutControl {
        param_key: text(Some(c), "paramKey"),
        binding_type: text_or(Some(c), "bindingType", "parameter"),
        control_type: text_or(Some(c), "type", "knob"),
        resource_type: text(Some(c), "resourceType"),
        resource_index: num(Some(c), "resourceIndex").unwrap_or(0.0) as i32,
        exposed_resource_id: text(Some(c), "exposedResourceId"),
        x,
        y,
        width: num(size, "width"),
        height: num(size, "height"),
        label_override: text(Some(c), "labelOverride"),
        style: LayoutControlStyle {
            label_position: text_or(st, "labelPosition", "top"),
            hide_label: flag(st, "hideLabel").unwrap_or(false),
            label_color: text(st, "labelColor"),
            show_value: flag(st, "showValue").unwrap_or(true),
            value_color: text(st, "valueColor"),
            value_position: text_or(st, "valuePosition", "bottom"),
            knob_style: text_or(st, "knobStyle", "default"),
            knob_image_id: text(st, "knobImageId"),
            accent_color: text(st, "accentColor"),
            label_font_size: num(st, "labelFontSize"),
            value_font_size: num(st, "valueFontSize"),
            knob_diameter: num(st, "knobDiameter"),
            slider_length: num(st, "sliderLength"),
            toggle_width: num(st, "toggleWidth"),
            toggle_height: num(st, "toggleHeight"),
            knob_image: part("knobImage").and_then(parse_knob_image),
            toggle_image: part("toggleImage").and_then(parse_toggle_image),
            slider_image: part("sliderImage").and_then(parse_slider_image),
            cast_shadow: flag(st, "castShadow"),
        },
    }
}

pub fn parse_overlay(o: &Value) -> LayoutOverlay {
    let st = o.get("style");
    let (x, y) = point(o, "position");
    let size = o.get("size");
    LayoutOverlay {
        id: text(Some(o), "id"),
        x,
        y,
        width: num(size, "width").unwrap_or(0.0),
        height: num(size, "height").unwrap_or(0.0),
        visibility_mode: text_or(st, "visibilityMode", "always"),
        toggle_bypass_on_click: flag(st, "toggleBypassOnClick").unwrap_or(false),
        background_color: text_or(st, "backgroundColor", "#000000"),
        background_opacity: num(st, "backgroundOpacity").unwrap_or(0.25).clamp(0.0, 1.0),
        border_color: text_or(st, "borderColor", "#ffffff"),
        border_width: num(st, "borderWidth").unwrap_or(1.0).max(0.0),
        border_radius: num(st, "borderRadius").unwrap_or(0.0).max(0.0),
        image_id: text(st, "imageId"),
        image_fit: text_or(st, "imageFit", "contain"),
    }
}

pub fn parse_text_label(l: &Value) -> LayoutTextLabel {
    let (x, y) = point(l, "position");
    let l = Some(l);
    LayoutTextLabel {
        id: text(l, "id"),
        text: text(l, "text"),
        x,
        y,
        font_size: num(l, "fontSize").unwrap_or(12.0),
        weight: text_weight(l.and_then(|l| l.get("fontWeight"))),
        color: text(l, "color"),
        align: text_or(l, "textAlign", "left"),
        font_family: text(l, "fontFamily"),
    }
}

/// A label's weight, by name or by number: regular, semibold or bold.
fn text_weight(v: Option<&Value>) -> f32 {
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok());

    match v {
        Some(v) if matches!(v.as_str(), Some("bold" | "bolder")) => 700.0,
        Some(v) => match number(v) {
            Some(n) if n >= 700.0 => 700.0,
            Some(n) if n >= 600.0 => 600.0,
            _ => 400.0,
        },
        None => 400.0,
    }
}

fn parse_scaling(v: Option<&Value>) -> LayoutScaling {
    LayoutScaling {
        mode: match text(v, "mode").as_str() {
            m @ ("fit" | "fixed") => m.to_string(),
            _ => "fit-width".to_string(),
        },
        min_scale: num(v, "minScale").unwrap_or(0.0).max(0.0),
        max_scale: num(v, "maxScale").filter(|n| *n > 0.0).unwrap_or(1.0),
        align: text_or(v, "align", "center"),
    }
}

fn list<T>(v: &Value, key: &str, parse: impl Fn(&Value) -> T) -> Vec<T> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter(|x| x.is_object()).map(parse).collect())
        .unwrap_or_default()
}

/// One layout's JSON; `layout_id` is the library's id for it, or empty to take the layout's own.
pub fn parse_layout(v: &Value, layout_id: &str) -> EffectLayout {
    let lv = Some(v);
    let dims = v.get("dimensions");
    let mut backgrounds = list(v, "backgrounds", parse_background);
    backgrounds.sort_by_key(|b| b.layer_index);
    let scale = v.get("defaultControlsScale");
    let area = v.get("defaultControlsArea");
    EffectLayout {
        effect_type: text(lv, "effectType"),
        layout_id: if layout_id.is_empty() {
            text(lv, "layoutId")
        } else {
            layout_id.to_string()
        },
        blend_id: text(lv, "blendId"),
        name: text_or(lv, "name", tr("common.customLayout")),
        author: text(lv, "author"),
        width: num(dims, "width").filter(|w| *w >= 1.0).unwrap_or(600.0),
        height: num(dims, "height").filter(|h| *h >= 1.0).unwrap_or(360.0),
        backgrounds,
        controls: list(v, "controls", parse_control),
        overlays: list(v, "overlays", parse_overlay),
        text_labels: list(v, "textLabels", parse_text_label),
        use_default_controls: flag(lv, "useDefaultControls").unwrap_or(false),
        default_controls_offset: point(v, "defaultControlsOffset"),
        default_controls_scale: (
            num(scale, "x").unwrap_or(1.0).max(0.1),
            num(scale, "y").unwrap_or(1.0).max(0.1),
        ),
        default_controls_area: num(area, "width")
            .zip(num(area, "height"))
            .filter(|(w, h)| *w >= 1.0 && *h >= 1.0),
        default_controls_main_only: flag(lv, "defaultControlsMainOnly").unwrap_or(false),
        default_controls_panels: flag(lv, "defaultControlsPanels").unwrap_or(true),
        container_theme: text(lv, "containerTheme"),
        control_label_color: text(lv, "controlLabelColor"),
        control_value_color: text(lv, "controlValueColor"),
        control_label_font_size: num(lv, "controlLabelFontSize"),
        control_value_font_size: num(lv, "controlValueFontSize"),
        control_label_max_width: num(lv, "controlLabelMaxWidth").filter(|w| *w > 0.0),
        control_font_family: text(lv, "controlFontFamily"),
        knob_image: v.get("knobImage").and_then(parse_knob_image),
        switch_image: v.get("switchImage").and_then(|sw| {
            Some(LayoutSwitchImage {
                toggle: parse_toggle_image(sw)?,
                width: num(Some(sw), "width"),
                height: num(Some(sw), "height"),
            })
        }),
        control_shadow: v.get("controlShadow").and_then(parse_control_shadow),
        scaling: parse_scaling(v.get("scaling")),
        thumbnail_data_url: text(lv, "thumbnailDataUrl"),
        raw_json: v.clone(),
    }
}

pub fn parse_layout_library(val: &Value) -> LayoutLibrary {
    let mut lib = LayoutLibrary::default();

    if let Some(defs) = val.get("defaults").and_then(Value::as_object) {
        for (k, v) in defs {
            if let Some(s) = v.as_str() {
                lib.defaults.insert(k.to_lowercase(), s.to_string());
            }
        }
    }

    for (lookup_key, arr) in val.get("byEffectType").and_then(Value::as_object).into_iter().flatten() {
        let entries: Vec<LayoutLibraryEntry> = arr
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let layout = parse_layout(
                    item.get("layout").filter(|x| x.is_object())?,
                    &text(Some(item), "layoutId"),
                );
                Some(LayoutLibraryEntry {
                    layout_id: layout.layout_id.clone(),
                    is_default: flag(Some(item), "isDefault").unwrap_or(false),
                    is_factory: flag(Some(item), "isFactory").unwrap_or(false),
                    file_path: text(Some(item), "filePath"),
                    layout,
                })
            })
            .collect();

        if !entries.is_empty() {
            lib.by_effect_type.insert(lookup_key.to_lowercase(), entries);
        }
    }

    lib
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_layout_with_nothing_set_takes_the_web_views_defaults() {
        let l = parse_layout(
            &json!({
                "controls": [{ "paramKey": "gain" }],
                "overlays": [{ "size": { "width": 10, "height": 20 } }],
                "textLabels": [{ "text": "Hi" }]
            }),
            "",
        );
        let c = &l.controls[0];
        assert_eq!(c.style.label_position, "top");
        assert_eq!(c.control_type, "knob");
        assert!(c.style.show_value);
        let o = &l.overlays[0];
        assert_eq!((o.background_color.as_str(), o.background_opacity), ("#000000", 0.25));
        assert_eq!((o.border_color.as_str(), o.border_width), ("#ffffff", 1.0));
        assert_eq!(l.text_labels[0].font_size, 12.0);
        assert!(l.default_controls_panels);
        assert!(l.control_shadow.is_none());
        assert_eq!((l.scaling.min_scale, l.scaling.max_scale), (0.0, 1.0));
    }

    #[test]
    fn strips_keep_their_shape_and_need_a_usable_frame_count() {
        let ki = parse_knob_image(&json!({
            "mode": "filmstrip", "imageId": "sheet", "frames": 64, "columns": 8, "minAngle": -150.0
        }))
        .unwrap();
        let strip = ki.strip.as_ref().unwrap();
        assert_eq!((strip.frames, strip.columns), (64, 8));
        assert_eq!(ki.start_angle, -150.0);
        assert!(ki.clip);
        assert!(parse_knob_image(&json!({ "mode": "filmstrip", "imageId": "a", "frames": 1 })).is_none());
        assert!(parse_knob_image(&json!({ "imageId": "a" })).is_none());
        assert!(
            !parse_knob_image(&json!({ "mode": "rotate", "imageId": "a", "clip": false }))
                .unwrap()
                .clip
        );

        let sl = parse_slider_image(&json!({ "strip": { "imageId": "f", "frames": 31, "aspect": 4.0 } })).unwrap();
        assert_eq!(sl.strip.unwrap().aspect, Some(4.0));
        assert!(parse_toggle_image(&json!({ "onImageId": "on" })).is_none());
    }

    #[test]
    fn a_shadow_is_a_light_and_any_object_turns_it_on() {
        assert_eq!(parse_control_shadow(&json!({})), Some(LayoutControlShadow::default()));
        let sh = parse_control_shadow(&json!({ "angle": 90, "elevation": 5, "softness": 2, "opacity": 0.8 })).unwrap();
        assert_eq!(
            (sh.angle, sh.elevation, sh.softness, sh.opacity),
            (90.0, 15.0, 1.0, 0.8)
        );
        assert!(parse_control_shadow(&json!(true)).is_none());
    }
}
