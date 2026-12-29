//! The list of what can be added to a layout: text, rectangles, backgrounds, and the effect's
//! parameters and model or IR selectors that are not placed yet.

use super::layout_geometry::{Area, free_place};
use super::*;
use crate::layouts::LayoutResourceSlot;
use serde_json::Value;
use std::rc::Rc;

/// The room a control is given before it is first drawn.
const KNOB_ROOM: [f64; 2] = [80.0, 72.0];
const SLOT_ROOM: [f64; 2] = [180.0, 64.0];
const LABEL_ROOM: [f64; 2] = [80.0, 20.0];

/// The first free place on the layout for something of `size`.
fn place_for(s: &AppState, size: [f64; 2]) -> [f64; 2] {
    let ld = &*s.layout_designer;
    free_place(
        size,
        &areas(ld, &ld.doc, None),
        canvas_size(&ld.doc),
        grid_size(&ld.doc),
    )
}

/// The middle of what shows of the layout, for something of `size`, on the grid.
fn middle_of_view(s: &AppState, size: [f64; 2]) -> [f64; 2] {
    let ld = &*s.layout_designer;
    let (shown, whole, step) = (
        layout_viewport::shown_area(ld),
        canvas_size(&ld.doc),
        grid_size(&ld.doc),
    );
    [0, 1].map(|i| {
        let v = shown.at[i] + (shown.size[i] - size[i]) * 0.5;
        ((v / step).round() * step).clamp(0.0, (whole[i] - size[i]).max(0.0))
    })
}

fn add_label(s: &mut AppState) {
    let at = place_for(s, LABEL_ROOM);
    let label = json!({
        "id": crate::layout_rules::new_id("label"),
        "text": tr("layouts.newLabel"),
        "position": point(at[0], at[1]),
        "fontSize": 14,
        "fontWeight": "normal",
        "color": "#ffffff",
        "textAlign": "center",
    });
    add_element(s, "textLabels", label);
}

fn add_overlay(s: &mut AppState) {
    let size = [160.0, 100.0];
    let at = middle_of_view(s, size);
    let overlay = json!({
        "id": crate::layout_rules::new_id("overlay"),
        "position": point(at[0], at[1]),
        "size": size_json(size),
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
    let size = [64.0, 64.0];
    let at = middle_of_view(s, size);
    let overlay = json!({
        "id": crate::layout_rules::new_id("overlay"),
        "position": point(at[0], at[1]),
        "size": size_json(size),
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

/// Adds a background to the next free layer: the picture `image`, or a plain colour.
fn add_background(s: &mut AppState, image: Option<&str>) {
    let Some(layer) = free_background_layer(&s.layout_designer.doc) else {
        return;
    };

    let background = match image {
        Some(id) => json!({ "layerIndex": layer, "type": "image", "value": id, "opacity": 1, "size": "contain" }),
        None => json!({ "layerIndex": layer, "type": "color", "value": DEFAULT_COLOUR, "opacity": 1 }),
    };

    add_element(s, "backgrounds", background);
}

/// Opens the image library; the picture chosen there is the background.
fn choose_background(s: &mut AppState) {
    s.layout_designer.add_at = None;
    let apply = Rc::new(|s: &mut AppState, id: &str| {
        if !id.is_empty() {
            add_background(s, Some(id));
        }
    });
    layout_image_library::open_library(s, "", "background", apply);
}

fn missing_params(s: &AppState) -> Vec<LayoutParam> {
    let doc = &s.layout_designer.doc;
    draft_params(s)
        .into_iter()
        .filter(|p| !is_placed(doc, &p.key))
        .collect()
}

fn missing_slots(s: &AppState) -> Vec<LayoutResourceSlot> {
    let ld = &*s.layout_designer;
    ld.resource_slots
        .iter()
        .filter(|r| !is_placed(&ld.doc, &r.key))
        .cloned()
        .collect()
}

/// Places every control that is not placed yet, as one undo step.
fn add_remaining(s: &mut AppState) {
    commit_fields(s);
    s.layout_designer.add_at = None;
    let (params, slots) = (missing_params(s), missing_slots(s));
    let ld = &*s.layout_designer;
    let taken = areas(ld, &ld.doc, None);
    edit(s, "", |doc| place_all(doc, &params, &slots, taken));
}

fn place_all(doc: &mut Value, params: &[LayoutParam], slots: &[LayoutResourceSlot], mut taken: Vec<Area>) {
    let (whole, step) = (canvas_size(doc), grid_size(doc));
    let mut place = |size: [f64; 2]| {
        let at = free_place(size, &taken, whole, step);
        taken.push(Area::new(at, size));
        at
    };
    let mut added: Vec<Value> = slots
        .iter()
        .map(|slot| new_resource_control(slot, place(SLOT_ROOM)))
        .collect();
    added.extend(params.iter().map(|p| new_control(p, place(KNOB_ROOM))));

    if let Some(items) = list_mut(doc, "controls") {
        items.extend(added);
    }
}

pub(super) fn build_layout_add(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let line = |words: &str| {
        text(words)
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap()
    };
    let full = free_background_layer(&ld.doc).is_none();
    let used = if full { tr("layouts.bothLayersUsed") } else { "" };
    let row = |key: &str, icon: &str, words: &str, kind: &str, off: bool, press: fn(&mut AppState)| {
        add_row(s, theme, key, icon, words, kind, off, press)
    };
    let out = col()
        .w_full()
        .gap(4.0)
        .child(row(
            "ld/add-lbl",
            "ui-text",
            tr("common.textLabel"),
            "",
            false,
            add_label,
        ))
        .child(row(
            "ld/add-ov",
            "ui-add-rectangle",
            tr("layouts.rectangle2"),
            "",
            false,
            add_overlay,
        ))
        .child(row(
            "ld/add-byp",
            "ui-power",
            tr("app.bypassFootswitch"),
            "",
            false,
            add_footswitch,
        ))
        .child(row(
            "ld/add-bg-img",
            "ui-image",
            tr("layouts.backgroundImage"),
            used,
            full,
            choose_background,
        ))
        .child(row(
            "ld/add-bg",
            "ui-add-background",
            tr("layouts.background"),
            used,
            full,
            |s| add_background(s, None),
        ))
        .child(
            text(tr("common.controls").to_uppercase())
                .font(theme.ui_font(11.0, 700.0).tracking(0.6))
                .color(theme.modal_text_muted())
                .mt(4.0)
                .w_full(),
        );

    if bool_at(&ld.doc, "/useDefaultControls") == Some(true) {
        return out.child(line(tr("layouts.theStandardControlsStayOn")));
    }

    let (missing, slots) = (missing_params(s), missing_slots(s));
    let count = missing.len() + slots.len();

    if count == 0 {
        return out.child(line(tr("layouts.everyControlIsPlaced")));
    }

    let all = (count > 1).then(|| {
        let words = tr_args("layouts.allRemainingControls", &[("remaining", &count)]);
        row("ld/add-all", "ui-plus", &words, "", false, add_remaining)
    });
    let params = missing.into_iter().map(|p| {
        let kind = if p.unit == "toggle" {
            tr("layouts.switch")
        } else if p.advanced {
            tr("common.advanced")
        } else {
            tr("common.knob")
        };
        let (key, name) = (format!("ld/add/{}", p.key), p.name.clone());
        add_row(s, theme, &key, "ui-plus", &name, kind, false, move |s| {
            let control = new_control(&p, place_for(s, KNOB_ROOM));
            add_element(s, "controls", control);
        })
    });
    let slots = slots.into_iter().enumerate().map(|(i, slot)| {
        let (key, name) = (format!("ld/add-res/{i}"), slot.name.clone());
        add_row(s, theme, &key, "ui-plus", &name, tr("common.slot"), false, move |s| {
            let control = new_resource_control(&slot, place_for(s, SLOT_ROOM));
            add_element(s, "controls", control);
        })
    });
    out.children(all).children(slots).children(params)
}

/// A line of the list: what it adds, and at its end what kind of thing that is, or why it cannot be.
#[allow(clippy::too_many_arguments)]
fn add_row(
    s: &AppState,
    theme: &Theme,
    key: &str,
    icon: &str,
    words: &str,
    kind: &str,
    off: bool,
    press: impl Fn(&mut AppState) + 'static,
) -> El {
    let name = text(words)
        .font(theme.ui_font(11.0, 500.0))
        .color(theme.modal_text())
        .min_w(0.0)
        .truncate();
    let kind = (!kind.is_empty()).then(|| {
        text(kind)
            .font(theme.ui_font(10.0, 500.0))
            .color(theme.modal_text_muted())
    });
    let out = row()
        .key(key)
        .role("button")
        .label(words)
        .w_full()
        .min_h(26.0)
        .px(8.0)
        .gap(7.0)
        .center_y()
        .radius(5.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(icon_el(&s.assets, icon, 12.0, theme.modal_text_secondary()));

    if off {
        // Why it is off goes below the name, as there is no room for both on one line.
        let words = col().py(4.0).gap(1.0).child(name).children(kind);
        return out.child(words).opacity(0.5).disabled(true);
    }

    out.child(name.grow(1.0).w(0.0))
        .children(kind)
        .focusable(true)
        .help(words)
        .cursor(Cursor::Pointer)
        .hover_border(theme.accent())
        .on_press(press)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_left_is_placed_beside_the_rest() {
        let mut doc = json!({
            "dimensions": { "width": 400, "height": 280 },
            "controls": [{ "paramKey": "gain", "position": { "x": 16, "y": 16 } }]
        });
        let params: Vec<LayoutParam> = ["bass", "mid", "level"]
            .iter()
            .map(|k| LayoutParam {
                key: k.to_string(),
                name: k.to_string(),
                unit: String::new(),
                advanced: *k == "level",
            })
            .collect();
        let slot = LayoutResourceSlot {
            key: "__resource__:primary:0".into(),
            name: "Model".into(),
            ..Default::default()
        };
        place_all(&mut doc, &params, &[slot], vec![Area::new([16.0, 16.0], KNOB_ROOM)]);
        assert_eq!(list_len(&doc, "controls"), 5);
        assert!(
            ["bass", "level", "__resource__:primary:0"]
                .iter()
                .all(|k| is_placed(&doc, k))
        );
        let mut seen = Vec::new();

        for c in doc["controls"].as_array().unwrap() {
            let at = ["x", "y"].map(|a| num_at(c, &format!("/position/{a}")).unwrap());
            assert!(at[0] < 400.0 && at[1] < 280.0 && !seen.contains(&at));
            seen.push(at);
        }
    }

    #[test]
    fn a_new_rectangle_is_in_the_middle_of_what_shows() {
        let mut s = AppState::for_tests();
        s.layout_designer.doc = json!({ "effectType": "fx", "dimensions": { "width": 400, "height": 300 } });
        s.layout_designer.room = [0.0, 0.0, 500.0, 400.0];
        add_overlay(&mut s);
        assert_eq!(
            s.layout_designer.doc["overlays"][0]["position"],
            json!({ "x": 120, "y": 104 })
        );
        add_background(&mut s, None);
        add_background(&mut s, Some("art"));
        add_background(&mut s, None);
        assert_eq!(list_len(&s.layout_designer.doc, "backgrounds"), 2);
        assert_eq!(s.layout_designer.doc["backgrounds"][1]["value"], "art");
    }
}
