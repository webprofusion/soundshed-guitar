use super::*;

mod library_resource_tests {
    use super::*;

    #[test]
    fn creator_and_origin_read_as_in_the_other_uis() {
        for (metadata, creator, origin) in [
            (
                json!({"creatorName": "Sam", "creator": "x", "provider": "tone3000"}),
                "Sam",
                "tone3000",
            ),
            (json!({"modeledBy": " Ann "}), "Ann", "local"),
            (json!({"provider": "factory-archives"}), "", "imported"),
            (json!({"provider": "tone3000"}), "", "tone3000"),
            (json!({"provider": "built-in"}), "", "built-in"),
            (json!({"origin": "folder-browser"}), "", "local"),
        ] {
            let entry = json!({"id": "a", "filePath": "C:/amps/a.nam", "inUse": true, "metadata": metadata});
            let r = parse_library_resource("nam", &entry).unwrap();
            assert_eq!(
                (r.creator.as_str(), r.origin.as_str(), r.in_use),
                (creator, origin, true),
                "{metadata}"
            );
        }
    }

    #[test]
    fn global_chain_nodes_default_to_enabled_when_field_is_omitted() {
        // PresetTypesJson.h omits `"enabled"` whenever `node.enabled == true`.
        let global_chain = json!({
            "inputGain": 1.5,
            "outputGain": -2.0,
            "preChainGraph": {
                "nodes": [
                    { "id": "global_gate", "params": { "threshold": -48.0 } },
                    { "id": "global_pickup", "params": { "amount": 0.5 } },
                    { "id": "global_transpose", "params": { "semitones": -3.0, "mix": 0.5, "engine": 0.0, "smoothChords": 1.0, "toneCorrection": 150.0 } }
                ]
            },
            "postChainGraph": {
                "nodes": [
                    { "id": "global_eq", "params": { "lowGain": 2.0, "highShape": 2, "bands": 2, "band8Type": 5, "band8Freq": 3300.0 } },
                    { "id": "global_doubler", "params": { "time": 12.0 } }
                ]
            }
        });

        let mut gc = GlobalChainConfig::default();
        parse_global_chain(&global_chain, &mut gc);
        assert!(gc.gate_enabled);
        assert!(gc.pickup_enabled);
        assert_eq!(gc.transpose_semitones, -3.0);
        assert_eq!(gc.transpose_mix, 0.5);
        assert!(!gc.transpose_low_latency);
        assert!(gc.transpose_smooth_chords);
        assert_eq!(gc.transpose_tone_correction, 150.0);
        assert!(gc.eq_enabled);
        assert_eq!((gc.eq_bands[0].gain_db, gc.eq_bands[3].type_value), (2.0, 2.0));
        assert_eq!(gc.eq_band_count, 8);
        assert_eq!((gc.eq_bands[7].type_value, gc.eq_bands[7].freq_hz), (5.0, 3300.0));
        assert!(gc.doubler_enabled);

        // Explicit `"enabled": false` and legacy `"bypassed": true` must still turn stages off.
        let disabled_chain = json!({
            "preChainGraph": {
                "nodes": [
                    { "id": "global_gate", "enabled": false, "params": { "threshold": -48.0 } },
                    { "id": "global_transpose", "enabled": false, "params": { "semitones": -3.0 } }
                ]
            },
            "postChainGraph": {
                "nodes": [
                    { "id": "global_eq", "bypassed": true },
                    { "id": "global_doubler", "bypassed": false, "params": { "time": 15.0 } }
                ]
            }
        });

        parse_global_chain(&disabled_chain, &mut gc);
        assert!(!gc.gate_enabled);
        assert_eq!(gc.transpose_semitones, 0.0);
        assert!(!gc.eq_enabled);
        assert!(gc.doubler_enabled);
    }

    #[test]
    fn composite_preset_activates_edit_mode_and_resolves_legacy_effect_aliases() {
        let mut state = ClientState::default();
        let composite_preset = json!({
            "id": "clean-jazz-channel",
            "name": "Clean Jazz Channel",
            "category": "channel",
            "graph": {
                "nodes": [
                    { "id": "in", "type": "input" },
                    { "id": "comp", "type": "compressor_opto" },
                    { "id": "amp", "type": "amp_nam" },
                    { "id": "cab", "type": "cab_ir" },
                    { "id": "verb", "type": "reverb_room" },
                    { "id": "out", "type": "output" }
                ],
                "edges": []
            },
            "composite": {
                "effectCategory": "channel",
                "exposedParams": [],
                "exposedResources": []
            }
        });
        let p = parse_preset(&composite_preset);
        assert_eq!(
            p.graph.find_node("comp").unwrap().node_type,
            "9651c79e-6530-4c23-9150-aa4c0ff2f1d8"
        );
        assert_eq!(
            p.graph.find_node("amp").unwrap().node_type,
            "49ea214c-91e6-41f9-bd27-ad6eec0ae90a"
        );
        assert_eq!(p.graph.find_node("cab").unwrap().node_type, GUID_IR_CAB);
        assert_eq!(
            p.graph.find_node("verb").unwrap().node_type,
            "7467cbf1-6c7f-4f07-b5dd-a303d25b475c"
        );

        state.active_preset = Some(p);
        state.active_preset_dirty = true;
        sync_composite_edit_from_active_preset(&mut state);
        assert!(state.ext.composite_edit.active);
        assert_eq!(state.ext.composite_edit.composite_id, "clean-jazz-channel");
        assert_eq!(state.ext.composite_edit.name, "Clean Jazz Channel");
        assert!(state.ext.composite_edit.dirty);

        // Loading a normal preset exits composite edit mode cleanly.
        state.active_preset = Some(parse_preset(&json!({ "id": "p1", "name": "Normal" })));
        sync_composite_edit_from_active_preset(&mut state);
        assert!(!state.ext.composite_edit.active);
    }

    #[test]
    fn preset_saved_updates_active_preset_and_marks_summary_as_user() {
        let mut state = ClientState {
            active_preset_id: "factory-1".to_string(),
            preset_list: vec![PresetSummary {
                id: "factory-1".to_string(),
                name: "Factory Crunch".to_string(),
                category: "Factory".to_string(),
                source: "factory".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };

        let msg = json!({
            "type": "presetSaved",
            "sceneId": "scene-1",
            "preset": {
                "id": "user-copy-1",
                "name": "My Crunch Copy",
                "category": "User",
                "description": "Tweaked",
                "tags": ["rhythm"],
                "graph": { "nodes": [], "edges": [] }
            }
        });
        apply_preset_saved_message(&mut state, &msg);

        assert_eq!(state.active_preset_id, "user-copy-1");
        let summary = state
            .find_preset_summary("user-copy-1")
            .expect("user copy in preset_list");
        assert_eq!(summary.source, "user");
        assert_eq!(summary.name, "My Crunch Copy");
        assert!(!state.active_preset_dirty);
        assert!(!state.active_preset_created);
    }

    #[test]
    fn effect_presets_arriving_before_catalog_survive_catalog_load() {
        let mut state = ClientState::default();
        let presets_msg = json!({
            "type": "effectPresets",
            "byEffectType": {
                "noise_gate": [
                    { "id": "user-gate-1", "name": "A2Gate", "parameters": { "threshold": -45.0 } }
                ]
            }
        });
        state.cached_effect_presets = Some(presets_msg.clone());
        apply_effect_presets_to_catalog(&mut state, &presets_msg);
        assert!(state.catalog.is_empty());

        // Catalog arrives later with canonical GUID for Noise Gate.
        let gate_guid = canonical_effect_type("noise_gate").to_string();
        let catalog = vec![EffectTypeInfo {
            effect_type: gate_guid.clone(),
            name: "Noise Gate".to_string(),
            presets: vec![EffectPresetInfo {
                id: "factory-tight".to_string(),
                name: "Tight".to_string(),
                source: "factory".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        replace_catalog_preserving_presets(&mut state, catalog);

        let eff = state.find_effect_type(&gate_guid).expect("noise gate in catalog");
        assert!(
            eff.presets
                .iter()
                .any(|p| p.id == "factory-tight" && p.source == "factory")
        );
        assert!(eff.presets.iter().any(|p| p.id == "user-gate-1" && p.name == "A2Gate"));
    }

    #[test]
    fn effect_response_falls_back_to_request_id_prefix_for_node_id() {
        let mut client = ClientState::default();
        let mut proto = ProtocolClient::new(None);
        let msg = json!({
            "type": "effectResponse",
            "requestId": "resp:cab-node-42",
            "effectType": "116e750c-560e-4f0c-85a1-0cc6969ef364",
            "frequencies": [20.0, 100.0, 1000.0, 10000.0],
            "magnitudesDb": [-18.0, 2.5, -1.0, -24.0]
        });
        assert!(proto.apply_message(&msg, &mut client));
        let curve = client.response_curve.expect("response_curve populated");
        assert_eq!(curve.node_id, "cab-node-42");
        assert_eq!(curve.freqs_hz.len(), 4);
        assert_eq!(curve.mags_db.len(), 4);
    }

    #[test]
    fn a_chosen_background_picture_is_kept_as_a_setting() {
        let mut proto = ProtocolClient::new(None);
        let mut client = ClientState::default();
        let url = "ui-backgrounds/0123456789abcdef.png";
        let chosen = |url: &str| json!({ "type": "uiBackgroundImageSelected", "url": url });
        proto.apply_message(&chosen("elsewhere.png"), &mut client);
        assert!(client.ext.app_settings.is_empty() && client.ext.visualizer_bg_image.is_empty());
        proto.apply_message(&chosen(url), &mut client);
        assert_eq!(client.ext.app_settings["ui.visualizerBackground.image"], url);
        assert_eq!(client.ext.visualizer_bg_image, url);
        proto.clear_ui_background_image(&mut client);
        assert!(client.ext.app_settings.is_empty() && client.ext.visualizer_bg_image.is_empty());
    }

    #[test]
    fn an_input_profile_shows_the_peak_it_was_made_from() {
        let mut client = ClientState::default();
        ProtocolClient::new(None).apply_message(
            &json!({
                "type": "inputLevelling",
                "activeId": "p1",
                "profiles": [{ "id": "p1", "name": "Strat", "capturedPeakDbfs": -18.5, "gainDb": 6.5 }],
            }),
            &mut client,
        );
        let profile = &client.ext.input_levelling.profiles[0];
        assert_eq!((profile.peak_dbfs, profile.trim_db), (Some(-18.5), 6.5));
    }
}
