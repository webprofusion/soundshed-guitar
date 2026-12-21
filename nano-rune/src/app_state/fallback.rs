use super::*;

pub(super) fn pick_initial_node(client: &ClientState) -> String {
    let Some(p) = &client.active_preset else {
        return String::new();
    };

    // Prefer an amp node so the effect editor opens with rich controls & artwork
    for n in &p.graph.nodes {
        if n.id == INPUT_NODE_ID || n.id == OUTPUT_NODE_ID {
            continue;
        }

        if let Some(info) = client.find_effect_type(&n.node_type)
            && info.category.eq_ignore_ascii_case("amp")
        {
            return n.id.clone();
        }
    }

    p.graph
        .nodes
        .iter()
        .find(|n| n.id != INPUT_NODE_ID && n.id != OUTPUT_NODE_ID)
        .map(|n| n.id.clone())
        .unwrap_or_else(|| INPUT_NODE_ID.to_string())
}

/// Fallback rich demo state only used if `soundshed_rune_bridge.dll` is unavailable.
pub(super) fn seed_fallback_state(client: &mut ClientState) {
    client.have_state = true;
    client.active_preset_id = "demo-black-album".to_string();
    client.active_scene_id = "solo".to_string();
    client.preset_list = vec![
        PresetSummary {
            id: "demo-black-album".to_string(),
            name: tr("app.blackAlbumFullRig").to_string(),
            category: "Metal".to_string(),
            source: "factory".to_string(),
            description: tr("app.highGainScoopedThrashTone").to_string(),
            tags: vec!["metal".to_string(), "high-gain".to_string()],
            ..Default::default()
        },
        PresetSummary {
            id: "demo-clean".to_string(),
            name: tr("app.warmStudioClean").to_string(),
            category: "Clean".to_string(),
            source: "factory".to_string(),
            description: tr("app.sparklingCleanWithRoomAmbience").to_string(),
            tags: vec!["clean".to_string()],
            ..Default::default()
        },
    ];
    let graph = SignalGraph {
        nodes: vec![
            GraphNode {
                id: INPUT_NODE_ID.to_string(),
                node_type: "input".to_string(),
                enabled: true,
                ..Default::default()
            },
            GraphNode {
                id: "gate1".to_string(),
                node_type: "noise-gate".to_string(),
                title: tr("common.noiseGate").to_string(),
                enabled: true,
                params: BTreeMap::from([("threshold".to_string(), -52.0), ("release".to_string(), 65.0)]),
                ..Default::default()
            },
            GraphNode {
                id: "amp1".to_string(),
                node_type: GUID_NAM_AMP.to_string(),
                title: tr("app.metalGuitarMixReady").to_string(),
                enabled: true,
                params: BTreeMap::from([
                    ("input".to_string(), 7.68),
                    ("output".to_string(), -2.16),
                    ("bass".to_string(), -3.70),
                    ("mid".to_string(), -1.80),
                    ("treble".to_string(), 0.0),
                    ("presence".to_string(), -2.50),
                ]),
                ..Default::default()
            },
            GraphNode {
                id: "eq1".to_string(),
                node_type: GUID_PARAMETRIC_EQ.to_string(),
                title: tr("app.parametricEq").to_string(),
                enabled: true,
                params: BTreeMap::from([
                    ("lowFreq".to_string(), 110.0),
                    ("lowGain".to_string(), 2.4),
                    ("lowMidFreq".to_string(), 420.0),
                    ("lowMidGain".to_string(), -3.2),
                    ("highMidFreq".to_string(), 2200.0),
                    ("highMidGain".to_string(), 3.0),
                    ("highFreq".to_string(), 6500.0),
                    ("highGain".to_string(), 1.5),
                ]),
                ..Default::default()
            },
            GraphNode {
                id: OUTPUT_NODE_ID.to_string(),
                node_type: "output".to_string(),
                enabled: true,
                ..Default::default()
            },
        ],
        edges: vec![
            GraphEdge {
                from: INPUT_NODE_ID.to_string(),
                to: "gate1".to_string(),
                from_port: 0,
                to_port: 0,
            },
            GraphEdge {
                from: "gate1".to_string(),
                to: "amp1".to_string(),
                from_port: 0,
                to_port: 0,
            },
            GraphEdge {
                from: "amp1".to_string(),
                to: "eq1".to_string(),
                from_port: 0,
                to_port: 0,
            },
            GraphEdge {
                from: "eq1".to_string(),
                to: OUTPUT_NODE_ID.to_string(),
                from_port: 0,
                to_port: 0,
            },
        ],
    };
    client.active_preset = Some(Preset {
        id: "demo-black-album".to_string(),
        name: tr("app.blackAlbumFullRig").to_string(),
        category: "Metal".to_string(),
        description: tr("app.demoPreset").to_string(),
        tags: Vec::new(),
        designed_peak_input_dbfs: None,
        graph: graph.clone(),
        scenes: vec![
            PresetScene {
                id: "rhythm".to_string(),
                title: tr("common.rhythm").to_string(),
                graph: graph.clone(),
            },
            PresetScene {
                id: "solo".to_string(),
                title: tr("common.solo").to_string(),
                graph,
            },
        ],
        active_scene_id: "solo".to_string(),
        raw: None,
    });
    client.catalog = vec![
        EffectTypeInfo {
            effect_type: GUID_NAM_AMP.to_string(),
            name: tr("app.neuralAmpNam").to_string(),
            category: "amp".to_string(),
            requires_resource: true,
            resource_type: "nam".to_string(),
            parameters: vec![
                EffectParamInfo {
                    key: "input".into(),
                    name: tr("common.input").into(),
                    unit: "dB".into(),
                    group: tr("common.level").into(),
                    min_value: -24.0,
                    max_value: 24.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "output".into(),
                    name: tr("common.output").into(),
                    unit: "dB".into(),
                    group: tr("common.level").into(),
                    min_value: -24.0,
                    max_value: 24.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "bass".into(),
                    name: tr("common.bass").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "mid".into(),
                    name: tr("app.mid").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "treble".into(),
                    name: tr("app.treble").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "presence".into(),
                    name: tr("app.presence").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        EffectTypeInfo {
            effect_type: GUID_PARAMETRIC_EQ.to_string(),
            name: tr("app.parametricEq").to_string(),
            category: "eq".to_string(),
            parameters: vec![
                EffectParamInfo {
                    key: "lowFreq".into(),
                    name: tr("app.lowFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.low").into(),
                    min_value: 20.0,
                    max_value: 500.0,
                    default_value: 100.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "lowGain".into(),
                    name: tr("app.lowGain").into(),
                    unit: "dB".into(),
                    group: tr("common.low").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "lowMidFreq".into(),
                    name: tr("app.lowMidFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.lowMid").into(),
                    min_value: 100.0,
                    max_value: 2000.0,
                    default_value: 400.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "lowMidGain".into(),
                    name: tr("app.lowMidGain").into(),
                    unit: "dB".into(),
                    group: tr("common.lowMid").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highMidFreq".into(),
                    name: tr("app.highMidFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.highMid").into(),
                    min_value: 500.0,
                    max_value: 8000.0,
                    default_value: 2000.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highMidGain".into(),
                    name: tr("app.highMidGain").into(),
                    unit: "dB".into(),
                    group: tr("common.highMid").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highFreq".into(),
                    name: tr("app.highFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.high").into(),
                    min_value: 1500.0,
                    max_value: 18000.0,
                    default_value: 6000.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highGain".into(),
                    name: tr("app.highGain").into(),
                    unit: "dB".into(),
                    group: tr("common.high").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        EffectTypeInfo {
            effect_type: "noise-gate".to_string(),
            name: tr("common.noiseGate").to_string(),
            category: "dynamics".to_string(),
            parameters: vec![
                EffectParamInfo {
                    key: "threshold".into(),
                    name: tr("app.threshold2").into(),
                    unit: "dB".into(),
                    group: tr("common.gate2").into(),
                    min_value: -90.0,
                    max_value: -10.0,
                    default_value: -60.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "release".into(),
                    name: tr("app.release").into(),
                    unit: "ms".into(),
                    group: tr("common.gate2").into(),
                    min_value: 5.0,
                    max_value: 500.0,
                    default_value: 60.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    ];
}

/// The Rune UI's entry in the editors' saved view state (`uiViewState.rune`): its page and the
/// tab chosen on each page. Every field is optional on the way in, and tabs are clamped to the
/// ones that exist, so a view saved by another version restores what it can.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SavedRuneView {
    pub(super) page: Option<Page>,
    pub(super) tones_tab: Option<TonesTab>,
    pub(super) jam_section: Option<JamSection>,
    pub(super) jam_practice_tab: Option<PracticeTab>,
    pub(super) settings_tab: Option<SettingsTab>,
}
