use super::*;

impl ProtocolClient {
    // ── Presets, Folders, Ratings, Multi-Rig ─────────────────────────────
    pub fn new_preset_with(&self, configuration: &str) {
        self.send("newPreset", json!({ "configuration": configuration }));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_preset_detailed(
        &self,
        preset_id: &str,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
        folder_id: &str,
        save_mode: &str,
        designed_peak_dbfs: Option<f64>,
        cleaned_preset: Option<&Value>,
    ) {
        let mut payload = json!({
            "presetId": preset_id,
            "name": name,
            "category": if category.is_empty() { "User" } else { category },
            "description": description,
            "tags": tags,
            "folderId": folder_id,
            "saveMode": save_mode,
            "includeGlobalSignalChain": false,
            "requireNewPresetId": save_mode == "save-as",
        });

        if save_mode == "save-as" && !preset_id.is_empty() {
            payload["sourcePresetId"] = json!(preset_id);
        }

        if let Some(pk) = designed_peak_dbfs
            && pk.is_finite()
        {
            payload["designedPeakInputDbfs"] = json!((pk * 10.0).round() / 10.0);
        }

        if let Some(cleaned) = cleaned_preset {
            payload["preset"] = cleaned.clone();
        }

        self.send("savePreset", payload);
    }

    /// Stores the details of one of the player's presets and nothing of its sound.
    pub fn update_preset_details(
        &self,
        preset_id: &str,
        name: &str,
        description: &str,
        tags: &[String],
        folder_id: &str,
    ) {
        self.send(
            "updatePresetDetails",
            json!({
                "presetId": preset_id,
                "name": name,
                "description": description,
                "tags": tags,
                "folderId": folder_id,
            }),
        );
    }

    pub fn delete_preset(&self, preset_id: &str) {
        self.send("deletePreset", json!({ "presetId": preset_id }));
    }

    pub fn export_preset_archive(&self, preset_ids: &[String], name: &str) {
        self.send("exportPresetArchive", json!({ "presetIds": preset_ids, "name": name }));
    }

    pub fn import_preset_archive(&self) {
        self.send("importPresetArchiveFile", json!({}));
    }

    pub fn set_preset_rating(&self, state: &mut ClientState, preset_id: &str, rating: i32) {
        state.ext.preset_ratings.insert(preset_id.to_string(), rating);
        self.send("setPresetRating", json!({ "presetId": preset_id, "rating": rating }));
    }

    pub fn create_preset_folder(&self, name: &str, parent_id: &str) {
        self.send("createPresetFolder", json!({ "name": name, "parentId": parent_id }));
    }

    pub fn delete_preset_folder(&self, folder_id: &str) {
        self.send("deletePresetFolder", json!({ "folderId": folder_id }));
    }

    pub fn add_active_preset_to_mixer(&self, preset_id: &str) {
        self.send("addActivePreset", json!({ "presetId": preset_id }));
    }

    pub fn remove_active_preset_from_mixer(&self, preset_id: &str) {
        self.send("removeActivePreset", json!({ "presetId": preset_id }));
    }

    pub fn focus_mixer_preset(&self, preset_id: &str) {
        self.send("focusMixerPreset", json!({ "presetId": preset_id }));
    }

    // ── Tuner & Metronome ────────────────────────────────────────────────
    pub fn tuner_action(&self, action: &str, extra: Value) {
        let mut obj = extra;

        if let Some(m) = obj.as_object_mut() {
            m.insert("action".to_string(), json!(action));
        }

        self.send("tuner", obj);
    }

    pub fn send_metronome(&self, mt: &MetronomeState) {
        let pattern_str = beat_pattern_wire(&mt.beat_pattern);
        self.send(
            "setMetronome",
            json!({
                "enabled": mt.enabled,
                "bpm": mt.bpm,
                "volumeDb": mt.volume_db,
                "pan": mt.pan,
                "clickType": mt.click_type,
                "timeSigNum": mt.time_sig_num,
                "timeSigDen": mt.time_sig_den,
                "grouping": mt.grouping,
                "subdivision": mt.subdivision,
                "beatPattern": pattern_str,
            }),
        );
    }

    // ── Looper ───────────────────────────────────────────────────────────
    pub fn looper_cmd(&self, command: &str) {
        self.send("looperCommand", json!({ "command": command }));
    }

    pub fn set_looper(&self, payload: Value) {
        self.send("setLooper", payload);
    }

    /// Auto Record's switch (`enabled`) or length (`seconds`); the engine answers with its state.
    pub fn set_auto_record(&self, payload: Value) {
        self.send("setAutoRecord", payload);
    }

    /// Offers what Auto Record holds as a riff take, for New Riff to open on.
    pub fn keep_auto_record(&self) {
        self.send("keepAutoRecord", json!({}));
    }

    /// Keep and Continue: saves the last performance as a riff at once, in whole bars.
    pub fn save_auto_record(&self) {
        self.send("saveAutoRecord", json!({}));
    }

    pub fn set_looper_layer(&self, payload: Value) {
        self.send("setLooperLayer", payload);
    }

    pub fn remove_looper_layer(&self, layer_id: &str) {
        self.send("removeLooperLayer", json!({ "layerId": layer_id }));
    }

    // ── Practice Tool, Riffs, Scale Guide ────────────────────────────────
    pub fn practice_cmd(&self, msg_type: &str, payload: Value) {
        self.send(msg_type, payload);
    }

    pub(super) fn scale_guide_request(sg: &ScaleGuideState) -> Value {
        let mut req = json!({
            "mode": sg.mode,
            "key": sg.key_pitch_class(),
            "scale": sg.scale,
            "chord": sg.chord,
            "step": sg.progression_step,
            "tuning": sg.tuning,
            "capo": sg.capo,
            "position": sg.position,
            "arpeggioStyle": sg.arpeggio_style,
            "arpeggioStrings": sg.arpeggio_strings,
            "arpeggioSlides": sg.arpeggio_slides,
            "frets": 24,
        });

        let has_progression = if let Some(uid) = sg.progression.strip_prefix("u:") {
            if let Some((_, uname, uchords)) = sg.user_progressions.iter().find(|(id, _, _)| id == uid) {
                if !uchords.is_empty() {
                    req["progressionChords"] = json!(uchords);
                    req["progressionName"] = json!(uname);
                    let clamped_step = (sg.progression_step as usize).min(uchords.len().saturating_sub(1));
                    req["step"] = json!(clamped_step);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else if !sg.progression.is_empty() {
            let built_in = sg.progression.strip_prefix("b:").unwrap_or(&sg.progression);
            req["progression"] = json!(built_in);
            true
        } else {
            false
        };

        if has_progression && sg.mode == "arpeggio" {
            req["anchorStep"] = json!(sg.progression_anchor_step.max(0));
        }

        req
    }

    pub fn scale_guide_view(&self, sg: &ScaleGuideState) {
        let req = Self::scale_guide_request(sg);
        self.scale_guide_asked.replace(req.clone());
        self.send("scaleGuide", json!({ "action": "view", "request": req }));
    }

    /// Asks for the view unless the last one asked for is the same: the engine works it out from
    /// the request alone, so the answer is still good.
    pub fn scale_guide_view_if_changed(&self, sg: &ScaleGuideState) {
        if *self.scale_guide_asked.borrow() != Self::scale_guide_request(sg) {
            self.scale_guide_view(sg);
        }
    }

    pub fn scale_guide_play(&self, sg: &ScaleGuideState) {
        let req = Self::scale_guide_request(sg);

        if sg.mode == "chord" && !sg.current_chord_frets.is_empty() && sg.progression.is_empty() {
            self.send(
                "scaleGuide",
                json!({
                    "action": "playChord",
                    "volume": sg.play_volume,
                    "frets": sg.current_chord_frets,
                    "request": req
                }),
            );
        } else {
            let action = if sg.mode == "scale" && sg.progression.is_empty() && sg.position == 0 {
                "playScale"
            } else {
                "play"
            };
            self.send(
                "scaleGuide",
                json!({ "action": action, "volume": sg.play_volume, "request": req }),
            );
        }
    }

    pub fn scale_guide_play_bar(&self, sg: &ScaleGuideState, bar: usize) {
        let req = Self::scale_guide_request(sg);
        self.send(
            "scaleGuide",
            json!({ "action": "play", "volume": sg.play_volume, "bar": bar, "request": req }),
        );
    }

    pub fn scale_guide_play_chord_frets(&self, sg: &ScaleGuideState, frets: &[i32]) {
        let req = Self::scale_guide_request(sg);
        self.send(
            "scaleGuide",
            json!({ "action": "playChord", "volume": sg.play_volume, "frets": frets, "request": req }),
        );
    }

    pub fn scale_guide_set_volume(&self, volume: f64) {
        self.send(
            "scaleGuide",
            json!({ "action": "setVolume", "volume": volume.clamp(0.0, 1.0) }),
        );
    }

    pub fn save_scale_guide_settings(&self, state: &mut ClientState) {
        let sg = &state.ext.scale_guide;
        let prog_val = if sg.progression.is_empty() {
            String::new()
        } else if sg.progression.starts_with("u:") || sg.progression.starts_with("b:") {
            sg.progression.clone()
        } else {
            format!("b:{}", sg.progression)
        };
        let payload = json!({
            "mode": sg.mode,
            "key": sg.key_pitch_class(),
            "scale": sg.scale,
            "chord": sg.chord,
            "progression": prog_val,
            "tuning": sg.tuning,
            "labels": sg.labels_setting(),
            "position": sg.position,
            "capo": sg.capo,
            "leftHanded": sg.left_handed,
            "listenEverywhere": sg.listen_all_positions,
            "arpeggioStyle": sg.arpeggio_style,
            "arpeggioStrings": sg.arpeggio_strings,
            "arpeggioSlides": sg.arpeggio_slides,
            "playVolume": (sg.play_volume * 100.0).round() as i32,
        });
        self.set_app_setting(state, app_config::SCALE_GUIDE_VIEW, payload);
    }

    pub fn refresh_tone3000_oauth(&self) {
        self.send("refreshTone3000OAuth", json!({}));
    }

    // ── Practice Tool EQ / Loops / Links Persistence ─────────────────────
    pub fn send_practice_eq(&self, pt: &PracticeToolState) {
        self.send(
            "setPracticeToolEq",
            json!({
                "enabled": pt.eq_enabled,
                "params": {
                    "lowGain": pt.eq_bands_db[0],
                    "lowFreq": pt.eq_freqs[0],
                    "lowQ": pt.eq_qs[0],
                    "lowShape": pt.eq_low_shape,
                    "lowMidGain": pt.eq_bands_db[1],
                    "lowMidFreq": pt.eq_freqs[1],
                    "lowMidQ": pt.eq_qs[1],
                    "highMidGain": pt.eq_bands_db[2],
                    "highMidFreq": pt.eq_freqs[2],
                    "highMidQ": pt.eq_qs[2],
                    "highGain": pt.eq_bands_db[3],
                    "highFreq": pt.eq_freqs[3],
                    "highQ": pt.eq_qs[3],
                    "highShape": pt.eq_high_shape,
                }
            }),
        );
    }

    pub fn save_practice_loops(&self, state: &mut ClientState) {
        let p = &state.ext.practice;

        if p.file_path.is_empty() {
            return;
        }

        let loop_key = format!("{}|{:.2}", p.file_path.trim().to_lowercase(), p.duration_sec);
        let mut map = state
            .ext
            .app_settings
            .get(app_config::PRACTICE_TOOL_LOOPS)
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let arr: Vec<Value> = p
            .saved_loops
            .iter()
            .map(|l| {
                let mut v = json!({
                    "id": l.id,
                    "name": l.name,
                    "startSec": l.start_sec,
                    "endSec": l.end_sec,
                });

                if let Some(st) = &l.settings {
                    v["settings"] = st.to_json();
                }

                v
            })
            .collect();
        map.insert(loop_key, Value::Array(arr));
        self.set_app_setting(state, app_config::PRACTICE_TOOL_LOOPS, Value::Object(map));
    }

    // ── Setlist Pad Count & Effects Mode Persistence ─────────────────────
    pub fn set_pad_count(&self, state: &mut ClientState, count: usize) {
        state.ext.setlists.pad_count = Some(count);
        self.set_app_setting(state, app_config::PERFORMANCE_PADS_PAD_COUNT, json!(count));
    }

    pub fn set_pad_mode(&self, state: &mut ClientState, effects_mode: bool) {
        state.ext.setlists.effects_mode = effects_mode;
        self.set_app_setting(
            state,
            app_config::PERFORMANCE_PADS_MODE,
            json!(if effects_mode { "effects" } else { "setlist" }),
        );
    }

    pub fn save_effect_pad_assignments(&self, state: &mut ClientState) {
        let mut obj = serde_json::Map::new();

        for (pid, list) in &state.ext.setlists.effect_assignments {
            let mut sorted = list.clone();
            sorted.sort_by_key(|a| a.pad_index);
            let arr: Vec<Value> = sorted
                .into_iter()
                .map(|a| {
                    json!({
                        "padIndex": a.pad_index,
                        "nodeId": a.node_id,
                        "effectType": a.effect_type,
                        "label": a.label,
                    })
                })
                .collect();
            obj.insert(pid.clone(), Value::Array(arr));
        }

        self.set_app_setting(state, app_config::PERFORMANCE_PADS_ASSIGNMENTS, Value::Object(obj));
    }
}
