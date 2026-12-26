use super::*;

fn library(id: &str) -> Option<ModelFacts> {
    let model = |name: &str, gear: &str, tone: &str| {
        Some(ModelFacts {
            name: name.to_string(),
            gear: gear.to_string(),
            arch: "",
            tone: (!tone.is_empty()).then(|| (tone.to_string(), format!("Pack {tone}"))),
        })
    };

    match id {
        "g2" => model("Alpha G2 B5", "amp", "7"),
        "g5" => model("Alpha G5 B5", "amp", "7"),
        "g8" => model("Alpha G8 B5", "amp", "7"),
        "bite2" => model("Omega - Omega-Bite Gain 2", "amp", ""),
        "growl2" => model("Omega - Omega-Growl Gain 2", "amp", ""),
        "drive" => model("Drive 3 Tone 6", "pedal", ""),
        "plain" => model("Plain", "outboard", ""),
        _ => None,
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn names_give_values_as_the_webview_reads_them() {
    assert_eq!(value_in_name("Amp G7 T3", "gain"), Some(0.7));
    assert_eq!(value_in_name("amp gain 10", "gain"), Some(1.0));
    assert_eq!(value_in_name("x_g5_y", "gain"), Some(0.5));
    assert_eq!(value_in_name("Mid -2", "middle"), Some(-0.2));
    assert_eq!(value_in_name("G12", "gain"), None);
    assert_eq!(value_in_name("G123", "gain"), None);
    assert_eq!(value_in_name("Big5", "gain"), None);
    assert_eq!(value_in_name("G5a", "gain"), None);
    assert_eq!(value_in_name("Treb 4", "treble"), Some(0.4));
    assert_eq!(value_in_name("G5", "custom_a"), None);
    assert_eq!(name_without_params("Alpha-BITE G7 T3 -"), "Alpha-BITE");
}

#[test]
fn the_first_models_choose_the_parameters_that_differ() {
    let mut b = BlendEditData::default();
    assert_eq!(b.add_models(&ids(&["g8", "g2", "g2", "g5"]), &library), 3);
    assert_eq!(b.params, ["gain"]);
    assert!(!b.sweep);
    assert_eq!(
        b.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["g2", "g5", "g8"]
    );
    assert_eq!(b.add_models(&ids(&["g8"]), &library), 0);

    let mut b = BlendEditData::default();
    b.add_models(&ids(&["plain", "drive"]), &library);
    assert!(b.sweep);
    b.set_sweep(false, &library);
    assert_eq!(b.params, ["gain"]);
}

#[test]
fn a_sweep_is_saved_without_parameters_and_comes_back_a_sweep() {
    let mut b = BlendEditData {
        id: "b".into(),
        name: " Mine ".into(),
        ..Default::default()
    };
    b.add_models(&ids(&["g2", "g5"]), &library);
    b.rows[1].trim_db = -1.5;
    b.set_sweep(true, &library);
    let saved = b.to_json(&library);
    assert_eq!(saved["parameters"], json!([]));
    assert_eq!(
        saved["modelMappings"],
        json!([{ "id": "g2" }, { "id": "g5", "levelTrimDb": -1.5 }])
    );
    assert_eq!(saved["name"], "Mine");
    assert!(BlendEditData::from_json(&saved, &library).sweep);
    // The values are still there when the axis goes back.
    b.set_sweep(false, &library);
    assert_eq!(
        b.to_json(&library)["modelMappings"][1]["parameters"],
        json!({ "gain": 0.5 })
    );
}

#[test]
fn a_save_keeps_what_the_editor_does_not_show() {
    let stored = json!({
        "id": "b", "name": "Mine", "category": "amp", "blendMode": "snap", "parameters": ["gain"],
        "models": ["g2", "g5"], "toneGroupId": "7", "toneGroupTitle": "Pack 7", "somethingNew": [1],
        "modelMappings": [
            { "id": "g2", "parameterId": "gain", "parameterValue": 0.2, "parameters": { "gain": 0.2 }, "note": "x" },
            { "id": "g5", "parameterId": "gain", "parameterValue": 0.5, "parameters": { "gain": 0.5 }, "levelTrimDb": 2.0 }
        ]
    });
    assert_eq!(BlendEditData::from_json(&stored, &library).to_json(&library), stored);
    // A blend whose models left the library keeps its category and pack.
    let gone = |_: &str| None;
    assert_eq!(BlendEditData::from_json(&stored, &gone).to_json(&gone), stored);
}

#[test]
fn a_draft_from_code_is_placed_by_its_models_names() {
    let draft = BlendDefinition {
        id: "new".into(),
        name: "New".into(),
        models: ids(&["g8", "g2"]),
        ..Default::default()
    };
    let b = BlendEditData::from_json(&blend_json(&draft), &library);
    assert_eq!(b.params, ["gain"]);
    assert_eq!(b.rows[0].id, "g2");
}

#[test]
fn shared_positions_warn_and_offer_the_split() {
    let mut b = BlendEditData {
        id: "b".into(),
        name: "Omega".into(),
        ..Default::default()
    };
    b.add_models(&ids(&["bite2", "growl2"]), &library);
    b.set_sweep(false, &library);
    let warnings = b.warnings(&library);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].1);
    let split = b.split_by_voicing(&library, || "n".into());
    assert_eq!(
        split
            .iter()
            .map(|b| (b.id.as_str(), b.name.as_str()))
            .collect::<Vec<_>>(),
        [("b", "Omega – Omega-Bite"), ("n", "Omega – Omega-Growl")]
    );
    assert_eq!(split[0].rows.len(), 1);
}

#[test]
fn one_model_alone_is_warned_of_but_an_empty_table_is_not() {
    let mut b = BlendEditData::default();
    assert!(b.warnings(&library).is_empty());
    b.add_models(&ids(&["g2"]), &library);
    let needs_two = (tr("blends.aBlendNeedsAtLeast").to_string(), false);
    assert!(b.warnings(&library).contains(&needs_two));
}

#[test]
fn levels_go_to_the_median_in_half_decibels() {
    let mut b = BlendEditData::default();
    b.add_models(&ids(&["g2", "g5", "g8", "plain"]), &library);
    b.rows[3].trim_db = 4.0;
    let known = |list: &[(&str, f64)]| list.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    assert_eq!(b.match_levels(&known(&[("g2", -20.0)])), 0);
    assert_eq!(
        b.match_levels(&known(&[("g2", -20.0), ("g5", -18.2), ("g8", -10.0)])),
        3
    );
    let trims: Vec<f64> = b.rows.iter().map(|r| r.trim_db).collect();
    assert_eq!(trims, [2.0, 0.0, -8.0, 4.0]);
}

/// Real blends, when `BLENDS_JSON` names a file with a list of them: opened and saved without a
/// change, each is the same but for the order of its models, which is the engine's own.
#[test]
fn stored_blends_come_back_as_they_were() {
    let Some(file) = std::env::var_os("BLENDS_JSON") else {
        return;
    };
    let stored: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let gone = |_: &str| None;
    let sorted = |blend: &Value| {
        // A number is the same number with and without a point.
        let words = blend.to_string().replace(".0,", ",").replace(".0}", "}");
        let mut blend: Value = serde_json::from_str(&words).unwrap();

        for list in ["models", "modelMappings"] {
            if let Some(list) = blend[list].as_array_mut() {
                list.sort_by_key(|m| m["id"].as_str().or(m.as_str()).unwrap_or("").to_string());
            }
        }

        blend
    };

    for blend in &stored {
        let mut saved = BlendEditData::from_json(blend, &gone).to_json(&gone);

        // Two things a save works out for the engine, as the web's does, where the blend has none.
        if blend["parameters"].is_null() {
            saved.as_object_mut().unwrap().remove("parameters");
        }

        for (i, m) in blend["modelMappings"].as_array().into_iter().flatten().enumerate() {
            if m["parameterId"].is_null() {
                let mut same = saved["modelMappings"].as_array_mut().unwrap().iter_mut();
                let m = same
                    .find(|s| s["id"] == m["id"])
                    .unwrap_or_else(|| panic!("model {i} is gone"));
                m.as_object_mut()
                    .unwrap()
                    .retain(|k, _| k != "parameterId" && k != "parameterValue");
            }
        }

        // One listed that no model has a value for goes, as it has no knob.
        let mut blend = blend.clone();
        let had = |p: &Value| {
            let mut models = saved["modelMappings"].as_array().unwrap().iter();
            models.any(|m| m["parameters"].get(p.as_str().unwrap()).is_some())
        };

        if let Some(params) = blend.get_mut("parameters").and_then(Value::as_array_mut) {
            params.retain(had);
        }

        assert_eq!(sorted(&saved), sorted(&blend), "{}", blend["name"]);
    }
}
