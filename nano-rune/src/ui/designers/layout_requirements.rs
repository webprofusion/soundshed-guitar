//! What a layout is stamped with as it is saved (`layoutRequirements.ts`): the time, and the newer
//! features it uses that an older app cannot draw.

use crate::i18n::tr;
use crate::layout_parse::parse_layout;
use crate::layouts::EffectLayout;
use serde_json::{Value, json};

/// The largest canvas the first layout format allowed.
const FIRST_FORMAT_SIZE: (f32, f32) = (1024.0, 768.0);

/// The newer features `l` uses, in the WebView's order (`layoutRequirements`).
fn newer_features(l: &EffectLayout) -> Vec<&'static str> {
    let style = |used: fn(&crate::layouts::LayoutControlStyle) -> bool| l.controls.iter().any(|c| used(&c.style));
    let scaling = &l.scaling;
    let features = [
        (
            "large-canvas",
            l.width > FIRST_FORMAT_SIZE.0 || l.height > FIRST_FORMAT_SIZE.1,
        ),
        (
            "scaling",
            matches!(scaling.mode.as_str(), "fit" | "fixed")
                || scaling.max_scale > 1.0
                || scaling.min_scale > 0.0
                || scaling.align == "start",
        ),
        (
            "text-style",
            l.control_label_font_size.is_some()
                || l.control_value_font_size.is_some()
                || l.control_label_max_width.is_some()
                || !l.control_font_family.is_empty()
                || style(|s| s.label_font_size.is_some() || s.value_font_size.is_some()),
        ),
        (
            "control-size",
            style(|s| {
                s.knob_diameter.is_some()
                    || s.slider_length.is_some()
                    || s.toggle_width.is_some()
                    || s.toggle_height.is_some()
            }),
        ),
        (
            "knob-image",
            l.knob_image.is_some() || style(|s| s.knob_image.is_some()),
        ),
        ("image-toggle", style(|s| s.toggle_image.is_some())),
        ("image-slider", style(|s| s.slider_image.is_some())),
        ("image-overlay", l.overlays.iter().any(|o| !o.image_id.is_empty())),
        ("control-shadow", l.control_shadow.is_some()),
        (
            "default-controls-style",
            l.use_default_controls
                && (l.default_controls_main_only || !l.default_controls_panels || l.default_controls_area.is_some()),
        ),
        ("switch-image", l.switch_image.is_some()),
    ];
    features
        .into_iter()
        .filter_map(|(name, used)| used.then_some(name))
        .collect()
}

/// The newer features the layout uses, in the words of the properties that set them.
pub(super) fn newer_feature_names(layout: &Value) -> Vec<&'static str> {
    newer_features(&parse_layout(layout, ""))
        .into_iter()
        .map(|feature| {
            tr(match feature {
                "large-canvas" => "layouts.canvas",
                "scaling" => "layouts.fitToPanel",
                "text-style" => "layouts.controlText",
                "control-size" => "common.size",
                "knob-image" => "layouts.imageKnob",
                "image-toggle" => "layouts.switch",
                "image-slider" => "common.slider",
                "image-overlay" => "layouts.rectangleImage",
                "control-shadow" => "layouts.shadows",
                "default-controls-style" => "common.standardControls",
                "switch-image" => "layouts.switches",
                other => other,
            })
        })
        .collect()
}

/// `layout` ready to be saved at `now`.
pub(super) fn stamped(mut layout: Value, now: &str) -> Value {
    let requires = newer_features(&parse_layout(&layout, ""));
    let Some(obj) = layout.as_object_mut() else {
        return layout;
    };
    obj.insert("modifiedAt".into(), json!(now));

    if requires.is_empty() {
        obj.insert("version".into(), json!(1));
        obj.remove("requires");
    } else {
        obj.insert("version".into(), json!(2));
        obj.insert("requires".into(), json!(requires));
    }

    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_layout_says_what_it_needs() {
        let plain = json!({
            "version": 2, "requires": ["scaling"], "dimensions": { "width": 600, "height": 400 },
            "scaling": { "mode": "fit-width" }, "controls": [], "overlays": [],
        });
        let out = stamped(plain.clone(), "now");
        assert_eq!((&out["version"], &out["modifiedAt"]), (&json!(1), &json!("now")));
        assert!(out.get("requires").is_none());

        let mut newer = plain;
        newer["dimensions"]["width"] = json!(1200);
        newer["scaling"]["mode"] = json!("fit");
        newer["controlShadow"] = json!({ "angle": 315 });
        newer["controls"] = json!([{ "paramKey": "a", "type": "knob", "style": { "knobDiameter": 60 } }]);
        let out = stamped(newer, "now");
        assert_eq!(out["version"], 2);
        assert_eq!(
            out["requires"],
            json!(["large-canvas", "scaling", "control-size", "control-shadow"])
        );
    }
}
