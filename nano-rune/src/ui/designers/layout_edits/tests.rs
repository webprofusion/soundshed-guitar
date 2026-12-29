use super::*;
use crate::app_state::LayoutField;

/// A layout with one or two of everything on it.
fn stored() -> Value {
    json!({
        "effectType": "fx", "layoutId": "layout-1", "name": "Pedal",
        "dimensions": { "width": 1064, "height": 768 },
        "backgrounds": [
            { "layerIndex": 1, "type": "image", "value": "art", "opacity": 0.9 },
            { "layerIndex": 0, "type": "color", "value": "#111111", "opacity": 1 }
        ],
        "controls": [
            { "paramKey": "gain", "position": { "x": 900.5, "y": 700 }, "style": { "future": true } },
            { "paramKey": "level", "position": { "x": 10, "y": 20 } }
        ],
        "overlays": [{ "id": "o", "position": { "x": 1, "y": 2 }, "size": { "width": 30, "height": 40 } }],
        "textLabels": [{ "id": "t", "text": "Hi", "position": { "x": 5, "y": 6 } }]
    })
}

fn opened(doc: &Value) -> AppState {
    let mut s = AppState::for_tests();
    open_draft(&mut s, doc.clone(), "", false);
    s
}

fn typed(s: &mut AppState, key: &str, was: &str, now: &str, ptr: &'static str) {
    s.layout_designer.fields.insert(
        key.to_string(),
        LayoutField {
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
fn undo_keeps_what_is_picked_while_it_is_there() {
    let mut s = opened(&stored());
    select(&mut s, LayoutPick::Control(1));
    nudge_selected(&mut s, 1.0, 0.0);
    // Another control taken away before it changes its place in the list.
    edit(&mut s, "", |doc| {
        list_mut(doc, "controls").unwrap().remove(0);
    });
    s.layout_designer.selected = LayoutPick::Control(0);
    step_ld_undo(&mut s, false);
    assert_eq!(s.layout_designer.selected, LayoutPick::Control(1));
    step_ld_undo(&mut s, true);
    assert_eq!(s.layout_designer.selected, LayoutPick::Control(0));

    let label = json!({ "id": "new", "text": "New", "position": { "x": 0, "y": 0 } });
    add_element(&mut s, "textLabels", label);
    assert_eq!(s.layout_designer.selected, LayoutPick::Label(1));
    step_ld_undo(&mut s, false);
    assert_eq!(s.layout_designer.selected, LayoutPick::Layout);
}

#[test]
fn another_property_or_element_is_another_step() {
    let mut s = opened(&stored());
    let set = |s: &mut AppState, ptr: &'static str, v: i32| edit(s, ptr, move |doc| put(doc, ptr, Some(json!(v))));
    set(&mut s, "/gridSize", 9);
    set(&mut s, "/gridSize", 10);
    assert_eq!(s.layout_designer.undo.len(), 1);
    set(&mut s, "/controlFontSize", 12);
    set(&mut s, "/gridSize", 11);
    assert_eq!(s.layout_designer.undo.len(), 3);

    for pick in [LayoutPick::Control(0), LayoutPick::Control(1)] {
        select(&mut s, pick);
        nudge_selected(&mut s, 0.0, 1.0);
        nudge_selected(&mut s, 0.0, 1.0);
    }

    assert_eq!(s.layout_designer.undo.len(), 5);

    for i in 0..80 {
        edit(&mut s, "", |doc| put(doc, "/gridSize", Some(json!(i + 20))));
    }

    assert_eq!(s.layout_designer.undo.len(), 50);
}

#[test]
fn an_element_changes_places_with_the_next_of_its_kind() {
    let mut s = opened(&stored());
    select(&mut s, LayoutPick::Control(0));
    s.layout_designer.sizes.insert(LayoutPick::Control(0), [60.0, 60.0]);
    restack_selected(&mut s, false);
    assert!(s.layout_designer.undo.is_empty());
    restack_selected(&mut s, true);
    assert_eq!(s.layout_designer.selected, LayoutPick::Control(1));
    assert_eq!(s.layout_designer.doc["controls"][1]["paramKey"], "gain");
    assert_eq!(s.layout_designer.sizes[&LayoutPick::Control(1)], [60.0, 60.0]);
    assert!(!can_restack(&s.layout_designer.doc, LayoutPick::Control(1), true));

    // The two backgrounds change layers.
    select(&mut s, LayoutPick::Background(1));
    assert!(!can_restack(&s.layout_designer.doc, LayoutPick::Background(1), false));
    restack_selected(&mut s, true);
    let layers: Vec<i64> = (0..2)
        .map(|i| s.layout_designer.doc["backgrounds"][i]["layerIndex"].as_i64().unwrap())
        .collect();
    assert_eq!(layers, [0, 1]);
}

#[test]
fn moving_stops_at_the_edge_the_drawn_size_reaches() {
    let mut s = opened(&stored());
    let pick = LayoutPick::Control(0);
    select(&mut s, pick);
    s.layout_designer.sizes.insert(pick, [100.0, 50.0]);
    let at = |s: &AppState| position(&s.layout_designer.doc, pick);

    for _ in 0..20 {
        nudge_selected(&mut s, 8.0, 8.0);
    }

    assert_eq!(at(&s), [964.0, 718.0]);
    align_selected(&mut s, "center");
    align_selected(&mut s, "top");
    assert_eq!(at(&s), [482.0, 0.0]);
}

#[test]
fn a_text_edited_in_place_is_kept_unless_it_is_empty() {
    let mut s = opened(&stored());
    s.layout_designer.label_edit = Some((0, TextEdit::new("  ")));
    commit_label_edit(&mut s);
    assert_eq!(s.layout_designer.doc, stored());
    s.layout_designer.label_edit = Some((0, TextEdit::new("Hello ")));
    assert!(draft_changed(&s.layout_designer));
    commit_fields(&mut s);
    assert_eq!(s.layout_designer.doc["textLabels"][0]["text"], "Hello");
}
