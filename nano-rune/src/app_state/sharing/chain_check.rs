//! Signal chain checks a preset must pass before it can be published, as the WebView's
//! `signalPath/chainValidation.ts`: no drive, amp, or model of one, after a cabinet.

use super::SavedPreset;
use crate::app_config::effect_guids as guid;
use crate::i18n::{tr, tr_args};
use crate::model::{ClientState, GraphNode, LibraryResource, ResourceRef, SignalGraph, canonical_effect_type};
use crate::protocol::parse_preset;
use serde_json::Value;
use std::collections::HashSet;

fn is_one_of(node: &GraphNode, types: &[&str]) -> bool {
    types.iter().any(|t| node.node_type.eq_ignore_ascii_case(t))
}

fn is_nam(node: &GraphNode) -> bool {
    is_one_of(
        node,
        &[
            guid::AMP_NAM,
            guid::AMP_NAM_OPTIMIZED,
            guid::AMP_NAM_BLEND,
            guid::FX_NAM,
        ],
    )
}

fn is_drive_or_amp(node: &GraphNode) -> bool {
    is_one_of(
        node,
        &[
            guid::OVERDRIVE,
            guid::DISTORTION,
            guid::MULTIBAND_DISTORTION,
            guid::FUZZ,
            guid::AMP_BUILTIN,
        ],
    )
}

fn library_row<'a>(client: &'a ClientState, kind: &str, r: &ResourceRef) -> Option<&'a LibraryResource> {
    if r.resource_id.is_empty() {
        return None;
    }

    client.resources.get(kind)?.iter().find(|row| row.id == r.resource_id)
}

/// What the preset itself saved about the node's resource (`source`), for one not in the library.
fn saved_source(raw_node: &Value, index: usize, key: &str) -> String {
    let resource = raw_node["resources"]
        .get(index)
        .filter(|r| r.is_object())
        .unwrap_or(if index == 0 {
            &raw_node["resource"]
        } else {
            &Value::Null
        });
    resource["source"][key].as_str().unwrap_or("").to_string()
}

fn lower(text: &str) -> String {
    text.trim().to_lowercase()
}

/// "pedal", "preamp", "amp", "full-rig", "studio", or "" when it is not known.
fn nam_class(client: &ClientState, node: &GraphNode, raw_node: &Value, index: usize) -> &'static str {
    let Some(resource) = node.resource_at(index) else {
        return "";
    };
    let row = library_row(client, "nam", resource);
    let known = |own: Option<&str>, saved: &str| match own.map(str::trim).filter(|t| !t.is_empty()) {
        Some(own) => lower(own),
        None => lower(&saved_source(raw_node, index, saved)),
    };
    let gear = known(row.map(|r| r.gear.as_str()), "gear_type").replace([' ', '-'], "_");
    let category = known(row.map(|r| r.category.as_str()), "category");

    // Studio and outboard captures are compressors, EQs and the like: fine after a cab.
    if gear == "studio" || gear == "outboard" || category == "outboard" {
        return "studio";
    }

    for value in [category.as_str(), &gear.replace('_', "-")] {
        match value {
            "cab" => return "",
            "pedal" => return "pedal",
            "preamp" => return "preamp",
            "amp" => return "amp",
            "full-rig" => return "full-rig",
            _ => {}
        }
    }

    if gear.contains("cab") {
        "full-rig"
    } else if gear == "pedal_amp" {
        "amp"
    } else {
        ""
    }
}

fn nam_classes(client: &ClientState, node: &GraphNode, raw_node: &Value) -> Vec<&'static str> {
    (0..node.resources.len().max(1))
        .map(|i| nam_class(client, node, raw_node, i))
        .collect()
}

fn is_cab_stage(client: &ClientState, node: &GraphNode, raw_node: &Value) -> bool {
    if is_one_of(node, &[guid::CAB_SIMPLE]) {
        return true;
    }

    if is_one_of(node, &[guid::CAB_IR]) {
        // No IR loaded: nothing is filtering the signal.
        let Some(resource) = node.resource_at(0) else {
            return false;
        };
        let category = library_row(client, "ir", resource)
            .map(|row| row.category.clone())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| saved_source(raw_node, 0, "category"));
        return lower(&category) != "reverb";
    }

    is_nam(node) && nam_classes(client, node, raw_node).contains(&"full-rig")
}

fn is_gain_stage(client: &ClientState, node: &GraphNode, raw_node: &Value) -> bool {
    is_drive_or_amp(node)
        || is_nam(node)
            && nam_classes(client, node, raw_node)
                .iter()
                .any(|c| !matches!(*c, "" | "studio"))
}

fn describe_gain_stage(client: &ClientState, node: &GraphNode, raw_node: &Value) -> &'static str {
    if is_one_of(node, &[guid::AMP_BUILTIN]) {
        return tr("effects.anAmp");
    }

    if !is_nam(node) {
        return tr("effects.aDrive");
    }

    let classes = nam_classes(client, node, raw_node);
    tr(if classes.contains(&"pedal") {
        "effects.aPedalModel"
    } else if classes.contains(&"full-rig") {
        "effects.aFullRigModel"
    } else {
        "effects.anAmpModel"
    })
}

fn raw_node<'a>(graph: &'a Value, id: &str) -> &'a Value {
    let nodes = graph["nodes"].as_array().into_iter().flatten();
    nodes.into_iter().find(|n| n["id"] == id).unwrap_or(&Value::Null)
}

/// Adds (cab, node, message) for each gain stage after a cab.
fn find_issues(
    client: &ClientState,
    graph: &SignalGraph,
    raw: &Value,
    scene: Option<&str>,
    issues: &mut Vec<(String, String, String)>,
) {
    let mut reported = HashSet::new();

    for cab in &graph.nodes {
        if !is_cab_stage(client, cab, raw_node(raw, &cab.id)) {
            continue;
        }

        let mut visited = HashSet::from([cab.id.as_str()]);
        let mut queue = vec![cab.id.as_str()];
        let mut at = 0;

        while at < queue.len() {
            let current = queue[at];
            at += 1;

            for edge in graph.edges.iter().filter(|e| e.from == current) {
                if edge.to.is_empty() || !visited.insert(&edge.to) {
                    continue;
                }

                queue.push(&edge.to);
                let Some(node) = graph.find_node(&edge.to) else {
                    continue;
                };
                let raw_gain = raw_node(raw, &node.id);

                if !is_gain_stage(client, node, raw_gain) || !reported.insert(node.id.clone()) {
                    continue;
                }

                if issues.iter().any(|(c, n, _)| *c == cab.id && *n == node.id) {
                    continue;
                }

                let place = scene.map_or(String::new(), |title| {
                    tr_args("common.inScene", &[("sceneTitle", &title)])
                });
                let cab_kind = tr(if is_nam(cab) {
                    "effects.theFullRigModel"
                } else {
                    "effects.theCab"
                });
                let message = tr_args(
                    "effects.isAfterDrivesAndAmps",
                    &[
                        ("nodeName", &client.node_display_name(node)),
                        ("node", &describe_gain_stage(client, node, raw_gain)),
                        ("cab", &cab_kind),
                        ("cabNodeName", &client.node_display_name(cab)),
                        ("where", &place),
                    ],
                );
                issues.push((cab.id.clone(), node.id.clone(), message));
            }
        }
    }
}

/// The first problem in the preset's chains, and how many more there are; "" when it has none.
fn chain_problem(client: &ClientState, raw: &Value) -> String {
    let preset = parse_preset(raw);
    let mut issues = Vec::new();
    find_issues(client, &preset.graph, &raw["graph"], None, &mut issues);

    for scene in &preset.scenes {
        let raw_scenes = raw["scenes"].as_array().into_iter().flatten();
        let raw_scene = raw_scenes
            .into_iter()
            .find(|s| s["id"] == scene.id.as_str())
            .unwrap_or(&Value::Null);
        find_issues(
            client,
            &scene.graph,
            &raw_scene["graph"],
            Some(&scene.title),
            &mut issues,
        );
    }

    let Some((_, _, first)) = issues.first() else {
        return String::new();
    };
    let more = issues.len() - 1;

    if more == 0 {
        return first.clone();
    }

    let plural = if more > 1 { "s" } else { "" };
    let more = tr_args("effects.moreChainProblem", &[("count", &more), ("total", &plural)]);
    format!("{first}{more}")
}

/// Reads a preset the engine sent in full.
pub fn read_saved_preset(client: &ClientState, raw: &Value) -> SavedPreset {
    let text = |key: &str| raw[key].as_str().unwrap_or("").to_string();
    // A preset with scenes keeps its chains in them; the first stands for the preset.
    let nodes = [&raw["graph"], &raw["scenes"][0]["graph"]]
        .into_iter()
        .filter_map(|graph| graph["nodes"].as_array())
        .find(|nodes| !nodes.is_empty());
    let types: Vec<&str> = nodes
        .into_iter()
        .flatten()
        .map(|n| canonical_effect_type(n["type"].as_str().unwrap_or("")))
        .collect();
    let id = text("id");
    let origin = client.find_preset_summary(&id);
    SavedPreset {
        name: text("name"),
        description: text("description"),
        tags: raw["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_str().map(String::from))
            .collect(),
        has_chain: types.contains(&"input")
            && types.contains(&"output")
            && types.iter().any(|t| !matches!(*t, "input" | "output")),
        chain_problem: chain_problem(client, raw),
        origin_item_id: origin.map(|p| p.tone_sharing_item_id.clone()).unwrap_or_default(),
        id,
    }
}
