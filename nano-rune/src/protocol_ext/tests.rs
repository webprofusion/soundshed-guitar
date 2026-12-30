use super::*;

mod phase1_wire_tests {
    use super::*;

    #[test]
    fn ui_background_url_validation_matches_webview() {
        assert!(is_valid_ui_background_url("ui-backgrounds/0123456789abcdef.png"));
        assert!(is_valid_ui_background_url("ui-backgrounds/abcdef0123456789.webp"));
        assert!(!is_valid_ui_background_url("ui-backgrounds/../secret.png"));
        assert!(!is_valid_ui_background_url("ui-backgrounds/short.png"));
        assert!(!is_valid_ui_background_url("ui-backgrounds/0123456789ABCDEF.png"));
        assert!(!is_valid_ui_background_url("images/other.png"));
    }

    #[test]
    fn the_other_input_hint_stays_until_it_is_answered_or_the_signal_ends() {
        let mut st = ClientState::default();
        st.ext.environment.standalone = true;
        st.ext.input_mode.mode = "mono1".to_string();
        st.ext.input_mode.input_channels = 2;
        let heard = json!({ "activeChannel": 1, "selectedChannel": 0, "suggestedMode": "mono2" });

        apply_extended_message("otherInputSignalDetected", &heard, &mut st);
        assert_eq!(st.ext.other_input_hint.suggested_mode.as_deref(), Some("mono2"));
        apply_extended_message("otherInputSignalEnded", &json!({}), &mut st);
        assert!(st.ext.other_input_hint.suggested_mode.is_none());

        apply_extended_message("otherInputSignalDetected", &heard, &mut st);
        assert!(
            st.ext.other_input_hint.suggested_mode.is_some(),
            "the next signal asks again"
        );

        st.ext.other_input_hint.suggested_mode = None;
        st.ext.other_input_hint.dismissed_pair = Some("mono1->mono2".to_string());
        apply_extended_message("otherInputSignalDetected", &heard, &mut st);
        assert!(
            st.ext.other_input_hint.suggested_mode.is_none(),
            "dismissed stays dismissed"
        );
    }

    #[test]
    fn a_community_tone_without_some_models_names_them() {
        let mut st = ClientState::default();
        let gone = json!(["Old Amp", "Old Cab"]);

        apply_extended_message("presetArchivePreviewed", &json!({ "title": "Lead" }), &mut st);
        assert_eq!(st.toast, Some(tr_args("common.previewing3", &[("title", &"Lead")])));
        apply_extended_message(
            "presetArchivePreviewed",
            &json!({ "title": "Lead", "unavailable": gone }),
            &mut st,
        );
        assert!(st.toast.as_deref().unwrap().ends_with(": Old Amp, Old Cab"));

        apply_extended_message(
            "presetArchivesInstalled",
            &json!({ "presetIds": ["a"], "missingRemote": gone }),
            &mut st,
        );
        assert!(st.toast.as_deref().unwrap().contains("Old Amp, Old Cab"));

        apply_extended_message(
            "presetArchivesInstalled",
            &json!({ "presetIds": ["a"], "missingRemote": gone, "missingItems": ["Rhythm"] }),
            &mut st,
        );
        let both = st.toast.as_deref().unwrap();
        assert!(both.contains("Rhythm") && both.contains("Old Amp, Old Cab"), "{both}");
    }

    #[test]
    fn looper_wire_keys_parse_engine_schema() {
        let mut st = ClientState::default();
        apply_extended_message(
            "looperState",
            &json!({
                "state": "armed",
                "armWaitingSec": 2.5,
                "tempoBpm": 118.0,
                "tempoLocked": true,
                "notice": "retoneFailed",
                "noticeDetail": "no active preset"
            }),
            &mut st,
        );
        assert!((st.ext.looper.armed_waiting_sec - 2.5).abs() < 1e-6);
        assert!((st.ext.looper.tempo_bpm - 118.0).abs() < 1e-6);
        assert_eq!(st.ext.looper.notice_detail, "no active preset");
        assert_eq!(
            st.toast.as_deref().unwrap_or_default(),
            "That preset cannot be rendered offline. — no active preset"
        );
        assert!(st.ext.looper.known && st.ext.looper.adding_riff_progress.is_none());

        apply_extended_message(
            "looperState",
            &json!({
                "state": "playing",
                "settings": { "enabled": true, "bars": 8 },
                "addingRiffs": [{ "takeId": "t1", "progress": 0.45 }]
            }),
            &mut st,
        );
        assert!(st.ext.looper.enabled);
        assert_eq!(st.ext.looper.adding_riff_progress, Some(0.45));
        // The length set for the next loop is not the length of a free one playing.
        assert_eq!((st.ext.looper.bars, st.ext.looper.loop_bars), (8, 0));

        apply_extended_message(
            "looperLayers",
            &json!({
                "layers": [{
                    "id": "L1",
                    "title": "Rhythm",
                    "wetSource": "reamp",
                    "retone": { "progress": 0.65 }
                }]
            }),
            &mut st,
        );
        assert_eq!(st.ext.looper.layers.len(), 1);
        assert!(st.ext.looper.layers[0].is_reamped);
        assert!((st.ext.looper.layers[0].retone_progress.unwrap_or_default() - 0.65).abs() < 1e-6);

        apply_extended_message(
            "looperWaveforms",
            &json!({ "live": { "peaks": [0.1, 0.5, 0.9] } }),
            &mut st,
        );
        assert_eq!(st.ext.looper.live_peaks.len(), 3);
    }

    #[test]
    fn tone3000_oauth_opens_authorize_url_and_hydrates_from_settings() {
        let mut st = ClientState::default();
        apply_extended_message(
            "tone3000OAuthStatus",
            &json!({
                "status": "pending",
                "authorizeUrl": "https://tone3000.com/oauth/authorize?state=abc"
            }),
            &mut st,
        );
        assert_eq!(
            st.ext.pending_open_url.as_deref(),
            Some("https://tone3000.com/oauth/authorize?state=abc")
        );

        let mut st2 = ClientState::default();
        let mut settings = serde_json::Map::new();
        settings.insert("tone3000.oauthAccessToken".into(), json!("tok_123"));
        settings.insert("tone3000.oauthUsername".into(), json!("guitarist"));
        sync_settings_to_ext(&settings, &mut st2);
        assert_eq!(st2.ext.t3k_oauth.status, "connected");
        assert_eq!(st2.ext.t3k_oauth.username, "guitarist");
    }

    #[test]
    fn midi_log_and_capture_use_1_based_channels() {
        let mut st = ClientState::default();
        apply_extended_message(
            "midiLog",
            &json!({ "midiType": "CC", "channel": 0, "data1": 7, "data2": 127 }),
            &mut st,
        );
        assert_eq!(st.ext.automation.midi_log.last().map(|e| e.channel), Some(1));

        apply_extended_message(
            "midiLearnCapture",
            &json!({ "channel": 0, "eventType": "NoteOn", "controller": 60 }),
            &mut st,
        );
        assert!(st.toast.as_ref().is_some_and(|m| m.contains("Ch 1 NoteOn 60")));
    }

    #[test]
    fn scale_guide_user_progressions_round_trip() {
        let mut st = ClientState::default();
        let mut settings = serde_json::Map::new();
        settings.insert(
            "scaleGuide.progressions".into(),
            json!([{ "id": "p1", "name": "Pop", "chords": ["I", "V", "vi", "IV"] }]),
        );
        settings.insert(
            "scaleGuide.view".into(),
            json!({ "progression": "u:p1", "listenEverywhere": true }),
        );
        sync_settings_to_ext(&settings, &mut st);
        assert_eq!(st.ext.scale_guide.progression, "u:p1");
        assert!(st.ext.scale_guide.listen_all_positions);
        let req = ProtocolClient::scale_guide_request(&st.ext.scale_guide);
        assert_eq!(req["progressionName"], json!("Pop"));
        assert_eq!(req["progressionChords"], json!(["I", "V", "vi", "IV"]));
        assert!(req.get("progression").is_none());
    }

    #[test]
    fn namz_archive_round_trips_blend_and_resources() {
        let blend_doc = json!({
            "formatVersion": 1,
            "blend": { "id": "b1", "name": "Dual Recto Sweep", "models": ["m1"] },
            "resources": [{ "id": "m1", "fileName": "amp.nam", "name": "Amp" }]
        });
        let blend_bytes = serde_json::to_vec(&blend_doc).unwrap();
        let model_bytes = b"{\"version\":\"0.5.4\",\"weights\":[1,2,3]}".repeat(8);
        let zip_bytes = write_namz_archive(&[("blend.json", &blend_bytes), ("resources/amp.nam", &model_bytes)]);
        let (parsed_doc, resources) = read_namz_archive(&zip_bytes).expect("valid namz");
        assert_eq!(parsed_doc["blend"]["name"], json!("Dual Recto Sweep"));
        assert_eq!(
            resources.get("amp.nam").map(|v| v.as_slice()),
            Some(model_bytes.as_slice())
        );
    }

    #[test]
    fn preset_level_and_archive_session_messages_update_state() {
        let mut st = ClientState::default();
        apply_extended_message(
            "presetLevelMeasured",
            &json!({
                "requestId": "req-1",
                "presetId": "p1",
                "sceneId": "s1",
                "integratedLufs": -17.8,
                "peakDbfs": -1.2,
                "rmsDbfs": -19.4,
                "durationSeconds": 12.5
            }),
            &mut st,
        );
        assert!(!st.ext.preset_level.loading);
        assert_eq!(st.ext.preset_level.integrated_lufs, Some(-17.8));
        assert_eq!(st.ext.preset_level.peak_dbfs, Some(-1.2));

        apply_extended_message(
            "presetArchiveSessionStarted",
            &json!({ "active": true, "archiveName": "Metal Pack", "presetCount": 14 }),
            &mut st,
        );
        assert!(st.ext.preset_archive_session.active);
        assert_eq!(st.ext.preset_archive_session.archive_name, "Metal Pack");
        assert_eq!(st.ext.preset_archive_session.preset_count, 14);

        apply_extended_message("presetArchiveSessionEnded", &json!({}), &mut st);
        assert!(!st.ext.preset_archive_session.active);
    }

    #[test]
    fn html_entities_decode_named_decimal_and_hex() {
        assert_eq!(
            decode_html_entities("Rock &amp; Roll &#8217;70s &#x27;Blues&#x27; &quot;Jam&quot; &lt;A&gt;"),
            "Rock & Roll ’70s 'Blues' \"Jam\" <A>"
        );
        assert_eq!(decode_html_entities("Untouched &unknown; &"), "Untouched &unknown; &");
    }

    #[test]
    fn trim_wav_snippet_mixes_stereo_and_slices_range() {
        // Build a 4-second stereo 16-bit PCM WAV at 8000 Hz.
        let sr = 8000u32;
        let frames = (sr * 4) as usize;
        let mut pcm = Vec::with_capacity(frames * 4);

        for i in 0..frames {
            let l = ((i % 100) as i16) * 100;
            let r = l;
            pcm.extend_from_slice(&l.to_le_bytes());
            pcm.extend_from_slice(&r.to_le_bytes());
        }

        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + pcm.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
        wav.extend_from_slice(&pcm);

        let trimmed = trim_wav_snippet(&wav, 0.5, 3.0).expect("valid 2.5s mono slice");
        assert_eq!(&trimmed[0..4], b"RIFF");
        assert_eq!(&trimmed[8..12], b"WAVE");
        assert_eq!(u16::from_le_bytes([trimmed[22], trimmed[23]]), 1);
        let expected_data_bytes = (2.5 * sr as f64) as usize * 2;
        assert_eq!(trimmed.len(), 44 + expected_data_bytes);

        // Under 2s fails cleanly.
        assert!(trim_wav_snippet(&wav, 0.0, 1.0).is_err());
    }

    #[test]
    fn tone3000_audio_pick_preview_failure_and_401_auth_expiry() {
        let mut st = ClientState::default();

        // 1. Audio file picker reply populates handoff path
        assert!(apply_extended_message(
            "tone3000AudioFilePicked",
            &json!({ "requestId": "t3k-audio", "cancelled": false, "path": "C:/clips/riff.wav" }),
            &mut st,
        ));
        assert_eq!(st.ext.t3k_audio_picked_path.as_deref(), Some("C:/clips/riff.wav"));

        // 2. Preview failure clears both active and loading states
        st.ext.t3k_preview_active = true;
        st.ext.t3k_preview_loading = true;
        st.ext.t3k_preview_node_id = "n1".to_string();
        st.ext.t3k_preview_name = "Amp A".to_string();
        assert!(apply_extended_message(
            "previewResourceFailed",
            &json!({ "nodeId": "n1", "resourceType": "nam", "error": "timeout" }),
            &mut st,
        ));
        assert!(!st.ext.t3k_preview_active);
        assert!(!st.ext.t3k_preview_loading);
        assert!(st.ext.t3k_preview_name.is_empty());

        // 3. Favourites 401 first attempts refresh, second marks auth expired with no error string
        st.ext.t3k_request = "t3k:favorites::popular:all:::1".to_string();
        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({ "requestId": "t3k:favorites::popular:all:::1", "status": 401, "bodyText": "" }),
            &mut st,
        ));
        assert!(st.ext.t3k_fav_needs_refresh);
        assert!(st.ext.t3k_error.is_empty());
        assert!(!st.ext.t3k_auth_expired);

        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({ "requestId": "t3k:favorites::popular:all:::1", "status": 401, "bodyText": "" }),
            &mut st,
        ));
        assert!(st.ext.t3k_auth_expired);
        assert!(st.ext.t3k_error.is_empty());
    }

    #[test]
    fn scale_guide_view_parses_run_shapes_and_heard_details() {
        let mut st = ClientState::default();
        assert!(apply_extended_message(
            "scaleGuideView",
            &json!({
                "view": {
                    "mode": "scale",
                    "position": 1,
                    "flats": false,
                    "tones": [
                        { "name": "E", "interval": "R", "degree": 1, "pitchClass": 4, "root": true },
                        { "name": "G", "interval": "♭3", "degree": 2, "pitchClass": 7, "root": false }
                    ],
                    "run": {
                        "name": "Position 1",
                        "start": "R",
                        "fretFrom": 0,
                        "fretTo": 3,
                        "notes": [
                            { "string": 0, "fret": 0, "tone": 0, "name": "E", "interval": "R", "root": true, "finger": 0 }
                        ],
                        "steps": [
                            { "note": 0, "stroke": "down" }
                        ]
                    },
                    "shapes": [
                        {
                            "frets": [0, 2, 2, 0, 0, 0],
                            "fingers": [0, 2, 3, 0, 0, 0],
                            "barres": [{ "fret": 2, "fromString": 1, "toString": 2, "finger": 1 }],
                            "position": 1,
                            "caged": "E"
                        }
                    ]
                }
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.tones.len(), 2);
        assert_eq!(st.ext.scale_guide.run.as_ref().unwrap().steps.len(), 1);
        assert_eq!(st.ext.scale_guide.shapes.len(), 1);
        assert_eq!(st.ext.scale_guide.shapes[0].barres.len(), 1);

        assert!(apply_extended_message(
            "tunerUpdate",
            &json!({
                "detected": true,
                "noteName": "F#/Gb",
                "octave": 3,
                "frequency": 185.0,
                "centOffset": 0.0,
                "confidence": 0.95,
                "levelDb": -20.0,
                "heard": {
                    "key": { "name": "E minor", "tonic": 4, "minor": true, "scale": "minpent", "scaleName": "E Minor Pentatonic", "alternative": "G major" },
                    "chord": { "name": "Em", "root": 4, "id": "m", "ringing": true },
                    "recent": ["G", "D", "C"]
                }
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.heard_key, "E minor");
        assert_eq!(st.ext.scale_guide.heard_key_tonic, Some(4));
        assert_eq!(st.ext.scale_guide.heard_key_scale, "minpent");
        assert_eq!(st.ext.scale_guide.heard_chord, "Em");
        assert!(st.ext.scale_guide.heard_chord_ringing);
        assert_eq!(st.ext.scale_guide.heard_recent_chords, ["G", "D", "C"]);
    }

    #[test]
    fn a_heard_note_reads_twice_and_noise_in_chords_is_none() {
        let mut st = ClientState::default();
        let read = |st: &mut ClientState, note: &str, octave: i32, chroma: Option<f64>| {
            let mut m = json!({ "detected": true, "noteName": note, "octave": octave, "levelDb": -45.0 });

            if let Some(level) = chroma {
                m["chroma"] = json!(vec![level; 12]);
            }

            apply_extended_message("tunerUpdate", &m, st);
            st.ext.scale_guide.last_heard_note.as_ref().map(|n| (n.0, n.1))
        };
        assert_eq!(read(&mut st, "F#/Gb", 3, None), None);
        assert_eq!(read(&mut st, "F#/Gb", 3, None), Some((6, 54)));
        // An octave blip does not move it; the note an octave up, held, does.
        assert_eq!(read(&mut st, "F#/Gb", 4, None), Some((6, 54)));
        assert_eq!(read(&mut st, "F#/Gb", 3, None), Some((6, 54)));
        read(&mut st, "F#/Gb", 4, None);
        assert_eq!(read(&mut st, "F#/Gb", 4, None), Some((6, 66)));

        // An all-zero chroma is a silent guitar, whatever pitch its hum has.
        let mut st = ClientState::default();
        read(&mut st, "G", 1, Some(0.0));
        assert_eq!(read(&mut st, "G", 1, Some(0.0)), None);
        read(&mut st, "G", 1, Some(0.1));
        assert_eq!(read(&mut st, "G", 1, Some(0.1)), Some((7, 31)));

        // One with no chroma is the sound fading: the wheel stands, and only the level is counted.
        st.ext.scale_guide.mode = "chord".into();
        st.ext.scale_guide.chroma_readings.clear();
        read(&mut st, "A", 1, None);
        assert_eq!(read(&mut st, "A", 1, None), Some((7, 31)));
        assert_eq!(st.ext.scale_guide.live_chroma, [0.1; 12]);
        assert_eq!(st.ext.scale_guide.chroma_readings, [(-45.0, [0.0; 12]); 2]);
    }

    #[test]
    fn scale_guide_arpeggio_progression_preserves_anchor_and_tracks_view_position() {
        let mut st = ClientState::default();
        st.ext.scale_guide.mode = "arpeggio".to_string();
        st.ext.scale_guide.progression = "b:I-V-vi-IV".to_string();
        st.ext.scale_guide.progression_step = 1;
        st.ext.scale_guide.progression_anchor_step = 0;
        st.ext.scale_guide.position = 1;

        assert!(apply_extended_message(
            "scaleGuideView",
            &json!({
                "view": {
                    "mode": "arpeggio",
                    "position": 3,
                    "arpeggio": {
                        "runs": [
                            { "name": "Run 1", "start": "R", "fretFrom": 3 },
                            { "name": "Run 2", "start": "3", "fretFrom": 5 },
                            { "name": "Run 3", "start": "5", "fretFrom": 7 }
                        ]
                    },
                    "progression": {
                        "step": 1,
                        "anchorStep": 0,
                        "anchorPosition": 1,
                        "chords": [
                            { "name": "C", "numeral": "I", "rootPitchClass": 0, "position": 1 },
                            { "name": "G", "numeral": "V", "rootPitchClass": 7, "position": 3 }
                        ]
                    }
                }
            }),
            &mut st,
        ));

        let sg = &st.ext.scale_guide;
        assert_eq!(sg.progression_step, 1);
        assert_eq!(sg.progression_anchor_step, 0);
        assert_eq!(sg.position, 1);
        assert_eq!(sg.view_position, 3);

        let req = ProtocolClient::scale_guide_request(sg);
        assert_eq!(req["step"], json!(1));
        assert_eq!(req["anchorStep"], json!(0));
        assert_eq!(req["position"], json!(1));

        st.ext.scale_guide.play_last_chord = Some(1);
        assert!(apply_extended_message(
            "scaleGuidePlayback",
            &json!({
                "delayMs": 0.0,
                "notes": [{ "string": 0, "fret": 3, "startMs": 0.0, "lengthMs": 200.0, "step": 0, "chord": 0 }]
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.play_last_chord, None);
    }

    #[test]
    fn practice_tool_tab_loaded_and_webview_events_update_state() {
        let mut st = ClientState::default();
        st.ext.practice.duration_sec = 90.0;

        assert!(apply_extended_message(
            "practiceToolTabLoaded",
            &json!({
                "id": "tab-1",
                "fileName": "solo.gp5",
                "data": "SGVsbG8="
            }),
            &mut st,
        ));
        assert_eq!(st.ext.practice.tab_id, "tab-1");
        assert_eq!(st.ext.practice.tab_file_name, "solo.gp5");
        assert_eq!(st.ext.practice.tab_data_base64, "SGVsbG8=");
        assert_eq!(st.ext.practice.tab_generation, 1);

        assert!(apply_extended_message(
            "runePracticeTabEvent",
            &json!({
                "event": "tracks",
                "tracks": ["Lead Guitar", "Rhythm Guitar"]
            }),
            &mut st,
        ));
        assert_eq!(st.ext.practice.tab_tracks, vec!["Lead Guitar", "Rhythm Guitar"]);

        assert!(apply_extended_message(
            "runePracticeTabEvent",
            &json!({ "event": "seek", "ms": 15250.0 }),
            &mut st,
        ));
        assert_eq!(st.ext.practice.pending_tab_seek_sec, Some(15.25));
        assert!((st.ext.practice.position_sec - 15.25).abs() < 1e-6);

        // Points of a score closed since are dropped.
        let points = json!([{ "barIndex": 0, "barOccurence": 0, "barPosition": 0.5, "millisecondOffset": 1200 }]);
        let sent = |generation: u64| json!({ "event": "points", "syncPoints": points, "generation": generation });
        let current = st.ext.practice.tab_generation;
        apply_extended_message("runePracticeTabEvent", &sent(current + 1), &mut st);
        assert_eq!(st.ext.practice.pending_tab_points, None);
        assert!(apply_extended_message("runePracticeTabEvent", &sent(current), &mut st));
        assert_eq!(st.ext.practice.pending_tab_points.as_ref(), Some(&points));

        assert!(apply_extended_message(
            "runePracticeTabEvent",
            &json!({ "event": "unavailable" }),
            &mut st,
        ));
        assert!(st.ext.practice.tab_webview_unavailable);
    }

    #[test]
    fn tone_sharing_session_expiry_toasts_and_offline_avoids_http_zero() {
        let mut st = ClientState::default();
        st.ext.community_request = "community:items:1".to_string();
        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({
                "requestId": "community:items:1",
                "status": 0,
                "error": "",
                "bodyText": ""
            }),
            &mut st,
        ));
        assert!(!st.ext.community_error.is_empty());
        assert!(!st.ext.community_error.contains("HTTP 0"));

        st.ext
            .app_settings
            .insert(crate::app_config::TONE_SHARING_SESSION_ID.to_string(), json!("sid-123"));
        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({
                "requestId": "ts-auth:me",
                "status": 401,
                "error": "",
                "bodyText": ""
            }),
            &mut st,
        ));
        assert!(st.ext.community_session_expired);
        assert!(st.toast.as_deref().is_some_and(|t| t.contains("session expired")));
    }

    #[test]
    fn arpeggio_view_strings_survives_zero_setting_sync() {
        let mut st = ClientState::default();
        assert!(apply_extended_message(
            "scaleGuideView",
            &json!({
                "view": {
                    "mode": "arpeggio",
                    "arpeggio": {
                        "style": "sweep",
                        "strings": 5,
                        "stringChoices": [3, 4, 5, 6]
                    }
                }
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.arpeggio_view_strings, 5);
        assert_eq!(st.ext.scale_guide.arpeggio_string_choices, vec![3, 4, 5, 6]);

        // Echoed settings with arpeggioStrings = 0 (auto) must not clear the active highlight.
        let mut settings = serde_json::Map::new();
        settings.insert("scaleGuide.view".into(), json!({ "arpeggioStrings": 0 }));
        sync_settings_to_ext(&settings, &mut st);
        assert_eq!(st.ext.scale_guide.arpeggio_strings, 0);
        assert_eq!(st.ext.scale_guide.arpeggio_view_strings, 5);
    }

    #[test]
    fn community_load_more_appends_and_deduplicates() {
        let mut st = ClientState::default();
        st.ext.community_page = 1;
        st.ext.community_request = "community:items:1".to_string();
        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({
                "requestId": "community:items:1",
                "status": 200,
                "error": "",
                "bodyText": "{\"items\":[{\"id\":\"p1\",\"title\":\"Tone 1\"},{\"id\":\"p2\",\"title\":\"Tone 2\"}]}"
            }),
            &mut st,
        ));
        assert_eq!(st.ext.community_items.len(), 2);

        st.ext.community_page = 2;
        st.ext.community_request = "community:items:2".to_string();
        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({
                "requestId": "community:items:2",
                "status": 200,
                "error": "",
                "bodyText": "{\"items\":[{\"id\":\"p2\",\"title\":\"Tone 2\"},{\"id\":\"p3\",\"title\":\"Tone 3\"}]}"
            }),
            &mut st,
        ));
        let ids: Vec<&str> = st.ext.community_items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["p1", "p2", "p3"]);
    }

    #[test]
    fn auto_record_take_keeps_its_marks_and_a_footswitch_save_leaves_it() {
        let mut st = ClientState::default();
        assert!(apply_extended_message(
            "autoRecordState",
            &json!({ "available": true, "enabled": true, "seconds": 120, "filledSeconds": 84,
                     "performanceSeconds": 43, "performanceBars": 21 }),
            &mut st,
        ));
        assert!(st.ext.auto_record.can_keep());
        assert!(st.ext.auto_record.can_save_bars() && st.ext.auto_record.performance_bars == 21);
        assert_eq!(crate::model_ext::clock(st.ext.auto_record.filled_seconds), "1:24");

        apply_extended_message(
            "riffCaptureStopped",
            &json!({ "source": "autoRecord", "takeId": "t1", "hasAudio": true, "capturedSamples": 4_032_000,
                     "trimStartRatio": 0.5, "trimEndRatio": 0.9, "peaks": [0.1, 0.2] }),
            &mut st,
        );
        let c = &st.ext.riffs.capture;
        assert!(c.from_auto_record && c.trim_dirty);
        assert!((c.start_ratio - 0.5).abs() < 1e-6 && (c.end_ratio - 0.9).abs() < 1e-6);

        apply_extended_message("riffSaved", &json!({ "riffId": "r1", "source": "autoRecord" }), &mut st);
        assert!(st.ext.riffs.capture.has_audio, "the take still waits");
        apply_extended_message("riffSaved", &json!({ "riffId": "r2" }), &mut st);
        assert!(!st.ext.riffs.capture.has_audio);

        st.ext.riffs.capture.has_audio = true;
        apply_extended_message("riffCaptureCanceled", &json!({ "takeId": "k" }), &mut st);
        assert!(
            st.ext.riffs.capture.has_audio,
            "a cancelled recording is not the take waiting"
        );
        let discarded = json!({ "takeId": "t1", "source": "autoRecord" });
        apply_extended_message("riffCaptureCanceled", &discarded, &mut st);
        assert!(!st.ext.riffs.capture.has_audio, "thrown away, it is gone");
    }
}
