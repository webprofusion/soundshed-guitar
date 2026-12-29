use super::*;
use crate::layout_rules::{LayoutPreferenceRule, STANDARD_LAYOUT_ID};
use crate::ui::layout_switch::{forget_layout, show_saved_layout, store_rules, stored_rules};

/// A layout as the WebView saves one, with fields the designer does not show.
fn stored() -> Value {
    json!({
        "effectType": "fx", "layoutId": "layout-1", "name": "Pedal", "version": 1, "author": "Someone",
        "dimensions": { "width": 1064, "height": 768 },
        "backgrounds": [
            { "layerIndex": 1, "type": "image", "value": "art", "size": "custom", "scale": 0.8, "offsetX": 4, "opacity": 0.9 },
            { "layerIndex": 0, "type": "gradient", "value": "linear-gradient(90deg, #111 0%, #333 100%)", "opacity": 1 }
        ],
        "controls": [
            { "paramKey": "gain", "bindingType": "parameter", "type": "knob", "position": { "x": 900.5, "y": 700 },
              "style": { "knobDiameter": 96, "knobImage": { "mode": "rotate", "imageId": "k", "future": true } } },
            { "paramKey": "__resource__:primary:0", "bindingType": "resource", "type": "dropdown",
              "position": { "x": 10, "y": 20 } }
        ],
        "overlays": [{ "id": "o", "position": { "x": 1, "y": 2 }, "size": { "width": 30, "height": 40 },
                       "style": { "toggleBypassOnClick": true } }],
        "textLabels": [{ "id": "t", "text": "Hi", "position": { "x": 5, "y": 6 }, "fontFamily": "Oswald" }],
        "thumbnailDataUrl": "data:image/png;base64,AA==",
        "defaultControlsPanels": false,
        "somethingNew": { "keep": [1, 2, 3] }
    })
}

fn opened(doc: &Value) -> AppState {
    let mut s = AppState::for_tests();
    open_draft(&mut s, doc.clone(), str_at(doc, "/blendId"), false);
    s
}

fn typed(s: &mut AppState, key: &str, was: &str, now: &str, ptr: &'static str) {
    s.layout_designer.fields.insert(
        key.to_string(),
        crate::app_state::LayoutField {
            edit: TextEdit::new(now),
            was: was.to_string(),
            commit: std::rc::Rc::new(move |s, text| {
                let text = json!(text);
                edit(s, "", move |doc| put(doc, ptr, Some(text)));
            }),
        },
    );
}

#[test]
fn opening_changes_nothing() {
    let v = stored();
    let s = opened(&v);
    assert_eq!(s.layout_designer.doc, v);
    assert!(!draft_changed(&s.layout_designer));
    let bare = json!({
        "effectType": "fx", "layoutId": "a", "name": "A", "dimensions": { "width": 2000, "height": 150 },
        "scaling": { "maxScale": 3 }, "controlShadow": { "angle": 20 }, "useDefaultControls": true
    });
    assert_eq!(opened(&bare).layout_designer.doc, bare);
}

/// Every layout in `LAYOUTS_JSON` (an array of them) must come through opening, a nudge and an undo,
/// and the stamp of a save, with nothing else changed. Run by hand on a copy of real layouts.
#[test]
fn real_layouts_come_through_unchanged() {
    let Ok(path) = std::env::var("LAYOUTS_JSON") else {
        return;
    };
    let all: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(!all.is_empty());

    for v in &all {
        let mut s = opened(v);
        assert_eq!(&s.layout_designer.doc, v, "{}", v["name"]);

        if list_len(v, "controls") > 0 {
            select(&mut s, LayoutPick::Control(0));
            nudge_selected(&mut s, 0.0, -1.0);
            step_ld_undo(&mut s, false);
        }

        assert!(!draft_changed(&s.layout_designer), "{}", v["name"]);
        let mut saved = stamped(s.layout_designer.doc.clone(), "now");
        let mut want = v.clone();

        // A save writes these three itself.
        for key in ["modifiedAt", "version", "requires"] {
            put(&mut saved, &format!("/{key}"), None);
            put(&mut want, &format!("/{key}"), None);
        }

        assert_eq!(saved, want, "{}", v["name"]);
    }

    println!("{} layouts compared", all.len());
}

#[test]
fn an_edit_writes_only_itself() {
    let v = stored();
    let mut s = opened(&v);
    edit(&mut s, "", |doc| {
        put(doc, "/controls/0/style/labelPosition", Some(json!("left")))
    });
    edit(&mut s, "", |doc| put(doc, "/overlays/0/size/width", Some(num(48.0))));
    edit(&mut s, "", |doc| {
        put_in_part(doc, "/scaling", "mode", Some(json!("fit")))
    });
    let mut want = v.clone();
    want["controls"][0]["style"]["labelPosition"] = json!("left");
    want["overlays"][0]["size"]["width"] = json!(48);
    want["scaling"] = json!({ "mode": "fit" });
    assert_eq!(s.layout_designer.doc, want);
    // An object that holds nothing any more goes.
    edit(&mut s, "", |doc| put_in_part(doc, "/scaling", "mode", None));
    assert!(s.layout_designer.doc.get("scaling").is_none());
    // Nothing is made just to remove something from it.
    edit(&mut s, "", |doc| put(doc, "/switchImage/strip/imageId", None));
    assert!(s.layout_designer.doc.get("switchImage").is_none());
}

#[test]
fn undo_and_the_unsaved_check_cover_every_edit() {
    let v = stored();
    let mut s = opened(&v);
    let edits: [(&str, Value); 6] = [
        ("/name", json!("Other")),
        ("/dimensions", json!({ "width": 400, "height": 300 })),
        ("/backgrounds/0/opacity", json!(0.5)),
        ("/controls/0/style/hideLabel", json!(true)),
        ("/gridSize", json!(16)),
        ("/textLabels/0/text", json!("Bye")),
    ];

    for (ptr, value) in &edits {
        edit(&mut s, "", |doc| put(doc, ptr, Some(value.clone())));
        assert!(draft_changed(&s.layout_designer), "{ptr}");
        step_ld_undo(&mut s, false);
        assert!(!draft_changed(&s.layout_designer), "{ptr}");
        step_ld_undo(&mut s, true);
        assert_eq!(s.layout_designer.doc.pointer(ptr), Some(value));
        step_ld_undo(&mut s, false);
    }

    assert_eq!(s.layout_designer.doc, v);
    // An edit that changes nothing is no step.
    edit(&mut s, "", |doc| put(doc, "/name", Some(json!("Pedal"))));
    assert!(s.layout_designer.undo.is_empty());
}

#[test]
fn what_is_still_being_typed_counts_and_is_saved() {
    let mut s = opened(&stored());
    typed(&mut s, "name", "Pedal", "Pedal 2", "/name");
    assert!(draft_changed(&s.layout_designer));
    commit_fields(&mut s);
    assert_eq!(s.layout_designer.doc["name"], "Pedal 2");
    typed(&mut s, "name", "Pedal 2", "Pedal 2", "/name");
    commit_fields(&mut s);
    assert_eq!(s.layout_designer.undo.len(), 1);
}

#[test]
fn a_run_of_one_edit_is_one_step_and_so_is_a_drag() {
    let mut s = opened(&stored());
    select(&mut s, LayoutPick::Overlay(0));

    for _ in 0..5 {
        nudge_selected(&mut s, 1.0, 0.0);
    }

    assert_eq!(
        s.layout_designer.doc["overlays"][0]["position"],
        json!({ "x": 6, "y": 2 })
    );
    assert_eq!(s.layout_designer.undo.len(), 1);
    // A press that goes nowhere is a click, and must not cost the redo steps.
    step_ld_undo(&mut s, false);
    begin_drag(&mut s, LayoutPick::Overlay(0));
    end_drag(&mut s.layout_designer, false);
    assert_eq!(s.layout_designer.redo.len(), 1);
    begin_drag(&mut s, LayoutPick::Overlay(0));
    put(&mut s.layout_designer.doc, "/overlays/0/position/x", Some(json!(64)));
    end_drag(&mut s.layout_designer, true);
    assert!(!draft_changed(&s.layout_designer));
}

#[test]
fn removed_elements_stay_removed_and_undo_brings_them_back() {
    let v = stored();
    let mut s = opened(&v);
    select(&mut s, LayoutPick::Control(1));
    remove_selected(&mut s);
    assert_eq!(list_len(&s.layout_designer.doc, "controls"), 1);
    assert_eq!(s.layout_designer.selected, LayoutPick::Layout);
    step_ld_undo(&mut s, false);
    assert_eq!(s.layout_designer.doc, v);
}

#[test]
fn an_import_is_a_draft_and_never_saves_itself() {
    let mut s = opened(&stored());
    let imported = json!({ "effectType": "other", "layoutId": "x", "name": "In", "controls": [], "gridSize": 4 });
    load_imported_layout_into_designer(&mut s, "", "", imported.clone());
    let doc = &s.layout_designer.doc;
    assert_eq!(
        (&doc["effectType"], &doc["layoutId"], &doc["name"]),
        (&json!("fx"), &json!("layout-1"), &json!("Pedal"))
    );
    assert_eq!(doc["gridSize"], 4);
    assert!(doc.get("somethingNew").is_none() && !s.layout_designer.saving);
    step_ld_undo(&mut s, false);
    assert_eq!(s.layout_designer.doc, stored());

    let mut s = AppState::for_tests();
    load_imported_layout_into_designer(&mut s, "", "", imported);
    let ld = &s.layout_designer;
    assert!(ld.open && !ld.saving && draft_changed(ld));
    assert_eq!(ld.doc["name"], "In");
}

#[test]
fn background_layers_are_two_at_most_and_put_in_order_when_they_are_not() {
    let mut doc = json!({ "backgrounds": [{ "layerIndex": 5, "value": "b" }, { "layerIndex": 1, "value": "a" }, 3] });
    normalise(&mut doc);
    assert_eq!(
        doc["backgrounds"],
        json!([{ "layerIndex": 0, "value": "a" }, { "layerIndex": 1, "value": "b" }])
    );
    assert_eq!(free_background_layer(&doc), None);
    assert_eq!(
        free_background_layer(&json!({ "backgrounds": [{ "layerIndex": 0 }] })),
        Some(1)
    );
    assert_eq!(free_background_layer(&json!({})), Some(0));
}

#[test]
fn a_new_layout_is_laid_out_as_the_web_view_lays_one_out() {
    let params: Vec<LayoutParam> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|k| LayoutParam {
            key: k.to_string(),
            name: k.to_uppercase(),
            unit: if *k == "e" { "toggle" } else { "dB" }.into(),
        })
        .collect();
    let doc = default_layout(&params, "fx");
    assert_eq!(doc["dimensions"], json!({ "width": 400, "height": 280 }));
    assert_eq!(doc["controls"][3]["position"], json!({ "x": 280, "y": 64 }));
    assert_eq!(doc["controls"][4]["position"], json!({ "x": 40, "y": 144 }));
    assert_eq!(doc["controls"][4]["type"], "toggle");
    assert_eq!(doc["controls"][0]["style"]["labelPosition"], "top");

    let mut kept = stored();
    kept["blendId"] = json!("b1");
    let reset = reset_draft(&kept, &params);
    assert_eq!(
        (&reset["layoutId"], &reset["name"], &reset["blendId"]),
        (&json!("layout-1"), &json!("Pedal"), &json!("b1"))
    );
    assert!(reset.get("somethingNew").is_none());
}

#[test]
fn a_slot_is_written_as_the_web_view_writes_one() {
    let slot = LayoutResourceSlot {
        key: "__resource__:cab b:1".into(),
        name: "Cab B".into(),
        resource_type: "ir".into(),
        index: 1,
        exposed_id: "cab b".into(),
    };
    let c = new_resource_control(&slot, 8.0, 16.0);
    assert!(is_resource_control(&c));
    assert_eq!(
        (&c["exposedResourceId"], &c["resourceIndex"]),
        (&json!("cab b"), &json!(1))
    );
    assert_eq!(c["labelOverride"], "Cab B");
}

#[test]
fn a_typed_size_is_kept_to_the_grid_and_the_range() {
    let mut doc = stored();
    set_dimension(&mut doc, "width", Some(501.0));
    assert_eq!(doc["dimensions"], json!({ "width": 504, "height": 768 }));
    set_dimension(&mut doc, "height", Some(9.0));
    assert_eq!(doc["dimensions"]["height"], 152);
    set_dimension(&mut doc, "width", None);
    assert_eq!(doc["dimensions"]["width"], 400);
}

/// An app whose open preset has one effect, `fx`, and a rule that gives it the standard controls.
fn with_effect() -> (AppState, crate::model::GraphNode) {
    let mut s = AppState::for_tests();
    let node = crate::model::GraphNode {
        id: "n1".into(),
        node_type: "fx".into(),
        ..Default::default()
    };
    let mut preset = crate::model::Preset::default();
    preset.graph.nodes.push(node.clone());
    s.client.active_preset = Some(preset);
    s.client.active_preset_id = "p1".into();
    s.selected_node_id = "n1".into();
    let hides = LayoutPreferenceRule {
        preset_id: "p1".into(),
        ..LayoutPreferenceRule::new("fx", "preset", STANDARD_LAYOUT_ID)
    };
    store_rules(&mut s, &[hides]);
    (s, node)
}

#[test]
fn an_effect_shows_the_layout_saved_from_it_until_that_is_deleted() {
    let (mut s, node) = with_effect();
    crate::ui::designers::open_layout_designer_from(&mut s, &node, "", false);
    let id = str_at(&s.layout_designer.doc, "/layoutId").to_string();
    show_saved_layout(&mut s, &id);
    let rules = stored_rules(&s);
    assert_eq!(rules.len(), 1);
    assert_eq!(
        (rules[0].scope.as_str(), rules[0].layout_id.as_str()),
        ("preset", id.as_str())
    );

    forget_layout(&mut s, "another");
    assert_eq!(stored_rules(&s).len(), 1);
    forget_layout(&mut s, &id);
    assert!(stored_rules(&s).is_empty());
}

#[test]
fn a_layout_saved_from_a_list_changes_no_choice() {
    let (mut s, node) = with_effect();
    // What an earlier opening left is not kept.
    crate::ui::designers::open_layout_designer_from(&mut s, &node, "", false);
    crate::ui::designers::open_layout_designer_for(&mut s, "fx", "", "", "");
    show_saved_layout(&mut s, "new");
    assert_eq!(stored_rules(&s)[0].layout_id, STANDARD_LAYOUT_ID);
}

#[test]
fn an_import_from_the_picker_is_for_the_effect_it_was_opened_on() {
    let imported = |kind: &str| json!({ "effectType": kind, "layoutId": "x", "name": "In", "controls": [] });

    for (kind, picker, shown) in [("fx", true, true), ("other", true, false), ("fx", false, false)] {
        let (mut s, _) = with_effect();
        s.layout_picker_open = picker;
        load_imported_layout_into_designer(&mut s, "", "", imported(kind));
        assert!(s.layout_designer.open);
        assert_eq!(s.layout_designer.shown_on.is_some(), shown, "{kind} {picker}");
    }
}
