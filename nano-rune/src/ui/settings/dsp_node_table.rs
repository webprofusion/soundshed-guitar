//! The per-node table of DSP Diagnostics (`dspNodeTable.ts`): a row per node in signal order,
//! under the chain it belongs to.
use super::*;
use crate::model::{GUID_SPLITTER, GraphEdge, GraphNode, INPUT_NODE_ID, OUTPUT_NODE_ID, SignalGraph};
use crate::model_ext::{DspPerfState, RosterNode};
use std::collections::{HashMap, HashSet, VecDeque};

const DASH: &str = "—";
const COL_W: [f32; 6] = [38.0, 62.0, 52.0, 80.0, 62.0, 56.0];

/// Node id to its place in signal order.
fn signal_order(graph: &SignalGraph) -> HashMap<String, usize> {
    let mut waiting: HashMap<&str, usize> = graph.nodes.iter().map(|n| (n.id.as_str(), 0)).collect();

    for e in &graph.edges {
        *waiting.entry(e.to.as_str()).or_default() += 1;
    }

    let mut ready: VecDeque<&str> = graph
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .filter(|id| waiting[id] == 0)
        .collect();
    let mut order = HashMap::new();

    while let Some(id) = ready.pop_front() {
        order.insert(id.to_string(), order.len());

        for e in graph.edges.iter().filter(|e| e.from == id) {
            if let Some(left) = waiting.get_mut(e.to.as_str()) {
                *left = left.saturating_sub(1);

                if *left == 0 {
                    ready.push_back(e.to.as_str());
                }
            }
        }
    }

    order
}

/// A node's own name, or its effect's: not the model it has loaded, which is as long as the row.
fn node_name(s: &AppState, node: Option<&GraphNode>, id: &str, node_type: &str) -> String {
    if id == INPUT_NODE_ID {
        return tr("common.input").to_string();
    }

    if id == OUTPUT_NODE_ID {
        return tr("common.output").to_string();
    }

    let named = node
        .into_iter()
        .flat_map(|n| [n.title.trim(), n.label.trim()])
        .find(|t| !t.is_empty());

    if let Some(name) = named {
        return name.to_string();
    }

    let kind = node
        .map(|n| n.node_type.as_str())
        .filter(|t| !t.is_empty())
        .unwrap_or(node_type);
    s.client
        .find_effect_type(kind)
        .map(|t| t.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            if kind.is_empty() {
                id.to_string()
            } else {
                kind.to_string()
            }
        })
}

/// The splitter a node hangs from and the output it is on, so the same effect on two branches can
/// be told apart.
fn branch_of<'a>(graph: &'a SignalGraph, id: &str) -> Option<(&'a GraphNode, i32)> {
    if id == INPUT_NODE_ID || id == OUTPUT_NODE_ID {
        return None;
    }

    let mut at = id;
    let mut seen = HashSet::new();

    while seen.insert(at) {
        let mut into = graph.edges.iter().filter(|e| e.to == at);
        let edge: &GraphEdge = into.next()?;

        if into.next().is_some() {
            return None;
        }

        let upstream = graph.find_node(&edge.from)?;

        if upstream.node_type.eq_ignore_ascii_case(GUID_SPLITTER)
            || graph.edges.iter().filter(|e| e.from == upstream.id).count() > 1
        {
            return Some((upstream, edge.from_port + 1));
        }

        at = &upstream.id;
    }

    None
}

/// The order the global chains run their nodes in.
fn global_rank(id: &str) -> usize {
    match id {
        INPUT_NODE_ID => 0,
        "global_pickup" | "global_eq" => 1,
        "global_gate" | "global_doubler" => 2,
        "global_transpose" | "global_limiter" => 3,
        OUTPUT_NODE_ID => 100,
        _ => 50,
    }
}

/// What one row reports. None is a figure the node did not give, shown as a dash.
#[derive(Default)]
struct Figures {
    channels: Option<i32>,
    time_us: Option<f64>,
    latency: Option<i32>,
    peak_db: f64,
    clipped: bool,
    clip_count: i32,
}

/// The row's texts: channels, µs, share of the chain's time, latency, peak.
fn cells(f: &Figures, total_us: f64, sample_rate: f64) -> [String; 5] {
    let dash = || DASH.to_string();
    [
        f.channels.filter(|c| *c > 0).map_or_else(dash, |c| c.to_string()),
        f.time_us.map_or_else(dash, |t| format!("{t:.1}")),
        f.time_us
            .filter(|_| total_us > 0.0)
            .map_or_else(dash, |t| format!("{:.1}", t / total_us * 100.0)),
        f.latency.filter(|l| *l > 0).map_or_else(dash, |l| {
            if sample_rate > 0.0 {
                format!("{:.2} ms", f64::from(l) / sample_rate * 1000.0)
            } else {
                format!("{l} smp")
            }
        }),
        if f.peak_db.is_finite() {
            format!("{:.1}", f.peak_db)
        } else {
            dash()
        },
    ]
}

fn header(theme: &Theme) -> El {
    let head = |label: &str| text(label).font(theme.ui_font(10.0, 600.0)).color(theme.text_muted());
    let names = [
        tr("common.ch"),
        "µs",
        "%",
        tr("common.latency"),
        tr("common.peak"),
        tr("common.clip"),
    ];
    row()
        .w_full()
        .px(10.0)
        .py(2.0)
        .gap(6.0)
        .child(head(tr("common.node")).grow(1.0))
        .children(names.iter().zip(COL_W).map(|(n, w)| head(n).w(w)))
}

fn table_row(theme: &Theme, label: &str, f: &Figures, dp: &DspPerfState, odd: bool) -> El {
    let mut line = row().w_full().h(22.0).px(10.0).gap(6.0).center_y().radius(4.0).child(
        text(label)
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text())
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );

    if odd {
        line = line.fill(set_alpha(theme.text(), 0.04));
    }

    for (value, w) in cells(f, dp.total_processing_us, dp.sample_rate).into_iter().zip(COL_W) {
        let tint = if value == DASH {
            theme.text_muted()
        } else {
            theme.text_secondary()
        };
        line = line.child(text(value).font(theme.ui_font(11.0, 500.0)).color(tint).w(w));
    }

    let tint = if f.clipped { theme.error() } else { theme.success() };
    line.child(
        row()
            .w(COL_W[5])
            .gap(4.0)
            .center_y()
            .child(el().size(7.0, 7.0).radius(3.5).fill(tint))
            .children(f.clipped.then(|| {
                text(f.clip_count.to_string())
                    .font(theme.ui_font(11.0, 600.0))
                    .color(tint)
            })),
    )
}

fn group_title(theme: &Theme, title: &str) -> El {
    row()
        .w_full()
        .px(10.0)
        .pt(6.0)
        .pb(2.0)
        .child(text(title).font(theme.ui_font(10.5, 700.0)).color(theme.accent()))
}

/// The table for the latest frame: the chain's input, then each chain's nodes.
pub(super) fn build_node_table(s: &AppState, theme: &Theme, dp: &DspPerfState) -> El {
    let levels = s.levels();
    let input = Figures {
        peak_db: dp.input_raw_peak_10s,
        clipped: levels.input.clipped,
        clip_count: levels.input.clip_count,
        ..Default::default()
    };
    let mut table = col().w_full().gap(1.0).child(header(theme)).child(table_row(
        theme,
        tr("effects.chainInput"),
        &input,
        dp,
        false,
    ));
    // The active preset's group comes before the other rigs'.
    let active = s.client.active_preset_id.as_str();
    let group_of = |n: &RosterNode| match n.scope.as_str() {
        "pre" => (0, String::new()),
        "post" => (3, String::new()),
        _ if n.preset_id == active => (1, n.preset_id.clone()),
        _ => (2, n.preset_id.clone()),
    };
    let mut groups: std::collections::BTreeMap<(u8, String), Vec<&RosterNode>> = Default::default();

    for n in &dp.sld_roster {
        groups.entry(group_of(n)).or_default().push(n);
    }

    for ((rank, preset_id), mut nodes) in groups {
        let preset = s.client.active_preset.as_ref().filter(|p| p.id == preset_id);
        let graph = preset.map(|p| &p.graph).filter(|_| rank == 1);

        if let Some(graph) = graph {
            let order = signal_order(graph);
            nodes.sort_by_key(|n| order.get(&n.node_id).copied().unwrap_or(9_999));
        } else if rank != 2 {
            nodes.sort_by_key(|n| global_rank(&n.node_id));
        }

        let title = match rank {
            0 => tr("effects.globalPreChain").to_string(),
            3 => tr("effects.globalPostChain").to_string(),
            _ => preset
                .map(|p| p.name.clone())
                .or_else(|| {
                    s.client
                        .preset_list
                        .iter()
                        .find(|p| p.id == preset_id)
                        .map(|p| p.name.clone())
                })
                .unwrap_or(preset_id),
        };

        table = table.child(group_title(theme, &title));

        for (i, n) in nodes.into_iter().enumerate() {
            let key = n.key();
            let level = levels.nodes.get(&key).copied().unwrap_or_default();
            let mut label = node_name(s, graph.and_then(|g| g.find_node(&n.node_id)), &n.node_id, &n.node_type);

            if let Some((splitter, port)) = graph.and_then(|g| branch_of(g, &n.node_id)) {
                let name = node_name(s, Some(splitter), &splitter.id, &splitter.node_type);
                label.push_str(&tr_args("effects.ch", &[("splitterName", &name), ("fromPort", &port)]));
            }

            let figures = Figures {
                channels: Some(level.channel_count),
                time_us: dp.node_times_us.get(&key).copied(),
                latency: dp.node_latency_samples.get(&key).copied(),
                peak_db: dp.node_peak_10s.get(&key).map_or(level.peak_db, |(p, _)| *p),
                clipped: level.clipped,
                clip_count: level.clip_count,
            };
            table = table.child(table_row(theme, &label, &figures, dp, i % 2 == 1));
        }
    }

    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, node_type: &str) -> GraphNode {
        GraphNode {
            id: id.into(),
            node_type: node_type.into(),
            ..Default::default()
        }
    }

    fn edge(from: &str, to: &str, from_port: i32) -> GraphEdge {
        GraphEdge {
            from: from.into(),
            to: to.into(),
            from_port,
            to_port: 0,
        }
    }

    #[test]
    fn nodes_follow_the_signal_and_name_their_branch() {
        let graph = SignalGraph {
            nodes: vec![
                node("mix", "m"),
                node("b", "x"),
                node("a", "x"),
                node("split", GUID_SPLITTER),
                node(INPUT_NODE_ID, "input"),
            ],
            edges: vec![
                edge(INPUT_NODE_ID, "split", 0),
                edge("split", "a", 0),
                edge("split", "b", 1),
                edge("a", "mix", 0),
                edge("b", "mix", 0),
            ],
            ..Default::default()
        };
        let order = signal_order(&graph);
        assert_eq!(order[INPUT_NODE_ID], 0);
        assert_eq!(order["split"], 1);
        assert_eq!(order["mix"], 4);
        assert_eq!(
            branch_of(&graph, "b").map(|(n, p)| (n.id.as_str(), p)),
            Some(("split", 2))
        );
        assert!(branch_of(&graph, "mix").is_none());
        assert!(branch_of(&graph, "split").is_none());
    }

    #[test]
    fn a_node_that_did_not_run_shows_dashes() {
        let idle = Figures {
            channels: Some(0),
            latency: Some(0),
            peak_db: -120.0,
            ..Default::default()
        };
        assert_eq!(cells(&idle, 500.0, 48000.0), ["—", "—", "—", "—", "-120.0"]);
        let ran = Figures {
            channels: Some(2),
            time_us: Some(50.0),
            latency: Some(48),
            peak_db: -6.04,
            ..Default::default()
        };
        assert_eq!(cells(&ran, 200.0, 48000.0), ["2", "50.0", "25.0", "1.00 ms", "-6.0"]);
        assert_eq!(cells(&ran, 0.0, 0.0)[2..4], ["—".to_string(), "48 smp".to_string()]);
    }
}
