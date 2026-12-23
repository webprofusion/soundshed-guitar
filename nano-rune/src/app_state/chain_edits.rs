//! What the footer says about undo, redo and the A/B pair (`historyModel.ts`).

use super::*;

/// A short description of what changed between two chains, for the undo and redo tooltips. It reads
/// the difference: it is not told what happened.
fn describe_graph_change(client: &ClientState, from: &SignalGraph, to: &SignalGraph) -> String {
    let name = |n: &GraphNode| client.node_display_name(n);

    if let Some(added) = to.nodes.iter().find(|n| from.find_node(&n.id).is_none()) {
        return tr_args("common.add2", &[("count", &name(added))]);
    }

    if let Some(removed) = from.nodes.iter().find(|n| to.find_node(&n.id).is_none()) {
        return tr_args("common.remove2", &[("label", &name(removed))]);
    }

    let pairs = || to.nodes.iter().filter_map(|n| Some((from.find_node(&n.id)?, n)));

    if let Some((_, n)) = pairs().find(|(was, is)| was.node_type != is.node_type) {
        return tr_args("common.replace", &[("name", &name(n))]);
    }

    if from.nodes.iter().zip(&to.nodes).any(|(a, b)| a.id != b.id) {
        return tr("effects.reorderChain").to_string();
    }

    let branches = |g: &SignalGraph, id: &str| g.edges.iter().filter(|e| e.from == id).count();

    for (_, n) in pairs() {
        let (before, after) = (branches(from, &n.id), branches(to, &n.id));

        if before > 1 && after > 1 && before != after {
            return tr_args("effects.branches", &[("resolve", &name(n)), ("after", &after)]);
        }
    }

    if let Some((_, n)) = pairs().find(|(was, is)| was.title != is.title) {
        return tr_args("effects.rename", &[("resolveLabel", &name(n))]);
    }

    let loads_other = |was: &GraphNode, is: &GraphNode| {
        (0..was.resources.len().max(is.resources.len()).max(1)).any(|i| {
            let id = |n: &GraphNode| n.resource_at(i).map(|r| (r.resource_id.clone(), r.file_path.clone()));
            id(was) != id(is)
        })
    };

    if from.edges != to.edges || pairs().any(|(was, is)| loads_other(was, is)) {
        return tr("effects.chainEdit").to_string();
    }

    let changed: Vec<_> = pairs()
        .filter(|(was, is)| {
            was.enabled != is.enabled
                || was.params != is.params
                || was.config != is.config
                || was.channel_mode != is.channel_mode
        })
        .collect();

    match changed.as_slice() {
        [] => tr("effects.noChange").to_string(),
        [(was, is)] if was.enabled != is.enabled => {
            let key = if is.enabled {
                "effects.nodeOn"
            } else {
                "effects.nodeOff"
            };
            tr_args(key, &[("name", &name(is))])
        }
        [(was, is)] => {
            let mut keys = is.params.iter().filter(|(k, v)| was.params.get(*k) != Some(v));

            match (keys.next(), keys.next()) {
                (Some((key, _)), None) => format!("{} {key}", name(is)),
                _ => tr_args("effects.settings", &[("label", &name(is))]),
            }
        }
        many => tr_args("effects.editEffects", &[("count", &many.len())]),
    }
}

impl AppState {
    fn chain_now(&self) -> Option<&SignalGraph> {
        self.client.active_preset.as_ref().map(|p| &p.graph)
    }

    pub fn undo_help(&self) -> String {
        match (self.client.chain_history.undo_stack.last(), self.chain_now()) {
            (Some(before), Some(now)) => {
                let label = describe_graph_change(&self.client, before, now);
                tr_args("effects.undoCtrlZ", &[("label", &label)])
            }
            _ => tr("app.nothingToUndoCtrlZ").to_string(),
        }
    }

    pub fn redo_help(&self) -> String {
        match (self.client.chain_history.redo_stack.last(), self.chain_now()) {
            (Some(after), Some(now)) => {
                let label = describe_graph_change(&self.client, now, after);
                tr_args("effects.redoCtrlShiftZ", &[("label", &label)])
            }
            _ => tr("app.nothingToRedoCtrlShift").to_string(),
        }
    }

    /// "Chain A — 3 edits".
    pub fn chain_slot_help(&self, b: bool) -> String {
        let history = &self.client.chain_history;

        let edits = if history.active_slot_b == b {
            history.undo_stack.len()
        } else {
            history.other_steps.0.len()
        };
        tr_args(
            "effects.chain",
            &[
                ("slotId", &if b { "B" } else { "A" }),
                ("slotId2", &tr_args("effects.editCount", &[("count", &edits)])),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(titles: &[&str]) -> SignalGraph {
        SignalGraph {
            nodes: titles
                .iter()
                .map(|t| GraphNode {
                    id: t.to_string(),
                    title: t.to_string(),
                    enabled: true,
                    params: [("gain".to_string(), 1.0), ("tone".to_string(), 1.0)].into(),
                    ..Default::default()
                })
                .collect(),
            edges: Vec::new(),
        }
    }

    #[test]
    fn an_edit_is_named_by_what_it_did() {
        let s = AppState::for_tests();
        let (one, two) = (graph(&["Gate"]), graph(&["Gate", "Drive"]));
        let say = |a: &SignalGraph, b: &SignalGraph| describe_graph_change(&s.client, a, b);
        assert_eq!(say(&one, &two), "Add Drive");
        assert_eq!(say(&two, &one), "Remove Drive");
        assert_eq!(say(&two, &graph(&["Drive", "Gate"])), tr("effects.reorderChain"));

        let mut turned = one.clone();
        turned.nodes[0].params.insert("gain".into(), 2.0);
        assert_eq!(say(&one, &turned), "Gate gain");
        turned.nodes[0].params.insert("tone".into(), 2.0);
        assert_eq!(say(&one, &turned), tr_args("effects.settings", &[("label", &"Gate")]));
        turned.nodes[0].enabled = false;
        assert_eq!(say(&one, &turned), tr_args("effects.nodeOff", &[("name", &"Gate")]));
    }

    #[test]
    fn each_of_a_and_b_keeps_its_own_steps() {
        let mut s = AppState::for_tests();
        let mut preset = s.client.active_preset.clone().unwrap_or_default();
        preset.graph = graph(&["Gate"]);
        s.client.active_preset = Some(preset);
        s.client.chain_history = Default::default();
        s.client.chain_history.push_undo(graph(&[]));
        assert!(s.undo_help().contains("Gate"));

        s.toggle_ab();
        assert_eq!(s.undo_help(), tr("app.nothingToUndoCtrlZ"));
        s.undo_chain();
        assert_eq!(s.chain_now().map(|g| g.nodes.len()), Some(1));
        assert!(s.chain_slot_help(false).contains('1') && s.chain_slot_help(true).contains('0'));

        s.toggle_ab();
        assert!(s.undo_help().contains("Gate"));
    }
}
