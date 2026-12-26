//! What can be added to a layout: text, rectangles, backgrounds, and the effect's parameters and
//! model or IR selectors that are not placed yet (`addElements.ts`).

use super::layout_serialization::*;
use super::*;
use serde_json::Value;

/// Room between two controls added together.
const CONTROL_STEP: f64 = 80.0;

pub(super) fn add_label(s: &mut AppState) {
    let doc = &s.layout_designer.doc;
    let x = snap(doc, canvas_size(doc)[0] / 2.0 - 40.0).max(0.0);
    let label = json!({
        "id": crate::layout_rules::new_id("label"),
        "text": tr("layouts.newLabel"),
        "position": point(x, snap(doc, 20.0)),
        "fontSize": 14,
        "fontWeight": "normal",
        "color": "#ffffff",
        "textAlign": "center",
    });
    add_element(s, "textLabels", label);
}

pub(super) fn add_overlay(s: &mut AppState) {
    let doc = &s.layout_designer.doc;
    let [w, h] = canvas_size(doc);
    let overlay = json!({
        "id": crate::layout_rules::new_id("overlay"),
        "position": point(snap(doc, w / 2.0 - 80.0).max(0.0), snap(doc, h / 2.0 - 50.0).max(0.0)),
        "size": { "width": 160, "height": 100 },
        "style": {
            "visibilityMode": "always",
            "toggleBypassOnClick": false,
            "backgroundColor": "#000000",
            "backgroundOpacity": 0.25,
            "borderColor": "#ffffff",
            "borderWidth": 1,
            "borderRadius": 0,
        },
    });
    add_element(s, "overlays", overlay);
}

/// A round rectangle that switches the effect on and off.
fn add_footswitch(s: &mut AppState) {
    let doc = &s.layout_designer.doc;
    let [w, h] = canvas_size(doc);
    let overlay = json!({
        "id": crate::layout_rules::new_id("overlay"),
        "position": point(snap(doc, w / 2.0 - 32.0).max(0.0), snap(doc, h - 72.0).max(0.0)),
        "size": { "width": 64, "height": 64 },
        "style": {
            "visibilityMode": "always",
            "toggleBypassOnClick": true,
            "backgroundColor": "#ef4444",
            "backgroundOpacity": 0.25,
            "borderColor": "#ef4444",
            "borderWidth": 1.5,
            "borderRadius": 32,
        },
    });
    add_element(s, "overlays", overlay);
}

fn add_background(s: &mut AppState, image: bool) {
    let Some(layer) = free_background_layer(&s.layout_designer.doc) else {
        s.client
            .set_toast(tr_args("layouts.maximumBackgroundLayers", &[("max", &MAX_BACKGROUNDS)]));
        return;
    };
    let background = if image {
        json!({ "layerIndex": layer, "type": "image", "value": "", "opacity": 1, "size": "contain" })
    } else {
        json!({ "layerIndex": layer, "type": "color", "value": DEFAULT_COLOUR, "opacity": 1 })
    };
    add_element(s, "backgrounds", background);
}

fn placed(doc: &Value, key: &str) -> bool {
    doc["controls"]
        .as_array()
        .is_some_and(|c| c.iter().any(|c| str_at(c, "/paramKey") == key))
}

fn add_parameter(s: &mut AppState, param: &LayoutParam) {
    let doc = &s.layout_designer.doc;
    let [w, h] = canvas_size(doc);
    let control = new_control(
        param,
        snap(doc, w / 2.0 - 24.0).max(0.0),
        snap(doc, h / 2.0 - 24.0).max(0.0),
    );
    add_element(s, "controls", control);
}

/// Places every parameter still missing, in rows from the top left, as one undo step.
fn add_remaining(s: &mut AppState) {
    let doc = &s.layout_designer.doc;
    let missing: Vec<LayoutParam> = draft_params(s).into_iter().filter(|p| !placed(doc, &p.key)).collect();

    if missing.is_empty() {
        s.client.set_toast(tr("layouts.allControlsAreAlreadyIn").to_string());
        return;
    }

    commit_fields(s);
    edit(s, "", |doc| place_all(doc, &missing));
}

fn place_all(doc: &mut Value, missing: &[LayoutParam]) {
    let [w, h] = canvas_size(doc);
    let columns = ((w - 40.0) / CONTROL_STEP).floor().max(1.0) as usize;
    let taken: Vec<(f64, f64)> = (0..list_len(doc, "controls"))
        .map(|i| position(doc, crate::app_state::LayoutPick::Control(i)))
        .collect();
    // The first places no control is on; past the canvas's end, its last row.
    let mut places = (0..).map(|i: usize| {
        let (col, row) = ((i % columns) as f64, (i / columns) as f64);
        (40.0 + col * CONTROL_STEP, 60.0 + row * CONTROL_STEP)
    });
    let added: Vec<Value> = missing
        .iter()
        .filter_map(|p| {
            let (x, y) = places
                .find(|(x, y)| *y > h || !taken.iter().any(|t| (t.0 - x).abs() < 56.0 && (t.1 - y).abs() < 56.0))?;
            let y = y.min((h - 60.0).max(0.0));
            Some(new_control(p, snap(doc, x), snap(doc, y)))
        })
        .collect();

    if let Some(items) = list_mut(doc, "controls") {
        items.extend(added);
    }
}

pub(super) fn build_layout_add(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let own_controls = bool_at(&ld.doc, "/useDefaultControls") != Some(true);
    let button = |key: &str, icon: &str, words: &str, press: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some(icon),
            Some(words),
            None,
            26.0,
            10.0,
            false,
            press,
        )
        .w_full()
    };
    let heading = |words: &str| {
        text(words.to_uppercase())
            .font(theme.ui_font(11.0, 700.0).tracking(0.6))
            .color(theme.modal_text_muted())
            .w_full()
    };
    let hint = |words: &str| {
        text(words)
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap()
    };
    let mut out = col()
        .w_full()
        .gap(5.0)
        .child(button("ld/add-lbl", "ui-text", tr("common.textLabel"), add_label).help(tr("layouts.addTextLabel")))
        .child(
            button("ld/add-ov", "ui-add-rectangle", tr("common.shape"), add_overlay)
                .help(tr("layouts.addRectangleOverlay")),
        )
        .child(button(
            "ld/add-byp",
            "ui-power",
            tr("app.bypassFootswitch"),
            add_footswitch,
        ))
        .child(
            button("ld/add-bg-img", "ui-image", tr("common.image"), |s| {
                add_background(s, true)
            })
            .help(tr("layouts.addBackgroundImage")),
        )
        .child(
            button("ld/add-bg", "ui-add-background", tr("layouts.background"), |s| {
                add_background(s, false)
            })
            .help(tr("layouts.addColorGradientBackground")),
        );

    if !own_controls {
        return out.child(hint(tr("layouts.addControlDisabledDefaultControls")));
    }

    let missing: Vec<LayoutParam> = draft_params(s)
        .into_iter()
        .filter(|p| !placed(&ld.doc, &p.key))
        .collect();
    let slots: Vec<_> = ld.resource_slots.iter().filter(|r| !placed(&ld.doc, &r.key)).collect();
    out = out.child(heading(tr("layouts.addParameterControl")));

    if missing.is_empty() && slots.is_empty() {
        return out.child(hint(tr("layouts.allControlsAreAlreadyIn")));
    }

    out = out.child(hint(tr("layouts.clickAParameterOrResource")));

    if missing.len() > 1 {
        let words = tr_args("layouts.allRemainingControls", &[("remaining", &missing.len())]);
        out = out.child(button("ld/add-all", "ui-plus", &words, add_remaining));
    }

    out = out.children(missing.into_iter().map(|p| {
        let name = p.name.clone();
        skinned_button(
            &format!("ld/add/{}", p.key),
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(&name),
            None,
            24.0,
            10.0,
            false,
            move |s| add_parameter(s, &p),
        )
        .w_full()
    }));

    if !slots.is_empty() {
        out = out.child(heading(tr("layouts.resourceSelectors")));
    }

    out.children(slots.into_iter().enumerate().map(|(i, slot)| {
        let slot = slot.clone();
        let name = slot.name.clone();
        skinned_button(
            &format!("ld/add-res/{i}"),
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(&name),
            None,
            24.0,
            10.0,
            false,
            move |s| {
                let doc = &s.layout_designer.doc;
                let [w, h] = canvas_size(doc);
                let control = new_resource_control(
                    &slot,
                    snap(doc, w / 2.0 - 90.0).max(0.0),
                    snap(doc, h / 2.0 - 18.0).max(0.0),
                );
                add_element(s, "controls", control);
            },
        )
        .w_full()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_controls_go_where_there_is_none_and_stay_on_the_canvas() {
        let mut doc = json!({
            "dimensions": { "width": 200, "height": 150 },
            "controls": [{ "paramKey": "gain", "position": { "x": 40, "y": 56 } }]
        });
        let missing: Vec<LayoutParam> = ["bass", "mid", "level"]
            .iter()
            .map(|k| LayoutParam {
                key: k.to_string(),
                name: k.to_string(),
                unit: String::new(),
            })
            .collect();
        place_all(&mut doc, &missing);
        assert_eq!(list_len(&doc, "controls"), 4);
        assert_eq!(doc["controls"][1]["position"], json!({ "x": 120, "y": 64 }));

        for c in doc["controls"].as_array().unwrap() {
            assert!(num_at(c, "/position/y").unwrap() < 150.0);
        }
    }
}
