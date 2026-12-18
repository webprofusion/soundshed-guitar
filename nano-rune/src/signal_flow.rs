//! Which nodes of the active preset are passing signal, for lighting the chain's cables: the web
//! UI's `signalPath/signalFlow.ts` and the engine's `uiclient/SignalFlow`.
//!
//! A cable carries the signal of the node it leaves. Not every node reports a level (a splitter
//! may not), so a node without a reading of its own hears what anything feeding it hears. A node
//! stays lit a little through quiet, so a gap between notes or a decaying one doesn't flicker it.
//!
//! It is on or off rather than a level, and each node's light is a Rune live value: a cable binds
//! its opacity to it, so playing starts and stops the light without a view build.

use crate::model::{ClientState, INPUT_NODE_ID, LevelReading, OUTPUT_NODE_ID};
use rune::Live;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// RMS above this counts as signal.
const LIVE_THRESHOLD_DB: f64 = -54.0;
/// How long a node stays lit through quiet.
const RELEASE: Duration = Duration::from_millis(400);
/// Levels older than this are from an engine that has stopped sending them, not a held note.
const STALE: Duration = Duration::from_millis(1000);

#[derive(Default)]
pub struct SignalFlow {
    last_heard: HashMap<String, Instant>,
    lights: RefCell<HashMap<String, Live<f32>>>,
    releasing: bool,
}

impl SignalFlow {
    /// 1 while `node_id` passes signal, 0 while it doesn't.
    pub fn light(&self, node_id: &str) -> Live<f32> {
        let on = if self.last_heard.contains_key(node_id) {
            1.0
        } else {
            0.0
        };
        self.lights
            .borrow_mut()
            .entry(node_id.to_string())
            .or_insert_with(|| Live::new(on))
            .clone()
    }

    /// Whether a lit node has gone quiet, so `update` is due again within the release.
    pub fn releasing(&self) -> bool {
        self.releasing
    }

    /// Re-reads the levels of the active preset's nodes.
    pub fn update(&mut self, client: &ClientState, now: Instant) {
        let heard = heard_nodes(client, now);

        for id in &heard {
            self.last_heard.insert(id.clone(), now);
        }

        self.last_heard.retain(|_, at| now.duration_since(*at) < RELEASE);
        self.releasing = self.last_heard.len() > heard.len();

        let graph = client.active_preset.as_ref().map(|p| &p.graph);
        let drawn =
            |id: &str| id == INPUT_NODE_ID || id == OUTPUT_NODE_ID || graph.is_some_and(|g| g.find_node(id).is_some());
        let mut lights = self.lights.borrow_mut();
        lights.retain(|id, _| drawn(id));

        for (id, light) in lights.iter() {
            light.set(if self.last_heard.contains_key(id) { 1.0 } else { 0.0 });
        }
    }
}

/// The ids of the nodes hearing signal now.
fn heard_nodes(client: &ClientState, now: Instant) -> HashSet<String> {
    let mut hearing: HashMap<&str, bool> = HashMap::new();
    let telemetry = &client.telemetry;
    let fresh = telemetry
        .input
        .vu_updated_at
        .is_some_and(|at| now.duration_since(at) < STALE);
    let Some(preset) = client.active_preset.as_ref().filter(|_| fresh) else {
        return HashSet::new();
    };
    let hears = |reading: &LevelReading| reading.rms_db > LIVE_THRESHOLD_DB;
    let graph = &preset.graph;

    hearing.insert(INPUT_NODE_ID, hears(&telemetry.input));
    hearing.insert(OUTPUT_NODE_ID, hears(&telemetry.output));

    for node in &graph.nodes {
        if let Some(reading) = telemetry
            .nodes
            .get(&format!("{}::{}", client.active_preset_id, node.id))
        {
            hearing.entry(&node.id).or_insert_with(|| hears(reading));
        }
    }

    // What feeds each node without a reading, until nothing more is heard.
    let reported: HashSet<&str> = hearing.keys().copied().collect();

    loop {
        let mut grew = false;

        for edge in &graph.edges {
            let reaches = hearing.get(edge.from.as_str()) == Some(&true);

            if reaches && !reported.contains(edge.to.as_str()) && hearing.insert(&edge.to, true) != Some(true) {
                grew = true;
            }
        }

        if !grew {
            break;
        }
    }

    hearing
        .into_iter()
        .filter(|(_, hears)| *hears)
        .map(|(id, _)| id.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GraphEdge, GraphNode, Preset};

    /// input -> split -> (a | b) -> mix -> output, where the splitter reports no level.
    fn client(now: Instant, input: f64, a: f64, b: f64) -> ClientState {
        let mut client = ClientState::default();
        let mut preset = Preset::default();

        for id in ["split", "a", "b", "mix"] {
            preset.graph.nodes.push(GraphNode {
                id: id.to_string(),
                ..Default::default()
            });
        }

        for (from, to) in [
            (INPUT_NODE_ID, "split"),
            ("split", "a"),
            ("split", "b"),
            ("a", "mix"),
            ("b", "mix"),
            ("mix", OUTPUT_NODE_ID),
        ] {
            preset.graph.edges.push(GraphEdge {
                from: from.to_string(),
                to: to.to_string(),
                ..Default::default()
            });
        }

        client.active_preset = Some(preset);
        client.active_preset_id = "p".to_string();
        let t = &mut client.telemetry;
        t.input.rms_db = input;
        t.input.vu_updated_at = Some(now);

        for (id, db) in [("a", a), ("b", b)] {
            t.nodes.insert(
                format!("p::{id}"),
                LevelReading {
                    rms_db: db,
                    ..Default::default()
                },
            );
        }

        client
    }

    #[test]
    fn a_node_with_no_reading_hears_what_feeds_it() {
        let now = Instant::now();
        let mut flow = SignalFlow::default();
        let lights = ["split", "a", "b", "mix"].map(|id| flow.light(id));
        flow.update(&client(now, -20.0, -20.0, -90.0), now);
        assert_eq!(lights.map(|l| l.get()), [1.0, 1.0, 0.0, 1.0]);
    }

    #[test]
    fn a_light_holds_through_a_gap_and_then_goes_out() {
        let now = Instant::now();
        let mut flow = SignalFlow::default();
        let light = flow.light("a");
        flow.update(&client(now, -20.0, -20.0, -20.0), now);
        assert!(!flow.releasing());
        let gap = now + Duration::from_millis(300);
        flow.update(&client(gap, -90.0, -90.0, -90.0), gap);
        assert_eq!(light.get(), 1.0);
        assert!(flow.releasing());
        let quiet = now + Duration::from_millis(450);
        flow.update(&client(quiet, -90.0, -90.0, -90.0), quiet);
        assert_eq!(light.get(), 0.0);
        assert!(!flow.releasing());
    }

    #[test]
    fn an_engine_that_stops_sending_levels_puts_the_lights_out() {
        let now = Instant::now();
        let mut flow = SignalFlow::default();
        let light = flow.light("a");
        let client = client(now, -20.0, -20.0, -20.0);
        flow.update(&client, now);
        assert_eq!(light.get(), 1.0);

        for ms in [1100, 1600] {
            flow.update(&client, now + Duration::from_millis(ms));
        }

        assert_eq!(light.get(), 0.0);
    }
}
