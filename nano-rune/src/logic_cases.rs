//! The answers all three UIs must agree on (`core/ui/data/logic-cases.json`), as Rune gives them.
//! The web UI's are checked by `core/ui/tests/logicCases.test.ts` and Nano Q's by
//! `core/tests/LogicCasesTests.cpp`. Rune has no suggested tags, settings flyout values or
//! Practice Tool fader text of its own, so it skips those cases.

use std::cmp::Ordering;

use serde_json::Value;

use crate::app_state::preset_list::{preset_matches, search_words, sort_presets};
use crate::app_state::{offered_preset_tags, save_folder_choices, stomp_pads};
use crate::blend_mix::{select_blend_mix, sweep_position};
use crate::chain_layout::chain_order;
use crate::layout_rules::{custom_layout_for, parse_preference_rules};
use crate::layouts::parse_layout_library;
use crate::model::{
    EffectParamInfo, GUID_MIXER, GUID_SPLITTER, GraphEdge, GraphNode, INPUT_NODE_ID, OUTPUT_NODE_ID, PresetSummary,
    SignalGraph, format_param_value,
};
use crate::model_ext::{
    BlendModelMapping, InputModeState, IntonationFret, IntonationQuality, PresetFolder, format_intonation_cents,
    fret_reading, intonation_advice, normalise_licence_id, setlist_pad_count, string_advice,
};
use crate::name_order::compare_names;
use crate::preset_copy_name::suggest_copy_name;
use crate::saved_filters;
use crate::ui::library::row::is_factory_provider;
use crate::ui::tones_t3k::format_compact_count;

fn shared(section: &str) -> Value {
    let all: Value =
        serde_json::from_str(include_str!("../../core/ui/data/logic-cases.json")).expect("logic-cases.json");
    section.split('/').fold(&all, |at, key| &at[key]).clone()
}

fn cases(section: &str) -> Vec<Value> {
    match shared(section) {
        Value::Array(found) => found,
        _ => panic!("no cases for {section}"),
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

#[test]
fn the_recorder_names_its_input_as_the_other_uis_do() {
    for case in cases("recorderInput") {
        let mode = InputModeState {
            mode: text(&case["mode"]).to_string(),
            effective_mode: text(&case["effectiveMode"]).to_string(),
            host_controlled: case["hostControlled"] == true,
            ..Default::default()
        };
        assert_eq!(mode.heard(), text(&case["hears"]), "{case}");
    }
}

#[test]
fn a_copy_gets_the_shared_name() {
    for case in cases("suggestedNames") {
        let taken = case[1].as_array().unwrap().iter().map(text);
        assert_eq!(suggest_copy_name(text(&case[0]), taken), text(&case[2]), "{case}");
    }
}

#[test]
fn what_comes_with_the_app_is_told_by_its_provider() {
    for case in cases("factoryProviders") {
        assert_eq!(is_factory_provider(text(&case[0])), case[1] == true, "{case}");
    }
}

#[test]
fn names_list_in_the_shared_order() {
    for case in cases("names") {
        let (a, b) = (text(&case[0]), text(&case[1]));
        let order = case[2].as_i64().unwrap().cmp(&0);
        assert_eq!(compare_names(a, b), order, "{a:?} against {b:?}");
        assert_eq!(compare_names(b, a), order.reverse(), "{b:?} against {a:?}");
    }

    assert_eq!(compare_names("a", "A"), Ordering::Equal);
}

#[test]
fn a_preset_list_offers_the_tags_that_find_something() {
    let strings = |v: &Value| -> Vec<String> {
        let all = v.as_array().expect("a list");
        all.iter().map(|x| text(x).to_string()).collect()
    };

    for case in cases("presetTagFilter") {
        let presets: Vec<PresetSummary> = case["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tags| PresetSummary {
                tags: strings(tags),
                ..Default::default()
            })
            .collect();
        let chosen = strings(&case["chosen"]).into_iter().collect();
        let offers: Vec<(String, usize)> = serde_json::from_value(case["offers"].clone()).expect("tags with counts");
        assert_eq!(offered_preset_tags(&presets, &chosen), offers, "{}", case["name"]);
    }
}

#[test]
fn a_preset_is_found_by_what_is_in_it() {
    let given = shared("presetSearch/preset");
    let names = |v: &Value| -> Vec<String> { v.as_array().unwrap().iter().map(|x| text(x).to_string()).collect() };
    let preset = PresetSummary {
        name: text(&given["name"]).to_string(),
        description: text(&given["description"]).to_string(),
        tags: names(&given["tags"]),
        contents: names(&given["contents"]),
        ..Default::default()
    };

    for case in cases("presetSearch/cases") {
        let words = search_words(text(&case["query"]));
        let found = preset_matches(&preset, text(&given["folder"]), &words);
        assert_eq!(Value::from(found), case["finds"], "{}", case["query"]);
    }
}

#[test]
fn a_preset_list_is_in_the_order_chosen() {
    for case in cases("presetSort") {
        let given = case["presets"].as_array().unwrap();
        let presets: Vec<PresetSummary> = given
            .iter()
            .map(|p| PresetSummary {
                id: text(&p[0]).to_string(),
                name: text(&p[1]).to_string(),
                ..Default::default()
            })
            .collect();
        let ratings = given
            .iter()
            .map(|p| (text(&p[0]).to_string(), number(&p[2]) as i32))
            .collect();
        let mut list: Vec<&PresetSummary> = presets.iter().collect();
        let by_rating = text(&case["sort"]) == "rating";
        sort_presets(&mut list, by_rating, case["recents"] == true, &ratings);
        let ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(Value::from(ids), case["order"], "{}", case["name"]);
    }
}

#[test]
fn the_save_dialog_offers_the_players_folders() {
    fn folders(of: &Value) -> Vec<PresetFolder> {
        let list = of.as_array().map(Vec::as_slice).unwrap_or_default();
        list.iter()
            .map(|f| PresetFolder {
                id: text(&f["id"]).to_string(),
                name: text(&f["name"]).to_string(),
                preset_ids: f["presetIds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| text(p).to_string())
                    .collect(),
                children: folders(&f["children"]),
                ..Default::default()
            })
            .collect()
    }

    let tree = folders(&Value::Array(cases("saveFolders/tree")));

    for case in cases("saveFolders/cases") {
        let found = save_folder_choices(&tree, case["presetId"].as_str(), text(&case["last"]));
        let offers: Vec<Value> = found
            .folders
            .iter()
            .map(|(id, _, depth)| serde_json::json!([id, depth]))
            .collect();
        assert_eq!(Value::Array(offers), case["offers"], "{}", case["name"]);
        assert_eq!(found.selected, text(&case["selected"]), "{}", case["name"]);
    }
}

#[test]
fn values_read_as_in_the_other_uis() {
    for case in cases("paramValues") {
        let param = EffectParamInfo {
            unit: text(&case["unit"]).to_string(),
            min_value: number(&case["min"]),
            max_value: number(&case["max"]),
            step: number(&case["step"]),
            log_taper: case["logTaper"].as_bool().unwrap_or(false),
            labels: case["labels"]
                .as_array()
                .map(|l| l.iter().map(|v| text(v).to_string()).collect())
                .unwrap_or_default(),
            ..Default::default()
        };
        assert_eq!(
            format_param_value(&param, number(&case["value"])),
            text(&case["text"]),
            "{case}"
        );
    }
}

#[test]
fn licences_and_counts_read_alike() {
    for case in cases("licences") {
        assert_eq!(normalise_licence_id(text(&case[0])), text(&case[1]));
    }

    for case in cases("counts") {
        assert_eq!(format_compact_count(case[0].as_i64().unwrap()), text(&case[1]));
    }
}

#[test]
fn intonation_gives_the_same_verdicts() {
    for case in cases("intonation/quality") {
        let name = format!("{:?}", IntonationQuality::from_cents(number(&case[0]))).to_lowercase();
        assert_eq!(name, text(&case[1]), "{case}");
    }

    for case in cases("intonation/fret") {
        let read = fret_reading(number(&case["open"]), number(&case["heard"]));
        assert_eq!(read.as_ref().map(|r| r.fret as i64), case["fret"].as_i64(), "{case}");

        if let Some(read) = read {
            assert!((read.cents - number(&case["cents"])).abs() < 0.005, "{case}");
        }
    }

    for case in cases("intonation/cents") {
        assert_eq!(format_intonation_cents(number(&case[0])), text(&case[1]));
    }

    for case in cases("intonation/advice") {
        assert_eq!(
            intonation_advice(number(&case[0]) as i32, number(&case[1])),
            text(&case[2]),
            "{case}"
        );
    }

    for case in cases("intonation/string") {
        let frets: Vec<IntonationFret> = case["frets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let cents = number(&f["cents"]);
                IntonationFret {
                    fret: number(&f["fret"]) as i32,
                    cents,
                    quality: IntonationQuality::from_cents(cents),
                }
            })
            .collect();
        let says: Vec<&str> = case["says"].as_array().unwrap().iter().map(text).collect();
        assert_eq!(string_advice(&frets), says, "{case}");
    }
}

#[test]
fn a_setlist_shows_the_pads_the_other_uis_show() {
    for case in cases("setlistPadCount") {
        let slots: Vec<String> = serde_json::from_value(case["slots"].clone()).unwrap();
        let chosen = case["chosen"].as_u64().map(|n| n as usize);
        assert_eq!(
            setlist_pad_count(chosen, &slots) as u64,
            case["pads"],
            "{}",
            case["name"]
        );
    }
}

#[test]
fn a_chain_runs_in_the_same_order() {
    for case in cases("chainOrder") {
        let node = |id: &str, kind: &str| GraphNode {
            id: id.into(),
            node_type: kind.into(),
            ..Default::default()
        };
        let nodes: Vec<&str> = case["nodes"].as_array().unwrap().iter().map(text).collect();
        let mut graph = SignalGraph::default();
        graph.nodes.push(node(INPUT_NODE_ID, "input"));
        graph.nodes.push(node(OUTPUT_NODE_ID, "output"));

        if let (Some(splitter), Some(mixer)) = (case["splitter"].as_str(), case["mixer"].as_str()) {
            graph.nodes.push(node(splitter, GUID_SPLITTER));
            graph.nodes.push(node(mixer, GUID_MIXER));
        }

        graph.nodes.extend(nodes.iter().map(|id| node(id, id)));
        graph.edges = case["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| GraphEdge {
                from: text(&e[0]).into(),
                to: text(&e[1]).into(),
                from_port: e[2].as_i64().unwrap() as _,
                ..Default::default()
            })
            .collect();
        let found: Vec<String> = chain_order(&graph)
            .into_iter()
            .filter(|id| nodes.contains(&id.as_str()))
            .collect();
        assert_eq!(serde_json::json!(found), case["order"], "{}", case["name"]);
    }
}

#[test]
fn a_chain_has_the_same_stomps() {
    for case in cases("stomps") {
        let nodes: Vec<(String, String, bool)> = case["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| (text(&n["id"]).into(), text(&n["category"]).into(), n["enabled"] == true))
            .collect();
        let found: Vec<Value> = stomp_pads(&nodes)
            .into_iter()
            .map(|s| serde_json::json!({ "id": s.id, "name": s.name, "on": s.on, "nodeIds": s.node_ids }))
            .collect();
        assert_eq!(Value::Array(found), case["stomps"], "{}", case["name"]);
    }
}

#[test]
fn a_custom_layout_is_the_same_one() {
    let node = GraphNode {
        node_type: "amp".into(),
        config: [("blendId".to_string(), "b1".to_string())].into_iter().collect(),
        ..Default::default()
    };

    for case in cases("customLayout/cases") {
        let layouts: serde_json::Map<String, Value> = case["layouts"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, ids)| {
                let ids = ids.as_array().unwrap().iter();
                (
                    key.clone(),
                    ids.map(|id| serde_json::json!({ "layoutId": id, "layout": {} }))
                        .collect(),
                )
            })
            .collect();
        let lib = parse_layout_library(&serde_json::json!({ "byEffectType": layouts, "defaults": case["defaults"] }));
        let rules = parse_preference_rules(Some(&case["rules"]));
        let found = custom_layout_for(&lib, &rules, &node, "vox ac30 top boost", "p1");
        assert_eq!(
            serde_json::json!(found.map(|e| &e.layout_id)),
            case["uses"],
            "{}",
            case["name"]
        );
    }
}

#[test]
fn saved_filters_are_kept_in_the_shared_format() {
    for case in cases("savedFilters") {
        let filters = saved_filters::parse(Some(&case["setting"]));
        assert_eq!(saved_filters::to_setting(&filters), case["reads"]);
        let says: Vec<String> = filters.iter().map(|f| f.filter.describe()).collect();
        assert_eq!(Value::from(says), case["says"]);
    }
}

#[test]
fn a_blend_plays_what_the_engine_plays() {
    for case in cases("blendMix") {
        let given = case["mappings"].as_array().unwrap();
        let mappings: Vec<BlendModelMapping> = given
            .iter()
            .enumerate()
            .map(|(index, m)| {
                let parameters = serde_json::from_value(m["parameters"].clone()).unwrap_or_default();
                let parameter_id = text(&m["parameterId"]).to_string();
                BlendModelMapping {
                    parameter_value: sweep_position(
                        m["parameterValue"].as_f64(),
                        &parameter_id,
                        &parameters,
                        index,
                        given.len(),
                    ),
                    parameter_id,
                    parameters,
                    ..Default::default()
                }
            })
            .collect();
        let target = serde_json::from_value(case["target"].clone()).unwrap();
        let plays: Vec<(i64, i64)> = select_blend_mix(&mappings, &target, number(&case["blend"]), case["snap"] == true)
            .into_iter()
            .map(|(index, share)| (index as i64, (share * 100.0).round() as i64))
            .collect();
        let wanted: Vec<(i64, i64)> = case["plays"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
            .collect();
        assert_eq!(plays, wanted, "{}", case["name"]);
    }
}
