//! Pitch Shift's Semitones knob follows the node's own settings (`paramsPanel/pitchShiftRange.ts`):
//! it spans Range Min to Range Max, and moves in whole semitones only while Snap to Semitone is on.
//! The engine applies the same rules (`PitchShiftEffect.h`), so the knob shows what is heard.

use crate::app_state::AppState;
use crate::model::*;

const HARD_MIN: f64 = -12.0;
const HARD_MAX: f64 = 12.0;
/// A pedal needs something to sweep, so the bounds are kept at least this far apart.
const MIN_RANGE_WIDTH: f64 = 1.0;

fn is_snapped(node: &GraphNode) -> bool {
    node.param("stepMode", 1.0) >= 0.5
}

fn bounds(node: &GraphNode) -> (f64, f64) {
    let read = |key, fallback| node.param(key, fallback).clamp(HARD_MIN, HARD_MAX);
    (read("minSemitones", HARD_MIN), read("maxSemitones", HARD_MAX))
}

/// A parameter and its value as the node's own settings have it.
pub fn shown_param(node: &GraphNode, p: &EffectParamInfo) -> (EffectParamInfo, f64) {
    let value = node.param(&p.key, p.default_value);

    if p.key != "semitones" || node.effect_kind() != EffectKind::PitchShift {
        return (p.clone(), value);
    }

    let (a, b) = bounds(node);
    let (min, max) = (a.min(b), a.max(b));
    let shown = EffectParamInfo {
        min_value: min,
        max_value: max,
        default_value: p.default_value.clamp(min, max),
        step: if is_snapped(node) { 1.0 } else { 0.0 },
        ..p.clone()
    };
    (shown, value.clamp(min, max))
}

/// The other settings that have to move once `changed` has been set: the bounds stay a semitone
/// apart, the one just set winning unless it is at the end of the scale, and the shift stays inside
/// them, on a whole semitone while snapped.
fn reconciled(node: &GraphNode, changed: &str) -> Vec<(&'static str, f64)> {
    let (old_min, old_max) = bounds(node);
    let (mut min, mut max) = (old_min, old_max);

    if changed == "minSemitones" && max - min < MIN_RANGE_WIDTH {
        max = HARD_MAX.min(min + MIN_RANGE_WIDTH);
        min = min.min(max - MIN_RANGE_WIDTH);
    } else if changed == "maxSemitones" && max - min < MIN_RANGE_WIDTH {
        min = HARD_MIN.max(max - MIN_RANGE_WIDTH);
        max = max.max(min + MIN_RANGE_WIDTH);
    }

    let current = node.param("semitones", 0.0);
    let wanted = if is_snapped(node) { current.round() } else { current };
    [
        ("minSemitones", old_min, min),
        ("maxSemitones", old_max, max),
        ("semitones", current, wanted.clamp(min.min(max), min.max(max))),
    ]
    .into_iter()
    .filter(|(_, old, new)| old != new)
    .map(|(key, _, new)| (key, new))
    .collect()
}

/// Sets a parameter from its control, with the settings it drags along.
pub fn set_param(s: &mut AppState, node_id: &str, key: &str, value: f64) {
    s.proto.set_node_param(&mut s.client, node_id, key, value);

    if matches!(key, "stepMode" | "minSemitones" | "maxSemitones") {
        let preset = s.client.active_preset.as_ref();
        let moved = preset
            .and_then(|p| p.graph.find_node(node_id))
            .filter(|n| n.effect_kind() == EffectKind::PitchShift)
            .map(|n| reconciled(n, key))
            .unwrap_or_default();

        for (k, v) in moved {
            s.proto.set_node_param(&mut s.client, node_id, k, v);
        }
    }

    s.request_response_if_needed();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(params: &[(&str, f64)]) -> GraphNode {
        GraphNode {
            params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn the_bound_just_set_pushes_the_other_along() {
        let n = node(&[("minSemitones", 5.0), ("maxSemitones", 5.0), ("semitones", 0.0)]);
        assert_eq!(
            reconciled(&n, "minSemitones"),
            [("maxSemitones", 6.0), ("semitones", 5.0)]
        );
        assert_eq!(
            reconciled(&n, "maxSemitones"),
            [("minSemitones", 4.0), ("semitones", 4.0)]
        );

        // At the end of the scale there is no room to push into.
        let n = node(&[("minSemitones", 12.0), ("maxSemitones", 12.0), ("semitones", 12.0)]);
        assert_eq!(reconciled(&n, "minSemitones"), [("minSemitones", 11.0)]);
    }

    #[test]
    fn snapping_rounds_the_shift_away_from_zero() {
        let n = node(&[("stepMode", 1.0), ("semitones", -2.5)]);
        assert_eq!(reconciled(&n, "stepMode"), [("semitones", -3.0)]);
        let n = node(&[("stepMode", 0.0), ("semitones", -2.5)]);
        assert!(reconciled(&n, "stepMode").is_empty());
    }
}
