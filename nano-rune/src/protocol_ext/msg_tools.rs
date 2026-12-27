use super::*;

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        // ── Tuner ────────────────────────────────────────────────────────
        "tunerStarted" => {
            state.ext.tuner.active = true;
            state.ext.pending_tuner_modal = Some(true);

            if let Some(rf) = m.get("referenceFrequency").and_then(|v| v.as_f64()) {
                state.ext.tuner.reference_hz = rf;
                state.ext.tuner.intonation.reference_hz = rf;
            }

            if let Some(lm) = m.get("liveMode").and_then(|v| v.as_bool()) {
                state.ext.tuner.live_mode = lm;
            }

            true
        }
        "tunerStopped" => {
            state.ext.tuner.active = false;
            state.ext.tuner.detected = false;
            state.ext.pending_tuner_modal = Some(false);
            true
        }
        "tunerLiveModeChanged" => {
            if let Some(lm) = m.get("liveMode").and_then(|v| v.as_bool()) {
                state.ext.tuner.live_mode = lm;
            }

            true
        }
        "tunerReferenceChanged" => {
            if let Some(rf) = m.get("referenceFrequency").and_then(|v| v.as_f64()) {
                state.ext.tuner.reference_hz = rf;
                state.ext.tuner.intonation.reference_hz = rf;
            }

            true
        }
        "tunerUpdate" => {
            let raw_cents = m.get("centOffset").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let detected = m.get("detected").and_then(|v| v.as_bool()).unwrap_or(false);
            let freq = m.get("frequency").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let conf = m.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let level_db = m.get("levelDb").and_then(|v| v.as_f64());
            let new_note = m.get("noteName").and_then(|v| v.as_str()).unwrap_or("--");

            // Feed raw unsmoothed reading into IntonationTest before chromatic smoothing
            state.ext.tuner.intonation.push(detected, freq, level_db);

            if detected {
                if state.ext.tuner.note_name != new_note {
                    state.ext.tuner_cent_history.clear();
                    state.ext.tuner_freq_history.clear();
                    state.ext.tuner_conf_history.clear();
                }

                state.ext.tuner_cent_history.push(raw_cents);
                state.ext.tuner_freq_history.push(freq);
                state.ext.tuner_conf_history.push(conf);

                if state.ext.tuner_cent_history.len() > 6 {
                    state.ext.tuner_cent_history.remove(0);
                    state.ext.tuner_freq_history.remove(0);
                    state.ext.tuner_conf_history.remove(0);
                }
            } else {
                state.ext.tuner_cent_history.clear();
                state.ext.tuner_freq_history.clear();
                state.ext.tuner_conf_history.clear();
            }

            let smooth_cents = if state.ext.tuner_cent_history.is_empty() {
                raw_cents
            } else {
                state.ext.tuner_cent_history.iter().sum::<f64>() / state.ext.tuner_cent_history.len() as f64
            };
            let smooth_freq = if state.ext.tuner_freq_history.is_empty() {
                freq
            } else {
                state.ext.tuner_freq_history.iter().sum::<f64>() / state.ext.tuner_freq_history.len() as f64
            };
            let smooth_conf = if state.ext.tuner_conf_history.is_empty() {
                conf
            } else {
                state.ext.tuner_conf_history.iter().sum::<f64>() / state.ext.tuner_conf_history.len() as f64
            };
            let t = &mut state.ext.tuner;
            t.detected = detected;
            t.note_name = new_note.to_string();
            t.octave = m.get("octave").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            t.frequency = smooth_freq;
            t.cent_offset = smooth_cents;
            t.confidence = smooth_conf;
            t.level_db = level_db.unwrap_or(-120.0);
            let mut chroma_copy = [0.0f32; 12];
            let mut has_chroma = false;

            if let Some(ch) = m.get("chroma").and_then(|v| v.as_array()) {
                t.chroma = ch.iter().filter_map(|x| x.as_f64()).collect();

                for (i, v) in t.chroma.iter().take(12).enumerate() {
                    chroma_copy[i] = *v as f32;
                    has_chroma = true;
                }
            }

            let mut hk_out = String::new();
            let mut hk_tonic = None;
            let mut hk_minor = false;
            let mut hk_scale = String::new();
            let mut hk_scale_name = String::new();
            let mut hk_alt = String::new();
            let mut hc_out = String::new();
            let mut hc_root = None;
            let mut hc_id = String::new();
            let mut hc_ringing = false;
            let mut hc_recent: Vec<(String, i32, String)> = Vec::new();
            let mut has_heard = false;

            if let Some(h) = m.get("heard").and_then(|v| v.as_object()) {
                has_heard = true;
                hk_out = h
                    .get("key")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
                    .unwrap_or("")
                    .to_string();

                if let Some(k) = h.get("key").filter(|v| v.is_object()) {
                    hk_tonic = k.get("tonic").and_then(|v| v.as_i64()).map(|r| r as i32);
                    hk_minor = k.get("minor").and_then(|v| v.as_bool()).unwrap_or(false);
                    hk_scale = k.get("scale").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    hk_scale_name = k.get("scaleName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    hk_alt = k.get("alternative").and_then(|v| v.as_str()).unwrap_or("").to_string();
                }

                hc_out = h
                    .get("chord")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
                    .unwrap_or("")
                    .to_string();

                if let Some(c) = h.get("chord").filter(|v| v.is_object()) {
                    hc_root = c.get("root").and_then(|v| v.as_i64()).map(|r| r as i32);
                    hc_id = c.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    hc_ringing = c.get("ringing").and_then(|v| v.as_bool()).unwrap_or(false);
                }

                t.heard_key = hk_out.clone();
                t.heard_chord = hc_out.clone();

                if let Some(rec) = h.get("recent").and_then(|v| v.as_array()) {
                    t.heard_recent = rec
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("name").and_then(|n| n.as_str()))
                                .map(String::from)
                        })
                        .collect();
                    hc_recent = rec
                        .iter()
                        .filter_map(|x| {
                            let name = x.get("name").and_then(|n| n.as_str())?.to_string();
                            let root = x.get("root").and_then(|r| r.as_i64()).unwrap_or(0) as i32;
                            let id = x.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string();
                            Some((name, root, id))
                        })
                        .collect();
                }
            }

            // In Chords the engine sends an all-zero chroma while the guitar is silent, and none while the
            // sound fades into the noise: a pitch then is noise.
            let chords = has_chroma || state.ext.scale_guide.mode == "chord";
            let silent = chords && chroma_copy.iter().all(|v| *v <= 0.0);
            let note = parse_pitch_class(&t.note_name)
                .filter(|_| t.detected && !silent)
                .map(|pc| (pc, (t.octave + 1) * 12 + pc as i32));

            // A note shows once it reads the same twice, so a pick's attack or an octave blip does not.
            if let Some((pc, midi)) = note
                && state.ext.scale_guide.last_note_reading == Some(midi)
            {
                let label = format!("{}{}", t.note_name.split('/').next().unwrap_or(&t.note_name), t.octave);
                state.ext.scale_guide.last_heard_note = Some((pc, midi, label, std::time::Instant::now()));
            }

            state.ext.scale_guide.last_note_reading = note.map(|(_, midi)| midi);

            if chords {
                let level_db = level_db.unwrap_or(-120.0) as f32;
                let sg = &mut state.ext.scale_guide;

                // Without one, what was heard stands and only the level counts.
                if has_chroma {
                    sg.live_chroma = chroma_copy;
                }

                if sg.chroma_readings.len() < 64 {
                    sg.chroma_readings.push((level_db, chroma_copy));
                }
            }

            if has_heard {
                state.ext.scale_guide.heard_key = hk_out;
                state.ext.scale_guide.heard_key_tonic = hk_tonic;
                state.ext.scale_guide.heard_key_minor = hk_minor;
                state.ext.scale_guide.heard_key_scale = hk_scale;
                state.ext.scale_guide.heard_key_scale_name = hk_scale_name;
                state.ext.scale_guide.heard_key_alt = hk_alt;
                state.ext.scale_guide.heard_chord = hc_out;
                state.ext.scale_guide.heard_chord_root = hc_root;
                state.ext.scale_guide.heard_chord_id = hc_id;
                state.ext.scale_guide.heard_chord_ringing = hc_ringing;
                state.ext.scale_guide.heard_recent_chords = hc_recent;
            }

            true
        }
        // ── Metronome ────────────────────────────────────────────────────
        "metronomeBeat" => {
            state.ext.metronome.current_beat = m.get("beatIndex").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            true
        }
        // ── Input Levelling & Input Mode ─────────────────────────────────
        "inputLevelling" | "inputLevellingState" => {
            let il = &mut state.ext.input_levelling;
            il.active_id = m.get("activeId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            il.training_active = m.get("trainingActive").and_then(|v| v.as_bool()).unwrap_or(false);
            il.target_peak_dbfs = m.get("targetPeakDbfs").and_then(|v| v.as_f64()).unwrap_or(-12.0);

            if let Some(arr) = m.get("profiles").and_then(|v| v.as_array()) {
                il.profiles = arr
                    .iter()
                    .filter_map(|p| {
                        Some(InputLevellingProfile {
                            id: p.get("id").and_then(|x| x.as_str())?.to_string(),
                            name: p
                                .get("name")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.profile"))
                                .to_string(),
                            description: p.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            trim_db: p.get("gainDb").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            peak_dbfs: p.get("capturedPeakDbfs").and_then(|x| x.as_f64()),
                        })
                    })
                    .collect();
            }

            true
        }
        "inputLevellingSaved" => {
            let ok = m.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);

            if ok {
                state.set_toast(tr("common.inputLevellingProfileSaved").to_string());
                state.ext.input_levelling.training_active = false;
                state.ext.input_levelling.save_succeeded = true;
            } else {
                let msg = m
                    .get("message")
                    .or_else(|| m.get("error"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(tr("app.couldNotSaveInputProfile"));
                state.set_toast(msg.to_string());
            }

            true
        }
        "inputLevellingTraining" => {
            let il = &mut state.ext.input_levelling;
            il.training_active = m.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            il.live_peak_dbfs = m.get("livePeakDbfs").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            il.captured_peak_dbfs = m.get("capturedPeakDbfs").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            il.recommended_trim_db = m.get("recommendedTrimDb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            il.clipped = m.get("clipped").and_then(|v| v.as_bool()).unwrap_or(false);
            true
        }
        "inputModeChanged" => {
            let im = &mut state.ext.input_mode;
            let prev_mode = im.mode.clone();
            im.mode = m.get("mode").and_then(|v| v.as_str()).unwrap_or("mono1").to_string();
            im.effective_mode = m
                .get("effectiveMode")
                .and_then(|v| v.as_str())
                .unwrap_or(&im.mode)
                .to_string();
            im.host_controlled = m.get("hostControlled").and_then(|v| v.as_bool()).unwrap_or(false);
            im.input_channels = m.get("inputChannels").and_then(|v| v.as_i64()).unwrap_or(2) as i32;
            im.dual_mono_shared = m.get("dualMonoShared").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let text = |v: &Value, key: &str| v.get(key).and_then(|t| t.as_str()).unwrap_or("").to_string();

            if let Some(options) = m.get("options").and_then(|v| v.as_array()) {
                im.options = options
                    .iter()
                    .map(|o| crate::model_ext::InputModeOption {
                        mode: text(o, "mode"),
                        icon: format!("ui-im-{}", text(o, "icon")),
                        name: text(o, "name"),
                        description: text(o, "description"),
                        unavailable: text(o, "unavailable"),
                    })
                    .collect();
            }

            im.shown_mode = text(m, "shownMode");
            im.fallback = text(m, "fallback");
            im.note = text(m, "note");

            if im.mode != prev_mode {
                state.ext.other_input_hint.dismissed_pair = None;
            }

            state.ext.other_input_hint.suggested_mode = None;
            true
        }
        "otherInputSignalEnded" => state.ext.other_input_hint.suggested_mode.take().is_some(),
        "otherInputSignalDetected" => {
            if !state.ext.environment.standalone {
                return Some(false);
            }

            if m.get("canSwitchTo").and_then(|v| v.as_bool()) == Some(false) {
                return Some(false);
            }

            let im = &state.ext.input_mode;

            if im.host_controlled || im.input_channels < 2 {
                return Some(false);
            }

            let cur = im.mode.as_str();

            if cur != "mono1" && cur != "mono2" {
                return Some(false);
            }

            let active_ch = m.get("activeChannel").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
            let selected_ch = m.get("selectedChannel").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;

            let suggested = match m.get("suggestedMode").and_then(|v| v.as_str()) {
                Some("mono1") => Some("mono1"),
                Some("mono2") => Some("mono2"),
                _ => match active_ch {
                    0 => Some("mono1"),
                    1 => Some("mono2"),
                    _ => None,
                },
            };

            let Some(sugg) = suggested else { return Some(false) };

            if sugg == cur {
                return Some(false);
            }

            let pair = format!("{cur}->{sugg}");

            if state.ext.other_input_hint.dismissed_pair.as_deref() == Some(pair.as_str()) {
                return Some(false);
            }

            let h = &mut state.ext.other_input_hint;
            h.suggested_mode = Some(sugg.to_string());
            h.source_mode = cur.to_string();
            h.active_channel = if active_ch >= 0 {
                active_ch
            } else if sugg == "mono2" {
                1
            } else {
                0
            };
            h.selected_channel = if selected_ch >= 0 {
                selected_ch
            } else if cur == "mono2" {
                1
            } else {
                0
            };
            true
        }
        // ── Looper ───────────────────────────────────────────────────────
        "looperState" => {
            let l = &mut state.ext.looper;
            l.available = m.get("available").and_then(|v| v.as_bool()).unwrap_or(true);
            l.known = true;
            l.state = m.get("state").and_then(|v| v.as_str()).unwrap_or("empty").to_string();
            l.playing = m.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
            l.position_sec = m.get("positionSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.length_sec = m.get("lengthSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.can_undo = m.get("canUndo").and_then(|v| v.as_bool()).unwrap_or(false);
            l.can_redo = m.get("canRedo").and_then(|v| v.as_bool()).unwrap_or(false);
            l.layer_count = m.get("layerCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            l.memory_mb = m.get("memoryMb").and_then(|v| v.as_f64()).unwrap_or(0.0);

            if let Some(mb) = m.get("memoryBudgetMb").and_then(|v| v.as_f64()) {
                l.memory_budget_mb = mb;
            }

            l.armed_waiting_sec = m
                .get("armWaitingSec")
                .or_else(|| m.get("armedWaitingSec"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            l.recorded_sec = m.get("recordedSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.tempo_locked = m.get("tempoLocked").and_then(|v| v.as_bool()).unwrap_or(false);
            l.tempo_bpm = m.get("tempoBpm").and_then(|v| v.as_f64()).unwrap_or(l.tempo_bpm);
            l.click = m.get("click").and_then(|v| v.as_bool()).unwrap_or(l.click);
            l.loop_bars = m.get("bars").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.bar_index = m.get("barIndex").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.click_bar = m.get("clickBar").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.adding_riff_progress = m
                .get("addingRiffs")
                .and_then(|v| v.get(0))
                .map(|riff| riff.get("progress").and_then(|p| p.as_f64()).unwrap_or(0.0));
            l.count_in_beats_left = m.get("countInBeatsLeft").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.project_id = m.get("projectId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            l.project_title = m.get("projectTitle").and_then(|v| v.as_str()).unwrap_or("").to_string();
            l.dirty = m.get("dirty").and_then(|v| v.as_bool()).unwrap_or(false);
            l.recoverable = m.get("recoverable").and_then(|v| v.as_bool()).unwrap_or(false);
            let new_notice = m.get("notice").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let new_detail = m.get("noticeDetail").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let toast_notice = if !new_notice.is_empty() && (new_notice != l.notice || new_detail != l.notice_detail) {
                let base = tr_text(crate::ui_shared::looper_notice(&new_notice));
                Some(if new_detail.is_empty() {
                    base.to_string()
                } else {
                    format!("{base} — {new_detail}")
                })
            } else {
                None
            };
            l.notice = new_notice;
            l.notice_detail = new_detail;

            if let Some(s) = m.get("settings").and_then(|v| v.as_object()) {
                if let Some(v) = s.get("enabled").and_then(|x| x.as_bool()) {
                    l.enabled = v;
                }

                if let Some(v) = s.get("start").and_then(|x| x.as_str()) {
                    l.start_mode = v.to_string();
                }

                if let Some(v) = s.get("length").and_then(|x| x.as_str()) {
                    l.length_mode = v.to_string();
                }

                if let Some(v) = s.get("afterRecord").and_then(|x| x.as_str()) {
                    l.after_record = v.to_string();
                }

                if let Some(v) = s.get("level").and_then(|x| x.as_f64()) {
                    l.level = v;
                }

                if let Some(v) = s.get("bars").and_then(|x| x.as_i64()) {
                    l.bars = v as i32;
                }

                if let Some(v) = s.get("countInBars").and_then(|x| x.as_i64()) {
                    l.count_in_bars = v as i32;
                }

                if let Some(v) = s.get("clickWhileRecording").and_then(|x| x.as_bool()) {
                    l.click_while_recording = v;
                }

                if let Some(v) = s.get("armThresholdDb").and_then(|x| x.as_f64()) {
                    l.arm_threshold_db = v;
                }

                if let Some(v) = s.get("maxSeconds").and_then(|x| x.as_f64()) {
                    l.max_seconds = v;
                }

                if let Some(v) = s.get("memoryBudgetMb").and_then(|x| x.as_f64()) {
                    l.memory_budget_mb = v;
                }

                if let Some(v) = s.get("alignOffsetMs").and_then(|x| x.as_f64()) {
                    l.align_offset_ms = v;
                }
            }

            if l.state == "empty" || l.state == "stopped" {
                l.live_peaks.clear();
            }

            if let Some(tn) = toast_notice {
                state.set_toast(tn);
            }

            true
        }
        "looperLayers" => {
            if let Some(arr) = m.get("layers").and_then(|v| v.as_array()) {
                let prev_peaks: std::collections::HashMap<String, Vec<f32>> = state
                    .ext
                    .looper
                    .layers
                    .iter()
                    .map(|l| (l.id.clone(), l.peaks.clone()))
                    .collect();
                state.ext.looper.layers = arr
                    .iter()
                    .filter_map(|lv| {
                        let id = lv
                            .get("id")
                            .or_else(|| lv.get("layerId"))
                            .and_then(|x| x.as_str())?
                            .to_string();
                        Some(LooperLayer {
                            peaks: prev_peaks.get(&id).cloned().unwrap_or_default(),
                            id,
                            title: lv
                                .get("title")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.layer"))
                                .to_string(),
                            level: lv.get("level").and_then(|x| x.as_f64()).unwrap_or(1.0),
                            balance: lv.get("balance").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            muted: lv.get("muted").and_then(|x| x.as_bool()).unwrap_or(false),
                            solo: lv.get("solo").and_then(|x| x.as_bool()).unwrap_or(false),
                            preset_name: lv
                                .get("tone")
                                .and_then(|t| t.get("presetName"))
                                .or_else(|| lv.get("presetName"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            has_original: lv
                                .get("canRevert")
                                .or_else(|| lv.get("hasOriginal"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false),
                            recording: lv.get("recording").and_then(|x| x.as_bool()).unwrap_or(false),
                            tone_changed: lv.get("toneChanged").and_then(|x| x.as_bool()).unwrap_or(false),
                            is_reamped: matches!(
                                lv.get("wetSource").and_then(|x| x.as_str()),
                                Some("reamp" | "reamped")
                            ),
                            retone_progress: lv
                                .get("retone")
                                .and_then(|r| r.get("progress"))
                                .or_else(|| lv.get("retoneProgress"))
                                .and_then(|x| x.as_f64()),
                        })
                    })
                    .collect();
            }

            true
        }
        "looperWaveforms" => {
            if let Some(obj) = m.get("layers").and_then(|v| v.as_object()) {
                for layer in &mut state.ext.looper.layers {
                    if let Some(w) = obj.get(&layer.id)
                        && let Some(p) = w.get("peaksL").and_then(|v| v.as_array())
                    {
                        layer.peaks = p.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                    }
                }
            }

            if let Some(live) = m
                .get("live")
                .and_then(|w| w.get("peaks").or_else(|| w.get("peaksL")))
                .and_then(|v| v.as_array())
            {
                state.ext.looper.live_peaks = live.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            true
        }
        "looperProjectSaved" => {
            let title = m.get("title").and_then(|v| v.as_str()).unwrap_or("");
            state.ext.looper.dirty = false;
            state.set_toast(tr_args("looper.savedInTheRiffLibrary", &[("title", &title)]));
            true
        }
        "looperProjects" => {
            if let Some(arr) = m.get("projects").and_then(|v| v.as_array()) {
                state.ext.looper.projects = arr
                    .iter()
                    .filter_map(|p| {
                        Some(LooperProjectSummary {
                            id: p.get("id").and_then(|x| x.as_str())?.to_string(),
                            title: p
                                .get("title")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.loop"))
                                .to_string(),
                            layer_count: p.get("layerCount").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                            length_sec: p.get("lengthSec").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            bars: p.get("bars").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        })
                    })
                    .collect();
            }

            true
        }
        _ => return None,
    })
}
