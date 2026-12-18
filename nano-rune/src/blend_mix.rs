//! What a NAM Blend node plays for its knob values: the rule of the engine's
//! `MultiModelNAMAmpEffect`, as the web UI (`blendUtils.ts` `selectBlendMix`) and Nano Q
//! (`uiclient/BlendMix.cpp`) have it. `core/ui/data/logic-cases.json` holds them to the same answers.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::i18n::{tr, tr_args};
use crate::model::GraphNode;
use crate::model_ext::{BlendDefinition, BlendModelMapping};

/// The engine leaves out a model asked for less than this share of the mix.
const MIN_AUDIBLE_WEIGHT: f64 = 0.02;

/// Where a model sits on the Blend sweep, as `BlendSupport.cpp` places it: its own value, the one
/// it was captured at, or its place in the list.
pub fn sweep_position(
    value: Option<f64>,
    parameter_id: &str,
    parameters: &BTreeMap<String, f64>,
    index: usize,
    count: usize,
) -> f64 {
    value
        .or_else(|| parameters.get(parameter_id).copied())
        .unwrap_or_else(|| {
            if count > 1 {
                index as f64 / (count - 1) as f64
            } else {
                0.0
            }
        })
}

/// A mapping's captured values: its parameters, else its one parameter id and value.
fn mapping_params(mapping: &BlendModelMapping) -> BTreeMap<String, f64> {
    if !mapping.parameters.is_empty() {
        mapping.parameters.clone()
    } else if !mapping.parameter_id.is_empty() {
        BTreeMap::from([(mapping.parameter_id.clone(), mapping.parameter_value)])
    } else {
        BTreeMap::new()
    }
}

/// Both models with their shares, or the one that is heard when the other is under 2%.
fn pruned(first: (usize, f64), second: (usize, f64)) -> Vec<(usize, f64)> {
    if second.1 < MIN_AUDIBLE_WEIGHT {
        vec![(first.0, 1.0)]
    } else if first.1 < MIN_AUDIBLE_WEIGHT {
        vec![(second.0, 1.0)]
    } else {
        vec![first, second]
    }
}

fn ranked(values: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&a, &b| values[a].partial_cmp(&values[b]).unwrap_or(Ordering::Equal));
    order
}

/// The models played, as indices into `mappings`, with each one's share: none, one or two.
/// `target` holds the node's values for the mapped parameters (0..1); `blend` is the Blend
/// sweep, used when none of them is set.
pub fn select_blend_mix(
    mappings: &[BlendModelMapping],
    target: &BTreeMap<String, f64>,
    blend: f64,
    snap: bool,
) -> Vec<(usize, f64)> {
    if mappings.len() < 2 {
        return mappings.iter().map(|_| (0, 1.0)).collect();
    }

    let maps: Vec<BTreeMap<String, f64>> = mappings.iter().map(mapping_params).collect();
    let active: Vec<(&String, f64)> = target
        .iter()
        .filter(|(id, _)| maps.iter().any(|m| m.contains_key(*id)))
        .map(|(id, value)| (id, *value))
        .collect();

    if !active.is_empty() {
        let distances: Vec<f64> = maps
            .iter()
            .map(|params| {
                let mut distance = 0.0;
                let mut matched = false;

                for (id, wanted) in &active {
                    match params.get(*id) {
                        Some(value) => {
                            distance += (value - wanted).powi(2);
                            matched = true;
                        }
                        None => distance += 4.0,
                    }
                }

                if matched { distance } else { distance + 9.0 }
            })
            .collect();
        let order = ranked(&distances);
        let (best, second) = (order[0], order[1]);

        if snap {
            return vec![(best, 1.0)];
        }

        let w1 = 1.0 / distances[best].max(1e-6);
        let w2 = 1.0 / distances[second].max(1e-6);
        return pruned((best, w1 / (w1 + w2)), (second, w2 / (w1 + w2)));
    }

    let positions: Vec<f64> = mappings.iter().map(|m| m.parameter_value).collect();
    let order = ranked(&positions);
    let (first, last) = (order[0], order[order.len() - 1]);
    let at = positions[first] + blend.clamp(0.0, 1.0) * (positions[last] - positions[first]);

    if at <= positions[first] {
        return vec![(first, 1.0)];
    }

    if at >= positions[last] {
        return vec![(last, 1.0)];
    }

    let upper = order
        .iter()
        .position(|&i| positions[i] >= at)
        .unwrap_or(order.len() - 1)
        .max(1);
    let (lo, hi) = (order[upper - 1], order[upper]);

    if snap {
        return vec![(
            if at - positions[lo] <= positions[hi] - at {
                lo
            } else {
                hi
            },
            1.0,
        )];
    }

    let t = ((at - positions[lo]) / (positions[hi] - positions[lo]).max(1e-9)).clamp(0.0, 1.0);
    pruned((lo, 1.0 - t), (hi, t))
}

/// The node's values for the mapped parameters, an unset one at the median of the captured
/// values, where the engine starts it.
fn blend_target(node: &GraphNode, mappings: &[BlendModelMapping]) -> BTreeMap<String, f64> {
    let mut captured: BTreeMap<String, Vec<f64>> = BTreeMap::new();

    for mapping in mappings {
        for (id, value) in mapping_params(mapping) {
            captured.entry(id).or_default().push(value);
        }
    }

    captured
        .into_iter()
        .map(|(id, mut values)| {
            values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
            let mid = values.len() / 2;
            let median = if values.len() % 2 == 1 {
                values[mid]
            } else {
                (values[mid - 1] + values[mid]) / 2.0
            };
            let value = node.param(&id, median);
            (id, value)
        })
        .collect()
}

/// The line under a blend's name: "Playing: model", or the mix of two with their shares.
pub fn blend_mix_readout(blend: &BlendDefinition, node: &GraphNode) -> String {
    let mode = node
        .config
        .get("blendModeOverride")
        .filter(|m| !m.is_empty())
        .unwrap_or(&blend.mode);
    let target = blend_target(node, &blend.model_mappings);
    let mix = select_blend_mix(&blend.model_mappings, &target, node.param("blend", 0.0), mode == "snap");
    let name = |index: usize| &blend.model_mappings[index].name;

    match mix.as_slice() {
        [] => tr("customEffects.noModelsInBlend").to_string(),
        [(only, _)] => tr_args("common.playing", &[("name", name(*only))]),
        [(first, share), (second, _), ..] => {
            let share = (share * 100.0).round() as i32;
            tr_args(
                "common.mix2",
                &[
                    ("primaryName", name(*first)),
                    ("value", &share),
                    ("secondaryName", name(*second)),
                    ("value2", &(100 - share)),
                ],
            )
        }
    }
}
