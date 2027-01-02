//! The automation address of a node's control, as the engine and the other UIs spell it:
//! `node.<effectType>.<param>`, with a `|id:<nodeId>` node selector the MIDI learn menu uses for a
//! per-preset mapping. Every learnable control of an effect gets its address here; one in any other
//! form binds to nothing.

use crate::model::{BOUNDARY_GAIN_PARAM, ClientState, GraphNode, INPUT_NODE_ID, OUTPUT_NODE_ID};
use crate::model_ext::{GUID_PLUGIN_HOST, GUID_WASM_HOST};

/// The effect's own type id: a preset may hold a node under an older alias of it.
fn type_id<'a>(client: &'a ClientState, node: &'a GraphNode) -> &'a str {
    client
        .find_effect_type(&node.node_type)
        .map_or(node.node_type.as_str(), |info| info.effect_type.as_str())
}

/// The address of a parameter, or none where the engine has no range to map a pedal onto: only one
/// the effect's type declares has that. A mixer's per-input settings are not declared, and a hosted
/// plugin's or Custom Effect's parameters belong to what the node has loaded.
pub fn node_param_address(client: &ClientState, node_id: &str, param_key: &str) -> Option<String> {
    let end = match node_id {
        INPUT_NODE_ID => Some("input"),
        OUTPUT_NODE_ID => Some("output"),
        _ => None,
    };

    if let Some(end) = end {
        return (param_key == BOUNDARY_GAIN_PARAM).then(|| format!("node.{end}.{param_key}"));
    }

    let node = client.active_preset.as_ref()?.graph.find_node(node_id)?;
    let info = client.find_effect_type(&node.node_type)?;
    let hosts = [GUID_PLUGIN_HOST, GUID_WASM_HOST];

    if hosts.iter().any(|host| info.effect_type.eq_ignore_ascii_case(host)) {
        return None;
    }

    info.find_param(param_key)?;
    Some(format!("node.{}.{param_key}|id:{node_id}", info.effect_type))
}

/// The address of a parameter a blend's models were captured at. The type does not declare it, but
/// it is stored as 0 to 1, which is what the engine gives a parameter it has no range for.
pub fn blend_param_address(client: &ClientState, node: &GraphNode, param_key: &str) -> String {
    format!("node.{}.{param_key}|id:{}", type_id(client, node), node.id)
}

/// The address of an effect's on/off switch. `enabled`, not `bypassed`: a footswitch's 127 turns
/// the effect on.
pub fn node_enabled_address(client: &ClientState, node: &GraphNode) -> String {
    format!("node.{}.enabled|id:{}", type_id(client, node), node.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EffectParamInfo, EffectTypeInfo, GUID_MIXER, Preset};

    fn client(node_type: &str, params: &[&str]) -> ClientState {
        let mut client = ClientState::default();
        client.catalog.push(EffectTypeInfo {
            effect_type: node_type.to_string(),
            parameters: params
                .iter()
                .map(|key| EffectParamInfo {
                    key: key.to_string(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        let mut preset = Preset::default();
        preset.graph.nodes.push(GraphNode {
            id: "n1".to_string(),
            node_type: node_type.to_string(),
            ..Default::default()
        });
        client.active_preset = Some(preset);
        client
    }

    #[test]
    fn only_a_declared_parameter_can_be_learned() {
        let mixer = client(GUID_MIXER, &["masterLevel"]);
        assert_eq!(
            node_param_address(&mixer, "n1", "masterLevel"),
            Some(format!("node.{GUID_MIXER}.masterLevel|id:n1"))
        );

        for key in ["level_0", "pan_0", "delay_0"] {
            assert_eq!(node_param_address(&mixer, "n1", key), None, "{key}");
        }

        assert_eq!(node_param_address(&mixer, "gone", "masterLevel"), None);
    }

    #[test]
    fn what_a_host_has_loaded_cannot_be_learned() {
        for host in [GUID_PLUGIN_HOST, GUID_WASM_HOST] {
            assert_eq!(node_param_address(&client(host, &["p0"]), "n1", "p0"), None, "{host}");
        }
    }

    #[test]
    fn the_ends_have_their_gain() {
        let client = ClientState::default();
        assert_eq!(
            node_param_address(&client, INPUT_NODE_ID, BOUNDARY_GAIN_PARAM).as_deref(),
            Some("node.input.gainDb")
        );
        assert_eq!(
            node_param_address(&client, OUTPUT_NODE_ID, BOUNDARY_GAIN_PARAM).as_deref(),
            Some("node.output.gainDb")
        );
        assert_eq!(node_param_address(&client, INPUT_NODE_ID, "gain"), None);
    }

    #[test]
    fn a_footswitch_s_127_turns_an_effect_on() {
        let client = client("fuzz", &[]);
        let node = &client.active_preset.as_ref().unwrap().graph.nodes[0];
        assert_eq!(node_enabled_address(&client, node), "node.fuzz.enabled|id:n1");
    }
}
