use super::*;

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        // ── Practice Tool ────────────────────────────────────────────────
        "practiceToolFileLoaded" => {
            let p = &mut state.ext.practice;
            p.file_path = m.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.title = m
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.audioTrack"))
                .to_string();
            p.duration_sec = m.get("durationSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            p.position_sec = 0.0;

            if let Some(wl) = m
                .get("waveformPeaksL")
                .or_else(|| m.get("waveformPeaks"))
                .and_then(|v| v.as_array())
            {
                let left: Vec<f32> = wl.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();

                if let Some(wr) = m.get("waveformPeaksR").and_then(|v| v.as_array()) {
                    let right: Vec<f32> = wr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                    p.waveform_peaks_r = right.clone();
                    p.waveform_peaks = left
                        .iter()
                        .enumerate()
                        .map(|(i, &lv)| right.get(i).map(|&rv| lv.max(rv)).unwrap_or(lv))
                        .collect();
                } else {
                    p.waveform_peaks_r = left.clone();
                    p.waveform_peaks = left;
                }
            }

            // Restore saved per-file loops from practiceTool.loops setting
            let loop_key = format!("{}|{:.2}", p.file_path.trim().to_lowercase(), p.duration_sec);
            p.saved_loops.clear();
            p.active_loop_idx = None;

            if let Some(arr) = state
                .ext
                .app_settings
                .get(app_config::PRACTICE_TOOL_LOOPS)
                .and_then(|v| v.get(&loop_key))
                .and_then(|v| v.as_array())
            {
                for lv in arr {
                    let name = lv
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.loop"))
                        .to_string();
                    let start = lv.get("startSec").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    let end = lv.get("endSec").and_then(|x| x.as_f64()).unwrap_or(0.0);

                    if end > start {
                        let id = lv
                            .get("id")
                            .and_then(|x| x.as_str())
                            .filter(|x| !x.is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| new_practice_loop_id(&p.saved_loops));
                        let settings = lv.get("settings").and_then(PracticeLoopSettings::from_json);
                        p.saved_loops.push(PracticeLoopItem {
                            id,
                            name,
                            start_sec: start,
                            end_sec: end,
                            settings,
                        });
                    }
                }
            }

            true
        }
        "practiceToolTransportState" => {
            let p = &mut state.ext.practice;
            p.transport = m.get("state").and_then(|v| v.as_str()).unwrap_or("stopped").to_string();
            p.position_sec = m.get("positionSec").and_then(|v| v.as_f64()).unwrap_or(p.position_sec);
            true
        }
        "practiceToolPlaybackEnded" => {
            state.ext.practice.transport = "stopped".to_string();
            state.ext.practice.position_sec = 0.0;
            true
        }
        "practiceToolStemsState" => {
            let p = &mut state.ext.practice;
            p.stems_available = m.get("engineAvailable").and_then(|v| v.as_bool()).unwrap_or(true);
            p.stems_model_downloaded = m
                .get("modelDownloaded")
                .and_then(|v| v.as_bool())
                .unwrap_or(p.stems_model_downloaded);
            p.stems_cached_available = m.get("cachedAvailable").and_then(|v| v.as_bool()).unwrap_or(false);
            p.stems_status = m.get("status").and_then(|v| v.as_str()).unwrap_or("idle").to_string();
            p.stems_progress = m.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
            p.stems_stage = m.get("stage").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.stems_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if let Some(arr) = m.get("stems").and_then(|v| v.as_array()) {
                let is_ready = p.stems_status == "ready";

                for sv in arr {
                    let sid = sv
                        .get("id")
                        .or_else(|| sv.get("label"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("");

                    if let Some(st) = p.stems.iter_mut().find(|s| s.name.eq_ignore_ascii_case(sid)) {
                        st.gain = sv.get("gain").and_then(|x| x.as_f64()).unwrap_or(st.gain);
                        st.muted = sv.get("muted").and_then(|x| x.as_bool()).unwrap_or(st.muted);
                        st.solo = sv.get("solo").and_then(|x| x.as_bool()).unwrap_or(st.solo);

                        if !is_ready {
                            st.waveform_peaks.clear();
                        } else if let Some(wp) = sv.get("waveformPeaks") {
                            let peaks = parse_waveform_f32(wp);

                            if !peaks.is_empty() {
                                st.waveform_peaks = peaks;
                            }
                        }
                    }
                }
            } else if let Some(stems) = m.get("stems").and_then(|v| v.as_object()) {
                let is_ready = p.stems_status == "ready";

                for st in &mut p.stems {
                    let key = st.name.to_lowercase();

                    if let Some(sv) = stems.get(&key).or_else(|| stems.get(&st.name)) {
                        st.gain = sv.get("gain").and_then(|x| x.as_f64()).unwrap_or(st.gain);
                        st.muted = sv.get("muted").and_then(|x| x.as_bool()).unwrap_or(st.muted);
                        st.solo = sv.get("solo").and_then(|x| x.as_bool()).unwrap_or(st.solo);

                        if !is_ready {
                            st.waveform_peaks.clear();
                        } else if let Some(wp) = sv.get("waveformPeaks") {
                            let peaks = parse_waveform_f32(wp);

                            if !peaks.is_empty() {
                                st.waveform_peaks = peaks;
                            }
                        }
                    }
                }
            }

            true
        }
        "practiceToolSmartMetronomeState" => {
            let sm = &mut state.ext.practice.smart_metro;
            sm.enabled = m.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            sm.valid = m.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
            sm.bpm = m.get("bpm").and_then(|v| v.as_f64()).unwrap_or(120.0);
            sm.effective_bpm = m.get("effectiveBpm").and_then(|v| v.as_f64()).unwrap_or(sm.bpm);
            sm.time_sig_num = m.get("timeSigNum").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            sm.time_sig_den = m.get("timeSigDen").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            sm.offset_sec = m.get("offsetSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            sm.confidence = m.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
            sm.from_drums = m.get("fromDrums").and_then(|v| v.as_bool()).unwrap_or(false);
            true
        }
        "practiceToolTabLoaded" => {
            let p = &mut state.ext.practice;
            p.tab_id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.tab_file_name = m
                .get("fileName")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.tab"))
                .to_string();
            let raw_b64 = m.get("data").and_then(|v| v.as_str()).unwrap_or("");
            p.tab_data_len = (raw_b64.len() * 3) / 4;
            p.tab_data_base64 = raw_b64.to_string();
            p.tab_generation = p.tab_generation.wrapping_add(1).max(1);
            p.tab_tracks.clear();
            p.tab_track_idx = 0;
            p.tab_webview_unavailable = false;
            p.tab_error.clear();
            let msg = tr_args("app.loadedTablature", &[("tabFileName", &p.tab_file_name)]);
            state.set_toast(msg);
            true
        }
        "practiceToolTabFailed" => {
            let err = m
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.failedToLoadTablature"));
            state.ext.practice.tab_error = err.to_string();
            state.set_toast(tr_args("app.tabError", &[("err", &err)]));
            true
        }
        "runePracticeTabEvent" => {
            let p = &mut state.ext.practice;

            match m.get("event").and_then(|v| v.as_str()).unwrap_or("") {
                "tracks" => {
                    p.tab_tracks = m
                        .get("tracks")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|t| t.as_str().map(String::from))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();

                    if p.tab_track_idx >= p.tab_tracks.len() {
                        p.tab_track_idx = 0;
                    }

                    true
                }
                "seek" => {
                    if let Some(ms) = m.get("ms").and_then(|v| v.as_f64())
                        && ms.is_finite()
                        && ms >= 0.0
                        && p.duration_sec > 0.0
                    {
                        let sec = (ms / 1000.0).clamp(0.0, p.duration_sec);
                        p.position_sec = sec;
                        p.pending_tab_seek_sec = Some(sec);
                        return Some(true);
                    }

                    false
                }
                "error" => {
                    let err = m
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or(tr("app.failedToLoadTablature"));
                    p.tab_error = err.to_string();
                    true
                }
                "unavailable" => {
                    p.tab_webview_unavailable = true;
                    true
                }
                _ => false,
            }
        }
        // ── Riff Library & Capture ───────────────────────────────────────
        "riffLibraryState" | "riffSaved" | "riffUpdated" => {
            if let Some(lib) = m.get("library").and_then(|v| v.as_object()) {
                apply_riff_library_obj(lib, &mut state.ext.riffs);
            }

            true
        }
        "riffCaptureArmed" => {
            state.ext.riffs.capture.armed = true;
            state.ext.riffs.capture.active = false;
            true
        }
        "riffCaptureStarted" => {
            state.ext.riffs.capture.armed = false;
            state.ext.riffs.capture.active = true;
            state.ext.riffs.capture.take_id = m.get("takeId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            true
        }
        "riffCaptureProgress" => {
            if let Some(w) = m.get("waveformPeaks").and_then(|v| v.as_array()) {
                state.ext.riffs.capture.waveform_peaks =
                    w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            true
        }
        "riffCaptureStopped" => {
            let c = &mut state.ext.riffs.capture;
            c.armed = false;
            c.active = false;
            c.has_audio = m.get("hasAudio").and_then(|v| v.as_bool()).unwrap_or(true);

            if let Some(tid) = m.get("takeId").and_then(|v| v.as_str()) {
                c.take_id = tid.to_string();
            }

            if let Some(bpm) = m.get("tempoBpm").and_then(|v| v.as_f64()) {
                c.tempo_bpm = bpm;
            }

            if let Some(bars) = m.get("bars").and_then(|v| v.as_i64()) {
                c.bars = bars as i32;
            }

            if let Some(dur) = m.get("fullDurationSec").and_then(|v| v.as_f64()) {
                c.full_duration_sec = dur;
            } else {
                let samples = m.get("capturedSamples").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let sr = m.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(48000.0).max(1.0);

                if samples > 0.0 {
                    c.full_duration_sec = samples / sr;
                }
            }

            c.start_ratio = m
                .get("trimStartRatio")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .clamp(0.0, 0.99);
            c.end_ratio = m
                .get("trimEndRatio")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(c.start_ratio + 0.01, 1.0);

            if let Some(w) = m.get("waveformPeaks").and_then(|v| v.as_array()) {
                c.waveform_peaks = w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            true
        }
        "riffCaptureCanceled" => {
            state.ext.riffs.capture.armed = false;
            state.ext.riffs.capture.active = false;
            true
        }
        // ── Setlists ─────────────────────────────────────────────────────
        "setlists" => {
            let sl = &mut state.ext.setlists;

            if let Some(id) = m.get("activeSetlistId").and_then(|v| v.as_str()) {
                sl.active_setlist_id = id.to_string();
            }

            if let Some(ci) = m.get("cursorIndex").and_then(|v| v.as_i64()) {
                sl.cursor_index = ci as i32;
            }

            if let Some(arr) = m.get("setlists").and_then(|v| v.as_array()) {
                sl.banks = arr
                    .iter()
                    .filter_map(|b| {
                        let id = b.get("id").and_then(|x| x.as_str())?.to_string();
                        let name = b
                            .get("name")
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.bank2"))
                            .to_string();
                        let bank_number = b.get("bank").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        let slots = b
                            .get("slots")
                            .or_else(|| b.get("presetIds"))
                            .and_then(|x| x.as_array())
                            .map(|a| {
                                a.iter()
                                    .map(|s| {
                                        s.as_str()
                                            .or_else(|| s.get("presetId").and_then(|p| p.as_str()))
                                            .unwrap_or("")
                                            .to_string()
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        Some(SetlistBank {
                            id,
                            name,
                            bank_number,
                            slots,
                        })
                    })
                    .collect();
            }

            true
        }
        "setlistCursorChanged" => {
            if let Some(id) = m.get("activeSetlistId").and_then(|v| v.as_str()) {
                state.ext.setlists.active_setlist_id = id.to_string();
            }

            if let Some(ci) = m.get("cursorIndex").and_then(|v| v.as_i64()) {
                state.ext.setlists.cursor_index = ci as i32;
            }

            true
        }
        // ── Automation / MIDI ────────────────────────────────────────────
        "automation" => {
            if let Some(obj) = m.as_object() {
                apply_automation_obj(obj, &mut state.ext.automation);
            }

            true
        }
        "midiLearnCapture" => {
            state.ext.automation.midi_learn_slot_id.clear();
            let raw_ch = m.get("channel").and_then(|v| v.as_i64()).unwrap_or(-1);
            let ch_disp = if let Some(lbl) = m.get("channelLabel").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                lbl.to_string()
            } else if raw_ch < 0 {
                tr("common.any").to_string()
            } else {
                format!("{}", raw_ch + 1)
            };

            let ev_type = match m.get("eventType") {
                Some(Value::String(s)) if !s.is_empty() => s.as_str(),
                Some(Value::Number(n)) => match n.as_i64().unwrap_or(0) {
                    1 => "PC",
                    2 => "NoteOn",
                    3 => "NoteOff",
                    4 => "PB",
                    _ => "CC",
                },
                _ => "CC",
            };

            let cc = m
                .get("controller")
                .or_else(|| m.get("data1"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            state.set_toast(tr_args(
                "app.midiLearnedCh",
                &[("chDisp", &ch_disp), ("evType", &ev_type), ("value", &cc)],
            ));
            true
        }
        "midiLog" => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let total_s = (secs / 1000) % 86400;
            let hh = total_s / 3600;
            let mm = (total_s / 60) % 60;
            let ss = total_s % 60;
            let ms = secs % 1000;
            let raw_ch = m.get("channel").and_then(|v| v.as_i64()).unwrap_or(0);
            let ch_1based = m
                .get("channelLabel")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or_else(|| (raw_ch as i32) + 1);
            state.ext.automation.midi_log.push(MidiLogEntry {
                timestamp: format!("{hh:02}:{mm:02}:{ss:02}.{ms:03}"),
                midi_type: m.get("midiType").and_then(|v| v.as_str()).unwrap_or("CC").to_string(),
                channel: ch_1based,
                data1: m.get("data1").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                data2: m.get("data2").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            });

            if state.ext.automation.midi_log.len() > 200 {
                state.ext.automation.midi_log.remove(0);
            }

            true
        }
        _ => return None,
    })
}
