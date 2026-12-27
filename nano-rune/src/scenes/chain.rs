//! Scenes that build a signal chain through the engine.

use soundshed_nano_rune_ui::app_state::AppState;
use soundshed_nano_rune_ui::model::{self, DensityMode};
use soundshed_nano_rune_ui::model_ext;

/// Runs the engine for up to `seconds`, or until `done`.
pub fn pump(s: &mut AppState, seconds: f32, done: impl Fn(&AppState) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f32(seconds);

    while std::time::Instant::now() < deadline && !done(s) {
        s.poll_engine();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

/// A chain long enough to wrap at any window size, with a split in it and effects on both branches.
pub fn long_split_chain(s: &mut AppState) {
    use model_ext::{GUID_DYNAMICS_GATE, GUID_HARMONIZER, GUID_MULTIBAND_COMP, GUID_MULTIBAND_DIST, GUID_PITCH_SHIFT};
    s.client.theme = "dark".to_string();
    s.client.density = DensityMode::Auto;
    let nodes = |s: &AppState| s.client.active_preset.as_ref().map_or(0, |p| p.graph.nodes.len());
    let into_output = |s: &AppState| {
        let graph = &s.client.active_preset.as_ref()?.graph;
        graph.edges.iter().find(|e| e.to == model::OUTPUT_NODE_ID).cloned()
    };
    let add = |s: &mut AppState, guid: &str| {
        let had = nodes(s);
        s.proto.add_node_end(&mut s.client, guid);
        pump(s, 1.0, |s| nodes(s) > had);
    };

    for guid in [GUID_DYNAMICS_GATE, GUID_MULTIBAND_COMP, model::GUID_PARAMETRIC_EQ] {
        add(s, guid);
    }

    if let Some(edge) = into_output(s) {
        let had = nodes(s);
        s.proto.split_edge(&edge);
        pump(s, 1.0, |s| nodes(s) > had);
    }

    let splitter = s.client.active_preset.as_ref().and_then(|p| {
        p.graph
            .nodes
            .iter()
            .find(|n| model::is_splitter_type(&n.node_type))
            .map(|n| n.id.clone())
    });

    if let Some(splitter) = splitter {
        for (port, guid) in [(0, GUID_MULTIBAND_DIST), (1, GUID_PITCH_SHIFT), (1, GUID_HARMONIZER)] {
            let edge = s.client.active_preset.as_ref().and_then(|p| {
                p.graph
                    .edges
                    .iter()
                    .find(|e| e.from == splitter && e.from_port == port)
                    .cloned()
            });

            if let Some(edge) = edge {
                let had = nodes(s);
                s.proto.add_node_on_edge(&mut s.client, guid, &edge);
                pump(s, 1.0, |s| nodes(s) > had);
            }
        }
    }

    for guid in [
        model::GUID_GRAPHIC_EQ,
        model::GUID_SIMPLE_CAB,
        model_ext::GUID_SPATIAL_3D,
    ] {
        add(s, guid);
    }
}
