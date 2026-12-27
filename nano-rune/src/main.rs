use rune::AppSpec;
use soundshed_nano_rune_ui::app_config;
use soundshed_nano_rune_ui::app_state::{
    AppState, ConfirmAction, JamSection, PendingPresetAction, PracticeTab, ResourcePickerTab, SettingsTab, T3kMode,
    TonesTab,
};
use soundshed_nano_rune_ui::assets::EMBEDDED_FONTS;
use soundshed_nano_rune_ui::i18n::tr;
use soundshed_nano_rune_ui::model::{self, DensityMode};
use soundshed_nano_rune_ui::model_ext;
use soundshed_nano_rune_ui::{on_key_app as on_key, poll_app as poll, setup_app as setup, ui};

#[cfg(target_os = "ios")]
#[global_allocator]
static ALLOC: soundshed_nano_rune_ui::small_alloc::SmallAlloc = soundshed_nano_rune_ui::small_alloc::SmallAlloc;

/// Runs the engine for up to `seconds`, or until `done`.
fn pump(s: &mut AppState, seconds: f32, done: impl Fn(&AppState) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f32(seconds);

    while std::time::Instant::now() < deadline && !done(s) {
        s.poll_engine();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

/// A chain long enough to wrap at any window size, with a split in it and effects on both branches.
fn long_split_chain(s: &mut AppState) {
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

/// What every `dialog-*` scene has under its dialog.
fn dialog_scene(s: &mut AppState) {
    s.client.theme = "dark".to_string();
    s.client.density = DensityMode::Auto;
}

/// Parses `--size WxH` (or `--size=WxH`) from CLI args so Frame 1 renders with the actual
/// target viewport instead of flashing the default desktop layout on narrow windows.
fn initial_size_from_args() -> Option<[f32; 2]> {
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        let raw = if let Some(rest) = arg.strip_prefix("--size=") {
            Some(rest.to_string())
        } else if arg == "--size" {
            args.next()
        } else {
            None
        };

        if let Some(spec) = raw
            && let Some((w_str, h_str)) = spec.split_once(['x', 'X'])
            && let (Ok(w), Ok(h)) = (w_str.trim().parse::<f32>(), h_str.trim().parse::<f32>())
            && w >= 64.0
            && h >= 64.0
        {
            return Some([w, h]);
        }
    }

    None
}

fn init_standalone_state() -> AppState {
    let mut state = AppState::new();

    if let Some(sz) = initial_size_from_args() {
        state.open_at_size(sz);
    }

    state
}

fn main() {
    #[cfg(target_os = "ios")]
    soundshed_nano_rune_ui::small_alloc::SmallAlloc::cache_this_thread();
    rune::run(AppSpec::<AppState> {
        title: tr("app.soundshedNanoRune"),
        size: (1280.0, 820.0),
        min_size: Some((640.0, 420.0)),
        init: init_standalone_state,
        view: ui::shell::view,
        fonts: EMBEDDED_FONTS,
        families: ("Inter", "ui-monospace"),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        scenes: &[
            ("dark-wide", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Full;
            }),
            ("stage", |s| {
                s.client.theme = "stage".to_string();
                s.client.density = DensityMode::Full;
            }),
            ("dark-compact", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Compact;

                if initial_size_from_args().is_none() {
                    s.viewport = [920.0, 600.0];
                }
            }),
            ("studio-1973", |s| {
                s.client.theme = "studio-1973".to_string();
                s.client.density = DensityMode::Auto;
            }),
            ("light", |s| {
                s.client.theme = "light".to_string();
                s.client.density = DensityMode::Auto;
            }),
            ("studio-2003", |s| {
                s.client.theme = "studio-2003".to_string();
                s.client.density = DensityMode::Auto;
            }),
            ("theme-flyout", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.theme_flyout_open = true;
            }),
            ("fx-picker", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.effect_picker = Some(model::PickerTarget::AppendEnd);
            }),
            ("eq-view", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                // Ensure a Parametric EQ node is present and selected so the interactive EQ plot renders
                let existing = s.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .nodes
                        .iter()
                        .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_PARAMETRIC_EQ))
                        .map(|n| n.id.clone())
                });

                if let Some(id) = existing {
                    s.selected_node_id = id;
                } else {
                    s.proto.add_node_end(&mut s.client, model::GUID_PARAMETRIC_EQ);
                    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(600);

                    while std::time::Instant::now() < deadline {
                        s.poll_engine();

                        if let Some(id) = s.client.active_preset.as_ref().and_then(|p| {
                            p.graph
                                .nodes
                                .iter()
                                .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_PARAMETRIC_EQ))
                                .map(|n| n.id.clone())
                        }) {
                            s.selected_node_id = id;
                            break;
                        }

                        std::thread::sleep(std::time::Duration::from_millis(15));
                    }
                }

                s.request_response_if_needed();
            }),
            ("chain-split", long_split_chain),
            ("chain-split-playing", |s| {
                // The demo clip through it, so the cables are lit. Take it with --realtime.
                long_split_chain(s);
                s.client.demo_repeat = true;
                s.proto.toggle_demo_play(&mut s.client);
                pump(s, 3.0, |s| s.client.telemetry.output.rms_db > -40.0);
            }),
            ("preset-chooser", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.preset_chooser_open = true;
            }),
            ("tones-presets", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::YourPresets;
            }),
            ("tones-library", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Library;
            }),
            ("jam-scales", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::ScaleGuide;
            }),
            ("jam-scales-heard", |s| {
                // LISTEN hearing the open top E: lit in its own octave only. Held for 1.8 s.
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::ScaleGuide;
                s.client.ext.scale_guide.last_heard_note = Some((4, 64, "E4".into(), std::time::Instant::now()));
            }),
            ("jam-scales-playing", |s| {
                // Play's note following: every dot on frets 0-24 lit, as if the run were sounding.
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::ScaleGuide;
                let sg = &mut s.client.ext.scale_guide;
                sg.playing = true;
                sg.play_notes = (0..8)
                    .flat_map(|st| {
                        (0..25).map(move |f| soundshed_nano_rune_ui::model_ext::ScaleGuideTimedNote {
                            string: st,
                            fret: f,
                            start_ms: 0.0,
                            length_ms: 600_000.0,
                            step: -1,
                            chord: -1,
                        })
                    })
                    .collect();
                sg.play_notes_at = Some(std::time::Instant::now());
            }),
            ("tones-library-bulk", |s| {
                // The bulk bar with its tag box: the first three library entries selected.
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Library;
                let ids: Vec<String> = s
                    .client
                    .resources
                    .values()
                    .flatten()
                    .take(3)
                    .map(|r| format!("lib:{}", r.id))
                    .collect();
                s.tones_lib_selected.extend(ids);
            }),
            ("jam-practice", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::PracticeTool;
                s.jam_practice_tab = PracticeTab::StemsAndBeat;
            }),
            ("setlist", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Setlist;
            }),
            ("settings-dsp", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Settings;
                s.settings_tab = SettingsTab::DspPerf;
            }),
            ("tuner", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.tuner_modal_open = true;
                s.client.ext.tuner.detected = true;
                s.client.ext.tuner.note_name = "E".to_string();
                s.client.ext.tuner.octave = 2;
                s.client.ext.tuner.cent_offset = -2.4;
                s.client.ext.tuner.frequency = 82.3;
            }),
            ("metronome", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.metronome_modal_open = true;
            }),
            ("metronome-7-8", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.metronome_modal_open = true;
                let m = &mut s.client.ext.metronome;
                m.time_sig_num = 7;
                m.time_sig_den = 8;
                m.grouping = "2+2+3".into();
                m.beat_pattern = soundshed_nano_rune_ui::ui::default_beat_pattern_for(7, 8, "2+2+3");
            }),
            ("looper", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.looper_strip_open = true;
                s.looper_layers_open = true;
            }),
            ("ir-cab", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.proto.add_node_end(&mut s.client, model::GUID_IR_CAB);
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(600);

                while std::time::Instant::now() < deadline {
                    s.poll_engine();

                    if let Some(id) = s.client.active_preset.as_ref().and_then(|p| {
                        p.graph
                            .nodes
                            .iter()
                            .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_IR_CAB))
                            .map(|n| n.id.clone())
                    }) {
                        s.selected_node_id = id;
                        break;
                    }

                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }),
            ("midi-modal", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.midi_modal_open = true;
            }),
            ("tones-collections", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Library;
                s.client.ext.app_settings.insert(
                    app_config::RESOURCES_MODELS_IRS_SOURCE.to_string(),
                    serde_json::json!("collections:layouts"),
                );

                for feature in [
                    app_config::FEATURES_EFFECT_LAYOUTS_ENABLED,
                    app_config::FEATURES_COMPOSITE_EFFECTS_ENABLED,
                ] {
                    let settings = &mut s.client.ext.app_settings;
                    settings.insert(feature.to_string(), serde_json::json!(true));
                }
            }),
            ("setlist-effects", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Setlist;
                s.client.ext.app_settings.insert(
                    app_config::FEATURES_EFFECTS_PERFORMANCE_PADS_ENABLED.to_string(),
                    serde_json::json!(true),
                );
                s.client.ext.setlists.effects_mode = true;
            }),
            ("jam-riffs", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::RiffLibrary;
            }),
            ("tones-community", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Community;
            }),
            ("tones-t3k", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Tone3000;
                s.tones_t3k_mode = T3kMode::Discover;
            }),
            ("tones-t3k-search", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Tone3000;
                s.tones_t3k_mode = T3kMode::Search;
                s.proto
                    .fetch_tone3000(&mut s.client, "search", "", "downloads-all-time", "all");
            }),
            ("tones-t3k-detail", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Tones;
                s.tones_tab = TonesTab::Tone3000;
                s.tones_t3k_mode = T3kMode::Discover;
                s.proto.fetch_tone3000_discover(&mut s.client, true);
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);

                while std::time::Instant::now() < deadline {
                    s.poll_engine();

                    if let Some(first) = s.client.ext.t3k_discover_tones.first().cloned() {
                        let tid = first.id.clone();
                        s.client.ext.t3k_selected_tone = Some(first.clone());
                        s.client.ext.t3k_models_loading_for = tid.clone();
                        s.proto.fetch_tone3000_models(&s.client, &tid);
                        s.client.ext.t3k_related = Default::default();
                        break;
                    }

                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }),
            ("jam-backing", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::BackingTracks;
            }),
            ("jam-backing-player", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::BackingTracks;
                // Made up here: a search would cost the user's YouTube quota.
                s.client.ext.backing_asked = true;
                s.jam_backing_search = soundshed_nano_rune_ui::text_field::TextEdit::new("slow blues");
                s.client.ext.backing_tracks = (1..=12)
                    .map(|n| soundshed_nano_rune_ui::model_ext::BackingTrackVideo {
                        video_id: format!("sample-{n}"),
                        title: format!("Slow Blues Backing Track in A Minor, 75 BPM, take {n}"),
                        channel: "Sample Channel".into(),
                        thumbnail_url: String::new(),
                    })
                    .collect();
                s.client.ext.active_backing_track = s.client.ext.backing_tracks.first().cloned();
                s.backing_player_open = true;
                s.backing_player_minimized = false;
            }),
            ("jam-riffs-populated", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::RiffLibrary;
                s.client.ext.riffs.riffs = vec![
                    soundshed_nano_rune_ui::model_ext::RiffItem {
                        id: "riff-1".into(),
                        take_id: "take-1".into(),
                        preferred_take_id: "take-1".into(),
                        title: tr("app.dropCVerseChug").into(),
                        tempo_bpm: 136.0,
                        time_sig_num: 4,
                        time_sig_den: 4,
                        duration_sec: 14.2,
                        favorite: true,
                        used: true,
                        song_title: tr("app.ironHorizon").into(),
                        preset_id: s.client.preset_list.first().map(|p| p.id.clone()).unwrap_or_default(),
                        notes: tr("app.palmMutedIntroTransitioningTo").into(),
                        tags: vec!["metal".into(), "drop-c".into(), "rhythm".into()],
                        takes: vec![
                            soundshed_nano_rune_ui::model_ext::RiffTake {
                                id: "take-1".into(),
                                tempo_bpm: 136.0,
                                time_sig_num: 4,
                                time_sig_den: 4,
                                duration_sec: 14.2,
                                ..Default::default()
                            },
                            soundshed_nano_rune_ui::model_ext::RiffTake {
                                id: "take-2".into(),
                                tempo_bpm: 136.0,
                                time_sig_num: 4,
                                time_sig_den: 4,
                                duration_sec: 14.0,
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                    soundshed_nano_rune_ui::model_ext::RiffItem {
                        id: "riff-2".into(),
                        take_id: "take-3".into(),
                        preferred_take_id: "take-3".into(),
                        title: tr("app.ambientCleanArpeggio").into(),
                        tempo_bpm: 92.0,
                        time_sig_num: 6,
                        time_sig_den: 8,
                        duration_sec: 21.5,
                        favorite: false,
                        used: false,
                        preset_id: s.client.preset_list.get(1).map(|p| p.id.clone()).unwrap_or_default(),
                        tags: vec!["clean".into(), "ambient".into()],
                        ..Default::default()
                    },
                ];
            }),
            ("jam-practice-stems", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Jam;
                s.jam_section = JamSection::PracticeTool;
                s.jam_practice_tab = PracticeTab::StemsAndBeat;
                let pt = &mut s.client.ext.practice;
                pt.file_path = "C:\\Tracks\\BluesJamInAm.wav".into();
                pt.title = "BluesJamInAm.wav".into();
                pt.duration_sec = 214.0;
                pt.position_sec = 74.0;
                pt.saved_loops = vec![model_ext::PracticeLoopItem {
                    name: "Solo".into(),
                    start_sec: 48.0,
                    end_sec: 102.0,
                    ..Default::default()
                }];
                pt.active_loop_idx = Some(0);
                pt.waveform_peaks = (0..180)
                    .map(|i| 0.25 + 0.65 * ((i as f32 * 0.21).sin().abs()))
                    .collect();
                pt.stems_status = "ready".into();
                pt.stems_model_downloaded = true;
                pt.smart_metro.valid = true;
                pt.smart_metro.bpm = 116.0;
                pt.smart_metro.effective_bpm = 116.0;
                pt.smart_metro.from_drums = true;

                for (si, st) in pt.stems.iter_mut().enumerate() {
                    let phase = (si as f32 + 1.0) * 0.37;
                    st.waveform_peaks = (0..180)
                        .map(|i| {
                            let x = i as f32 * 0.14 + phase;
                            (0.12 + 0.8 * (x.sin() * (x * 0.37).cos()).abs()).clamp(0.05, 1.0)
                        })
                        .collect();
                }

                if let Some(g) = pt.stems.first_mut() {
                    g.muted = true;
                }
            }),
            ("noise-gate", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;

                if let Some(id) = s.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .nodes
                        .iter()
                        .find(|n| {
                            n.node_type
                                .eq_ignore_ascii_case(soundshed_nano_rune_ui::model_ext::GUID_DYNAMICS_GATE)
                        })
                        .map(|n| n.id.clone())
                }) {
                    s.selected_node_id = id;
                }
            }),
            ("graphic-eq", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.proto.add_node_end(&mut s.client, model::GUID_GRAPHIC_EQ);
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(600);

                while std::time::Instant::now() < deadline {
                    s.poll_engine();

                    if let Some(id) = s.client.active_preset.as_ref().and_then(|p| {
                        p.graph
                            .nodes
                            .iter()
                            .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_GRAPHIC_EQ))
                            .map(|n| n.id.clone())
                    }) {
                        s.selected_node_id = id;
                        break;
                    }

                    std::thread::sleep(std::time::Duration::from_millis(15));
                }

                s.request_response_if_needed();
            }),
            ("mixer-node", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.proto.add_node_end(&mut s.client, model::GUID_MIXER);
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(600);

                while std::time::Instant::now() < deadline {
                    s.poll_engine();

                    if let Some(id) = s.client.active_preset.as_ref().and_then(|p| {
                        p.graph
                            .nodes
                            .iter()
                            .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_MIXER))
                            .map(|n| n.id.clone())
                    }) {
                        s.selected_node_id = id;
                        break;
                    }

                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }),
            ("resource-picker-t3k", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                let nid = s.selected_node_id.clone();
                s.resource_picker_tab = ResourcePickerTab::Tone3000;
                s.rp_t3k_category = "amp".to_string();
                s.resource_picker = Some(model::ResourcePickerState {
                    node_id: nid,
                    resource_type: "nam".to_string(),
                    resource_index: 0,
                    search: String::new(),
                    category: "all".to_string(),
                    original_resource_id: String::new(),
                    original_file_path: String::new(),
                    original_source: Default::default(),
                });
            }),
            ("gate-flyout", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.gate_settings_flyout_open = true;
            }),
            ("output-status", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.output_status_flyout_open = true;
            }),
            ("settings-general", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Settings;
                s.settings_tab = SettingsTab::General;
            }),
            ("settings-ui", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Settings;
                s.settings_tab = SettingsTab::Ui;
            }),
            ("settings-help", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Auto;
                s.page = model::Page::Settings;
                s.settings_tab = SettingsTab::Help;
            }),
            ("dialog-save-preset", |s| {
                dialog_scene(s);
                ui::open_save_modal(s, true);
            }),
            ("dialog-unsaved-changes", |s| {
                dialog_scene(s);
                s.client.active_preset_dirty = true;
                s.request_preset_action(PendingPresetAction::StepPreset(1));
            }),
            ("dialog-preset-details", |s| {
                dialog_scene(s);
                let id = s.client.active_preset_id.clone();
                s.open_preset_details(&id);
            }),
            ("dialog-update-dialog", |s| {
                dialog_scene(s);
                s.client.ext.app_info.update_available_version = "9.9.9".to_string();
                s.update_modal_open = true;
            }),
            ("dialog-input-level", |s| {
                dialog_scene(s);
                s.input_levelling_modal_open = true;
            }),
            ("dialog-global-eq", |s| {
                dialog_scene(s);
                s.global_eq_open = true;
            }),
            ("dialog-blend-editor", |s| {
                dialog_scene(s);
                s.blend_editor.open = true;
            }),
            ("dialog-composite-editor", |s| {
                dialog_scene(s);
                ui::open_composite_editor_for_active(s, "");
            }),
            ("dialog-layout-designer", |s| {
                dialog_scene(s);
                let node_type = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&s.selected_node_id))
                    .map(|n| n.node_type.clone());
                ui::open_layout_designer_for(s, &node_type.unwrap_or_default(), "", "", tr("common.layout"));
            }),
            ("dialog-effect-designer", |s| {
                dialog_scene(s);
                s.wasm_designer.open = true;
            }),
            ("dialog-layout-picker", |s| {
                dialog_scene(s);
                s.layout_picker_open = true;
            }),
            ("dialog-practice-eq", |s| {
                dialog_scene(s);
                s.practice_eq_modal_open = true;
            }),
            ("dialog-riff-capture", |s| {
                dialog_scene(s);
                s.jam_riff_capture_open = true;
            }),
            ("dialog-confirm", |s| {
                dialog_scene(s);
                s.ask_confirm(
                    tr("looper.clearTheLoop"),
                    tr("looper.clearTheLoopItHas"),
                    tr("common.clear"),
                    ConfirmAction::ClearLooper,
                );
            }),
            ("dialog-sharing-sign-in", |s| {
                dialog_scene(s);
                s.ts_auth_modal_open = true;
            }),
            ("dialog-sharing-publish", |s| {
                dialog_scene(s);
                s.ts_publish_modal_open = true;
            }),
            ("dialog-sharing-pack", |s| {
                dialog_scene(s);
                s.ts_pack_modal_open = true;
            }),
            ("dialog-sharing-profile", |s| {
                dialog_scene(s);
                s.client.ext.community_user = Some(model_ext::ToneSharingUser {
                    email: "you@example.com".to_string(),
                    ..Default::default()
                });
                s.open_sharing_account();
            }),
            ("dialog-sharing-item", |s| {
                dialog_scene(s);
                s.client.ext.community_item_detail = Some(model_ext::CommunityItem {
                    id: "item".to_string(),
                    kind: "preset".to_string(),
                    title: tr("app.ambientCleanArpeggio").to_string(),
                    description: tr("midi.mapAutomationSlotsToMidi").to_string(),
                    creator_name: tr("common.user").to_string(),
                    tags: ["clean", "edge", "ambient"].map(String::from).to_vec(),
                    ..Default::default()
                });
            }),
            ("dialog-command-palette", |s| {
                dialog_scene(s);
                s.command_palette_open = true;
            }),
        ],
    });
}
