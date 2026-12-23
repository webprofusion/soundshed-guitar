//! What a NAM Blend node plays for its knob values: the rule of the engine's
//! `MultiModelNAMAmpEffect`, as the web UI (`blendUtils.ts` `selectBlendMix`) and Nano Q
//! (`uiclient/BlendMix.cpp`) have it. `core/ui/data/logic-cases.json` holds them to the same answers.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::i18n::{tr, tr_args};
use crate::model::{GraphNode, LibraryResource};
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
pub fn mapping_params(mapping: &BlendModelMapping) -> BTreeMap<String, f64> {
    if !mapping.parameters.is_empty() {
        mapping.parameters.clone()
    } else if !mapping.parameter_id.is_empty() {
        BTreeMap::from([(mapping.parameter_id.clone(), mapping.parameter_value)])
    } else {
        BTreeMap::new()
    }
}

/// The setting a model's name gives for one parameter ("G5" is gain at 5), as stored.
fn named_setting(name: &str, param: &str, words: &[&str]) -> Option<f64> {
    let lower = name.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let is_word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    debug_assert!(words.first().is_some_and(|w| param.starts_with(w)));
    // The longest spelling first, as the shorter ones begin the same.
    (0..chars.len())
        .filter(|&at| at == 0 || !is_word(chars[at - 1]))
        .find_map(|at| {
            let word = words.iter().rev().find(|w| {
                let end = at + w.chars().count();
                end <= chars.len() && chars[at..end].iter().copied().eq(w.chars())
            })?;
            let mut rest = chars[at + word.chars().count()..].iter().copied().peekable();

            while rest.next_if(|c| c.is_whitespace()).is_some() {}

            let negative = rest.next_if(|&c| c == '-' || c == '+') == Some('-');
            let digits: String = std::iter::from_fn(|| rest.next_if(char::is_ascii_digit)).collect();
            let value: f64 = digits.parse().ok()?;
            let ends = rest.peek().is_none_or(|&c| !is_word(c));
            (digits.len() <= 2 && ends && value <= 10.0).then_some(if negative { -value } else { value } / 10.0)
        })
}

/// The parameter and setting a model's name says it was captured at
/// (`inferBlendMappingFromName`).
fn setting_from_name(name: &str, category: &str) -> Option<(&'static str, f64)> {
    const NAMED: [(&str, &[&str]); 7] = [
        ("gain", &["g", "gain"]),
        ("drive", &["d", "drive"]),
        ("treble", &["t", "treb", "treble"]),
        ("middle", &["m", "mid", "middle"]),
        ("bass", &["b", "bass"]),
        ("contour", &["c", "contour"]),
        ("presence", &["p", "pres", "presence"]),
    ];
    let category = category.to_lowercase();

    if !matches!(category.as_str(), "" | "amp" | "preamp" | "full-rig" | "pedal") {
        return None;
    }

    NAMED
        .iter()
        .find_map(|(param, words)| named_setting(name, param, words).map(|v| (*param, v)))
}

/// A blend's models with their settings. A blend saved as a bare list of models has none written
/// down, and each model's name gives its setting instead.
pub fn blend_mappings<'a>(blend: &'a BlendDefinition, models: &[LibraryResource]) -> Cow<'a, [BlendModelMapping]> {
    if !blend.model_mappings.is_empty() {
        return Cow::Borrowed(&blend.model_mappings);
    }

    let count = blend.models.len();
    let guessed = blend.models.iter().enumerate().map(|(index, id)| {
        let model = models.iter().find(|r| &r.id == id);
        let setting = model.and_then(|m| setting_from_name(&m.name, &m.category));
        BlendModelMapping {
            resource_id: id.clone(),
            name: model.map_or(id, |m| &m.name).clone(),
            parameter_id: setting.map_or("", |(param, _)| param).to_string(),
            parameter_value: sweep_position(setting.map(|(_, v)| v), "", &BTreeMap::new(), index, count),
            parameters: setting.map(|(param, v)| (param.to_string(), v)).into_iter().collect(),
            level_trim_db: 0.0,
        }
    });
    Cow::Owned(guessed.collect())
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
pub fn blend_target(node: &GraphNode, mappings: &[BlendModelMapping]) -> BTreeMap<String, f64> {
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
pub fn blend_mix_readout(blend: &BlendDefinition, mappings: &[BlendModelMapping], node: &GraphNode) -> String {
    let mode = node
        .config
        .get("blendModeOverride")
        .filter(|m| !m.is_empty())
        .unwrap_or(&blend.mode);
    let target = blend_target(node, mappings);
    let mix = select_blend_mix(mappings, &target, node.param("blend", 0.0), mode == "snap");
    let name = |index: usize| &mappings[index].name;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_s_name_gives_its_setting() {
        assert_eq!(setting_from_name("Plexi G5 T3", "amp"), Some(("gain", 0.5)));
        assert_eq!(setting_from_name("Lead gain 10", ""), Some(("gain", 1.0)));
        assert_eq!(setting_from_name("Clean Treble-3", "amp"), Some(("treble", -0.3)));
        assert_eq!(setting_from_name("Plexi G12", "amp"), None);
        assert_eq!(setting_from_name("AMG5000", "amp"), None);
        assert_eq!(setting_from_name("Plexi G5", "cab"), None);
    }

    #[test]
    fn a_bare_list_of_models_is_mapped_by_name() {
        let model = |id: &str, name: &str| LibraryResource {
            id: id.to_string(),
            name: name.to_string(),
            ..Default::default()
        };
        let models = [model("a", "Amp G2"), model("b", "Amp G8")];
        let mut blend = BlendDefinition {
            models: vec!["a".to_string(), "b".to_string()],
            ..Default::default()
        };
        let maps = blend_mappings(&blend, &models);
        assert_eq!(maps.len(), 2);
        assert_eq!(maps[1].parameters.get("gain"), Some(&0.8));

        // One with its settings written down is left as it is.
        blend.model_mappings = vec![BlendModelMapping::default()];
        assert_eq!(blend_mappings(&blend, &models).len(), 1);
    }
}
