use super::*;

#[cfg(test)]
mod scale_guide_playback_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_press_just_after_play_counts_as_busy_until_the_engine_answers() {
        let mut sg = ScaleGuideState::default();
        assert!(!sg.play_busy());
        sg.play_requested_at = Some(Instant::now());
        assert!(sg.play_busy());
        sg.play_requested_at = Instant::now().checked_sub(Duration::from_millis(700));
        assert!(!sg.play_busy());
    }

    #[test]
    fn only_the_note_in_its_window_sounds() {
        let mut sg = ScaleGuideState {
            playing: true,
            play_notes: vec![
                ScaleGuideTimedNote {
                    string: 0,
                    fret: 3,
                    start_ms: 0.0,
                    length_ms: 600_000.0,
                    step: 0,
                    chord: -1,
                },
                ScaleGuideTimedNote {
                    string: 1,
                    fret: 5,
                    start_ms: 600_000.0,
                    length_ms: 1000.0,
                    step: 1,
                    chord: -1,
                },
            ],
            play_notes_at: Some(Instant::now()),
            ..Default::default()
        };
        assert!(sg.note_sounding(0, 3));
        assert!(sg.step_sounding(0));
        assert!(!sg.note_sounding(1, 5));
        assert!(!sg.step_sounding(1));
        assert!(!sg.note_sounding(0, 4));
        sg.clear_playback();
        assert!(!sg.note_sounding(0, 3));
        assert!(!sg.play_busy());
    }

    #[test]
    fn playback_chord_advances_ahead_of_each_bar_and_ignores_untagged_notes() {
        let mut sg = ScaleGuideState {
            playing: true,
            play_delay_ms: 200.0,
            play_notes: vec![
                ScaleGuideTimedNote {
                    string: 0,
                    fret: 5,
                    start_ms: 0.0,
                    length_ms: 250.0,
                    step: 0,
                    chord: 0,
                },
                ScaleGuideTimedNote {
                    string: 1,
                    fret: 7,
                    start_ms: 500.0,
                    length_ms: 250.0,
                    step: 1,
                    chord: 1,
                },
                ScaleGuideTimedNote {
                    string: 2,
                    fret: 5,
                    start_ms: 1000.0,
                    length_ms: 250.0,
                    step: 2,
                    chord: 2,
                },
            ],
            ..Default::default()
        };

        assert_eq!(sg.playback_chord_at(0.0), None);
        assert_eq!(sg.playback_chord_at(119.0), None);
        assert_eq!(sg.playback_chord_at(120.0), Some(0));
        assert_eq!(sg.playback_chord_at(619.0), Some(0));
        assert_eq!(sg.playback_chord_at(620.0), Some(1));
        assert_eq!(sg.playback_chord_at(1120.0), Some(2));

        sg.play_last_chord = Some(2);
        sg.clear_playback();
        assert_eq!(sg.play_last_chord, None);
    }

    #[test]
    fn listen_defaults_and_pitch_class_parsing() {
        let sg = ScaleGuideState::default();
        assert!(sg.listen_enabled, "Scale Guide listen should be on by default");
        assert!(
            sg.listen_all_positions,
            "Listen should highlight all matching notes by default"
        );

        assert_eq!(parse_pitch_class("C"), Some(0));
        assert_eq!(parse_pitch_class("C#/Db"), Some(1));
        assert_eq!(parse_pitch_class("D#/Eb"), Some(3));
        assert_eq!(parse_pitch_class("E"), Some(4));
        assert_eq!(parse_pitch_class("F#/Gb"), Some(6));
        assert_eq!(parse_pitch_class("F♯"), Some(6));
        assert_eq!(parse_pitch_class("G#/Ab"), Some(8));
        assert_eq!(parse_pitch_class("A#/Bb"), Some(10));
        assert_eq!(parse_pitch_class("B♭"), Some(10));
        assert_eq!(parse_pitch_class(""), None);
    }
}

#[cfg(test)]
mod resource_category_tests {
    use super::*;
    use crate::model::{GUID_IR_CAB, GUID_NAM_AMP, GUID_NAM_PEDAL, GraphEdge, GraphNode, LibraryResource, SignalGraph};

    fn res(id: &str, cat: &str) -> LibraryResource {
        LibraryResource {
            id: id.into(),
            category: cat.into(),
            ..Default::default()
        }
    }
    fn node(id: &str, ty: &str) -> GraphNode {
        GraphNode {
            id: id.into(),
            node_type: ty.into(),
            ..Default::default()
        }
    }
    fn edge(a: &str, b: &str) -> GraphEdge {
        GraphEdge {
            from: a.into(),
            to: b.into(),
            from_port: 0,
            to_port: 0,
        }
    }

    #[test]
    fn a_nam_amp_is_a_full_rig_without_a_cab_in_its_path() {
        let mut g = SignalGraph {
            nodes: vec![
                node("amp", GUID_NAM_AMP),
                node("cab", GUID_IR_CAB),
                node("fx", GUID_NAM_PEDAL),
            ],
            edges: vec![],
        };
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[0].clone(), "amp", "nam"),
            Some("full-rig")
        );
        g.edges.push(edge("amp", "cab"));
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[0].clone(), "amp", "nam"),
            Some("amp")
        );
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[2].clone(), "drive", "nam"),
            Some("pedal")
        );
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[1].clone(), "cab", "ir"),
            Some("cab")
        );
    }

    #[test]
    fn prev_next_steps_through_the_slots_category() {
        let list = vec![
            res("a", "amp"),
            res("p", "pedal"),
            res("f", "full-rig"),
            res("b", "Amp"),
        ];
        let ids = |v: Vec<&LibraryResource>| v.into_iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(resource_slot_nav_list(&list, Some("amp"), "a")), ["a", "b"]);
        // A loaded resource from another category keeps its own category in view.
        assert_eq!(ids(resource_slot_nav_list(&list, Some("amp"), "p")), ["p"]);
        assert_eq!(ids(resource_slot_nav_list(&list, None, "a")).len(), 4);
        // Nothing in the hinted category: every resource.
        assert_eq!(ids(resource_slot_nav_list(&list, Some("reverb"), "")).len(), 4);
    }
}

#[cfg(test)]
mod missing_resource_tests {
    use super::*;
    use crate::model::LibraryResource;
    use serde_json::json;

    #[test]
    fn names_lost_models_once_and_skips_ones_found_by_source() {
        let raw = json!({
            "signalGraph": { "nodes": [
                { "id": "amp", "resources": [{ "resourceType": "nam", "resourceId": "tone3000:9",
                    "source": { "provider": "tone3000", "providerKey": "9", "toneId": "4", "modelId": "9", "name": "Plexi" } }] },
                { "id": "cab", "resources": [{ "resourceType": "ir", "resourceId": "ir-1", "source": { "contentHash": "abc" } }] },
                { "id": "file", "resources": [{ "resourceType": "nam", "resourceId": "x", "filePath": "C:/x.nam" }] },
            ]},
            "scenes": [{ "signalGraph": { "nodes": [
                { "id": "amp", "resources": [{ "resourceType": "nam", "resourceId": "tone3000:9" }] },
            ]}}],
        });
        let mut lib: HashMap<String, Vec<LibraryResource>> = HashMap::new();
        lib.insert(
            "ir".into(),
            vec![LibraryResource {
                id: "other".into(),
                content_hash: "abc".into(),
                ..Default::default()
            }],
        );
        let missing = find_missing_resources(&raw, &lib);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].name, "Plexi");
        assert!(missing[0].fetchable());

        // In the library again: nothing missing.
        lib.insert(
            "nam".into(),
            vec![LibraryResource {
                id: "tone3000:9".into(),
                ..Default::default()
            }],
        );
        assert!(find_missing_resources(&raw, &lib).is_empty());
    }
}

#[cfg(test)]
mod tone3000_import_tests {
    use super::*;

    #[test]
    fn import_request_matches_the_web_ui_shape() {
        let tone = Tone3000Tone {
            id: "42".into(),
            title: "Plexi Crunch".into(),
            creator: "someone".into(),
            gear: "amp".into(),
            license: "CC BY".into(),
            thumbnail_url: "https://img/x.png".into(),
            ..Default::default()
        };
        let model = Tone3000Model {
            id: "7".into(),
            name: "Gain 5 / bright".into(),
            download_url: "https://dl/7".into(),
            architecture: "standard".into(),
            ..Default::default()
        };
        let req = tone3000_import_request(&tone, &model, "nam", "r1");
        assert_eq!(req["name"], "Plexi Crunch - Gain 5 / bright");
        assert_eq!(req["fileName"], "Gain-5-bright.nam");
        assert_eq!(req["subfolder"], "amp/Plexi-Crunch");
        assert_eq!(req["resourceId"], "tone3000:7");
        assert_eq!(req["metadata"]["licence"], "cc-by");
        assert_eq!(req["metadata"]["captureScope"], "amp");
        assert_eq!(req["metadata"]["groupId"], "42");
        assert_eq!(req["metadata"]["sourceUrl"], "https://www.tone3000.com/tones/42");
    }
}

/// Which community items and packs are installed, by the web UI's rules
/// (toneSharingPanel/presetLinks.ts `buildInstalledToneSharingLookup`): an install record's
/// `packId` names a pack and a `tone-sharing-api:item:<id>` record an item; a preset's
/// `toneSharingOrigin` names its item and the pack it came in.
#[cfg(test)]
mod installed_tone_sharing_tests {
    use super::*;
    use crate::model::PresetSummary;

    #[test]
    fn matches_records_and_preset_origins_like_the_web_ui() {
        let records = serde_json::json!([
            { "id": "tone-sharing-api:item:abc", "source": "toneSharingApi" },
            { "id": "tone-sharing-api:pack:p1", "packId": "p1", "source": "toneSharingApi" },
            { "id": "tone-sharing-api:item:old", "source": "legacy" }
        ]);
        let presets = vec![PresetSummary {
            id: "u1".into(),
            tone_sharing_item_id: "fromPreset".into(),
            tone_sharing_pack_id: "p2".into(),
            ..Default::default()
        }];
        let lookup = InstalledToneSharing::build(Some(&records), &presets);
        assert!(lookup.contains("preset", "abc"));
        assert!(lookup.contains("item", "fromPreset"));
        assert!(lookup.contains("pack", "p1"));
        assert!(lookup.contains("Pack", "p2"));
        assert!(
            !lookup.contains("preset", "old"),
            "only a Tone Sharing API record names an item"
        );
        assert!(
            !lookup.contains("preset", "tone-sharing-api:item:abc"),
            "the record id is not the item id"
        );
        assert!(!lookup.contains("preset", "p1"), "a pack id is not an item id");
    }
}
