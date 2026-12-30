use crate::model::{GraphEdge, INPUT_NODE_ID, OUTPUT_NODE_ID, SignalGraph};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug)]
pub enum ChainItem {
    Node {
        node_id: String,
    },
    Parallel {
        split_node_id: String,
        join_node_id: String,
        branches: Vec<ChainBranch>,
    },
}

impl ChainItem {
    /// Whether this is the node, or a parallel block with it inside.
    pub fn holds(&self, id: &str) -> bool {
        match self {
            ChainItem::Node { node_id } => node_id == id,
            ChainItem::Parallel {
                split_node_id,
                join_node_id,
                branches,
            } => {
                split_node_id == id
                    || join_node_id == id
                    || branches.iter().any(|b| b.items.iter().any(|item| item.holds(id)))
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChainBranch {
    pub items: Vec<ChainItem>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Clone, Debug, Default)]
pub struct ChainLayout {
    pub items: Vec<ChainItem>,
    pub edges: Vec<GraphEdge>,
}

struct GraphIndex<'a> {
    outgoing: BTreeMap<&'a str, Vec<GraphEdge>>,
}

impl<'a> GraphIndex<'a> {
    fn new(graph: &'a SignalGraph) -> Self {
        let mut outgoing: BTreeMap<&'a str, Vec<GraphEdge>> = BTreeMap::new();

        for e in &graph.edges {
            if !e.from.is_empty() && !e.to.is_empty() {
                outgoing.entry(e.from.as_str()).or_default().push(e.clone());
            }
        }

        for edges in outgoing.values_mut() {
            edges.sort_by(|a, b| {
                a.from_port
                    .cmp(&b.from_port)
                    .then_with(|| a.to_port.cmp(&b.to_port))
                    .then_with(|| a.to.cmp(&b.to))
            });
        }

        Self { outgoing }
    }

    fn out(&self, id: &str) -> &[GraphEdge] {
        self.outgoing.get(id).map(|v| v.as_slice()).unwrap_or(&[])
    }

    fn primary(&self, id: &str) -> Option<&GraphEdge> {
        let outs = self.out(id);

        if outs.is_empty() {
            return None;
        }

        outs.iter().find(|e| e.from_port == 0).or_else(|| outs.first())
    }

    fn is_split(&self, id: &str) -> bool {
        self.out(id).len() >= 2
    }
}

fn walk_branch(g: &GraphIndex<'_>, start: &str) -> Vec<String> {
    let mut path = Vec::new();
    let mut visited = HashSet::new();
    let mut cur = start.to_string();

    for _ in 0..500 {
        if cur.is_empty() || !visited.insert(cur.clone()) || cur == OUTPUT_NODE_ID {
            break;
        }

        path.push(cur.clone());

        match g.primary(&cur) {
            Some(e) => cur = e.to.clone(),
            None => break,
        }
    }

    path
}

fn find_join(g: &GraphIndex<'_>, split_id: &str) -> Option<String> {
    let outs = g.out(split_id);

    if outs.len() < 2 {
        return None;
    }

    let mut paths = Vec::new();

    for e in outs {
        if !e.to.is_empty() && e.to != OUTPUT_NODE_ID {
            paths.push(walk_branch(g, &e.to));
        }
    }

    if paths.len() < 2 {
        return None;
    }

    let mut candidates: HashSet<String> = paths[0].iter().cloned().collect();

    for p in &paths[1..] {
        let other: HashSet<&str> = p.iter().map(|s| s.as_str()).collect();
        candidates.retain(|id| other.contains(id.as_str()));
    }

    candidates.remove(split_id);
    paths[0].iter().find(|id| candidates.contains(*id)).cloned()
}

fn build_parallel(g: &GraphIndex<'_>, split_id: &str, depth: usize) -> Option<ChainItem> {
    if depth > 16 {
        return None;
    }

    let join_id = find_join(g, split_id)?;
    let mut branches = Vec::new();

    for first in g.out(split_id) {
        let mut branch = ChainBranch {
            items: Vec::new(),
            edges: Vec::new(),
        };
        let mut edge = Some(first.clone());
        let mut visited: HashSet<String> = HashSet::new();
        visited.insert(split_id.to_string());

        for _ in 0..200 {
            let Some(cur_edge) = edge else { break };
            branch.edges.push(cur_edge.clone());
            let next_id = cur_edge.to.clone();

            if next_id == join_id || next_id == OUTPUT_NODE_ID || !visited.insert(next_id.clone()) {
                break;
            }

            if g.is_split(&next_id)
                && let Some(nested) = build_parallel(g, &next_id, depth + 1)
            {
                let nested_join = match &nested {
                    ChainItem::Parallel { join_node_id, .. } => join_node_id.clone(),
                    _ => next_id.clone(),
                };

                branch.items.push(nested);
                edge = g.primary(&nested_join).cloned();
                continue;
            }

            branch.items.push(ChainItem::Node {
                node_id: next_id.clone(),
            });
            edge = g.primary(&next_id).cloned();
        }

        branches.push(branch);
    }

    Some(ChainItem::Parallel {
        split_node_id: split_id.to_string(),
        join_node_id: join_id,
        branches,
    })
}

/// The nodes the chain draws, in drawing order: a split's branches one after the other, then what
/// follows where they join. Without the chain's two ends.
pub fn drawn_order(graph: &SignalGraph) -> Vec<String> {
    fn collect(items: &[ChainItem], out: &mut Vec<String>) {
        for it in items {
            match it {
                ChainItem::Node { node_id } => out.push(node_id.clone()),
                ChainItem::Parallel {
                    split_node_id,
                    join_node_id,
                    branches,
                    ..
                } => {
                    out.push(split_node_id.clone());

                    for b in branches {
                        collect(&b.items, out);
                    }

                    out.push(join_node_id.clone());
                }
            }
        }
    }
    let mut out = Vec::new();
    collect(&build_chain_layout(graph).items, &mut out);
    out
}

/// Every node as the signal reaches it: `drawn_order`, then those it leaves out.
pub fn chain_order(graph: &SignalGraph) -> Vec<String> {
    let mut out = drawn_order(graph);

    for node in &graph.nodes {
        if !out.contains(&node.id) {
            out.push(node.id.clone());
        }
    }

    out
}

/// Walks a `SignalGraph` from `input` to `output` into drawable serial/parallel items.
pub fn build_chain_layout(graph: &SignalGraph) -> ChainLayout {
    let g = GraphIndex::new(graph);
    let mut layout = ChainLayout::default();
    let mut visited = HashSet::new();
    let mut cur = INPUT_NODE_ID.to_string();

    for _ in 0..500 {
        if cur.is_empty() || !visited.insert(cur.clone()) {
            break;
        }

        if cur != OUTPUT_NODE_ID
            && g.is_split(&cur)
            && let Some(par) = build_parallel(&g, &cur, 0)
        {
            let join_id = match &par {
                ChainItem::Parallel { join_node_id, .. } => join_node_id.clone(),
                _ => cur.clone(),
            };

            layout.items.push(par);
            visited.insert(join_id.clone());

            if let Some(edge) = g.primary(&join_id) {
                layout.edges.push(edge.clone());
                cur = edge.to.clone();
                continue;
            }

            break;
        }

        layout.items.push(ChainItem::Node { node_id: cur.clone() });

        if cur == OUTPUT_NODE_ID {
            break;
        }

        match g.primary(&cur) {
            Some(edge) => {
                layout.edges.push(edge.clone());
                cur = edge.to.clone();
            }
            None => break,
        }
    }

    // Ensure Input and Output always exist visually even on empty graphs
    if layout.items.is_empty() {
        layout.items.push(ChainItem::Node {
            node_id: INPUT_NODE_ID.to_string(),
        });
        layout.edges.push(GraphEdge {
            from: INPUT_NODE_ID.to_string(),
            to: OUTPUT_NODE_ID.to_string(),
            from_port: 0,
            to_port: 0,
        });
        layout.items.push(ChainItem::Node {
            node_id: OUTPUT_NODE_ID.to_string(),
        });
    }

    layout
}
