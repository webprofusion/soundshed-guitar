use super::*;

/// The tempo, meter and click of a take, where the message carries them.
fn apply_riff_timing(m: &Value, c: &mut RiffCaptureState) {
    if let Some(bpm) = m.get("tempoBpm").and_then(|v| v.as_f64()) {
        c.tempo_bpm = bpm;
    }

    if let Some(num) = m.get("timeSigNum").and_then(|v| v.as_i64()) {
        c.time_sig_num = (num as i32).max(1);
    }

    if let Some(den) = m.get("timeSigDen").and_then(|v| v.as_i64()) {
        c.time_sig_den = (den as i32).max(1);
    }

    if let Some(click) = m.get("metronomeClickEnabled").and_then(|v| v.as_bool()) {
        c.click_enabled = click;
    }
}

/// A finished take: a recording, an import, a crop, or a library take loaded for editing.
fn apply_riff_capture_stopped(m: &Value, c: &mut RiffCaptureState) {
    let text = |key: &str| m.get(key).and_then(|v| v.as_str()).unwrap_or("");
    let num = |key: &str| m.get(key).and_then(|v| v.as_f64());
    let edit_load = text("source") == "editLoad";

    // Audio for an editor that has been closed, or opened on another take since.
    if edit_load && (c.editing_take_id.is_empty() || text("takeId") != c.editing_take_id) {
        return;
    }

    c.armed = false;
    c.active = false;
    c.has_audio = m.get("hasAudio").and_then(|v| v.as_bool()).unwrap_or(true);

    if !text("takeId").is_empty() {
        c.take_id = text("takeId").to_string();
    }

    c.captured_samples = num("capturedSamples").unwrap_or(0.0);
    c.sample_rate = num("sampleRate").unwrap_or(0.0);

    if let Some(sec) = num("fullDurationSec").filter(|x| *x > 0.0) {
        c.full_duration_sec = sec;
    } else if c.captured_samples > 0.0 && c.sample_rate > 0.0 {
        c.full_duration_sec = c.captured_samples / c.sample_rate;
    }

    if let Some(w) = m.get("waveformPeaks").and_then(|v| v.as_array()) {
        c.waveform_peaks = w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
    }

    if edit_load {
        // The editor took the take's tempo, meter and click from the library when it opened; what
        // the user has changed since stays.
        if !c.trim_dirty {
            c.start_ratio = num("trimStartRatio")
                .unwrap_or(0.0)
                .clamp(0.0, 1.0 - MIN_TRIM_SPAN_RATIO);
            c.end_ratio = num("trimEndRatio")
                .unwrap_or(1.0)
                .clamp(c.start_ratio + MIN_TRIM_SPAN_RATIO, 1.0);
        }

        return;
    }

    apply_riff_timing(m, c);
    c.bars = m.get("bars").and_then(|v| v.as_i64()).unwrap_or(1).max(1) as i32;
    c.preview_at = None;
    c.start_ratio = 0.0;
    c.end_ratio = 1.0;
    c.trim_dirty = false;

    c.from_auto_record = text("source") == "autoRecord";

    if c.has_audio && text("source") != "trim" {
        c.new_take = Some(text("source") == "import");
    }

    // The markers are round the last performance, and saving keeps what is between them.
    if c.from_auto_record {
        c.start_ratio = num("trimStartRatio")
            .unwrap_or(0.0)
            .clamp(0.0, 1.0 - MIN_TRIM_SPAN_RATIO);
        c.end_ratio = num("trimEndRatio")
            .unwrap_or(1.0)
            .clamp(c.start_ratio + MIN_TRIM_SPAN_RATIO, 1.0);
        c.trim_dirty = true;
    }

    // A recording starts mid count-in: the start marker goes to its first bar line.
    if text("source").is_empty() {
        let offset = num("barAlignOffsetSamples").unwrap_or(c.bar_align_offset);

        if offset > 0.0 && offset < c.captured_samples * 0.5 {
            c.start_ratio = offset / c.captured_samples;
        }
    }

    c.bar_align_offset = 0.0;
}

fn forget_take(c: &mut RiffCaptureState) {
    *c = RiffCaptureState {
        count_in_bars: c.count_in_bars,
        ..Default::default()
    };
}

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        // ── Practice Tool ────────────────────────────────────────────────
        "practiceToolFileLoaded" => {
            let p = &mut state.ext.practice;
            p.file_generation += 1;
            p.file_path = m.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.title = m
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.audioTrack"))
                .to_string();
            p.duration_sec = m.get("durationSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            p.position_sec = 0.0;

            let peaks = |key: &str| m.get(key).map(parse_waveform_f32).unwrap_or_default();
            p.waveform_peaks = peaks("waveformPeaksL");

            if p.waveform_peaks.is_empty() {
                p.waveform_peaks = peaks("waveformPeaks");
            }

            p.waveform_peaks_r = peaks("waveformPeaksR");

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
            let wanted = p.tab_wanted_track.take();
            p.tab_opened = wanted.is_none();
            p.tab_track_idx = wanted.unwrap_or(0);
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
            state.ext.practice.tab_wanted_track = None;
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
                "playPause" => {
                    p.pending_tab_play_pause = true;
                    true
                }
                "points" => {
                    // Those of a score closed since are not this one's.
                    if m.get("generation").and_then(|v| v.as_u64()) != Some(p.tab_generation) {
                        return Some(false);
                    }

                    p.pending_tab_points = m.get("syncPoints").filter(|v| v.is_array()).cloned();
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
        "autoRecordState" => {
            let flag = |key: &str| m.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
            let whole = |key: &str| m.get(key).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let next = AutoRecordState {
                available: flag("available"),
                enabled: flag("enabled"),
                seconds: whole("seconds"),
                filled_seconds: whole("filledSeconds"),
                performance_seconds: whole("performanceSeconds"),
            };
            let changed = next != state.ext.auto_record;
            state.ext.auto_record = next;
            changed
        }
        "riffLibraryState" | "riffSaved" | "riffUpdated" => {
            // The Keep Auto Record footswitch saves past the take waiting here.
            let kept = m.get("source").and_then(|v| v.as_str()) == Some("autoRecord");

            if kept {
                state.set_toast(tr("common.riffSaved").to_string());
            }

            // The engine lets go of a take once it is saved.
            if msg_type == "riffSaved" && !kept && state.ext.riffs.capture.editing_riff_id.is_empty() {
                forget_take(&mut state.ext.riffs.capture);
            }

            if let Some(lib) = m.get("library").and_then(|v| v.as_object()) {
                apply_riff_library_obj(lib, &mut state.ext.riffs);
            }

            true
        }
        "riffCaptureArmed" => {
            let c = &mut state.ext.riffs.capture;
            c.armed = true;
            c.active = false;
            c.has_audio = false;
            c.waveform_peaks.clear();
            apply_riff_timing(m, c);
            true
        }
        "riffCaptureStarted" => {
            let c = &mut state.ext.riffs.capture;
            c.armed = false;
            c.active = true;
            c.has_audio = false;
            c.preview_at = None;
            c.waveform_peaks.clear();
            c.captured_samples = 0.0;
            c.take_id = m.get("takeId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            c.bar_align_offset = m.get("barAlignOffsetSamples").and_then(|v| v.as_f64()).unwrap_or(0.0);
            apply_riff_timing(m, c);
            true
        }
        "riffCaptureProgress" => {
            let c = &mut state.ext.riffs.capture;

            if let Some(w) = m.get("waveformPeaks").and_then(|v| v.as_array()) {
                c.waveform_peaks = w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            if let Some(n) = m.get("capturedSamples").and_then(|v| v.as_f64()) {
                c.captured_samples = n;
            }

            if let Some(sr) = m.get("sampleRate").and_then(|v| v.as_f64()).filter(|x| *x > 0.0) {
                c.sample_rate = sr;
            }

            true
        }
        "riffCaptureStopped" => {
            apply_riff_capture_stopped(m, &mut state.ext.riffs.capture);
            true
        }
        "riffCaptureCanceled" => {
            let c = &mut state.ext.riffs.capture;
            c.armed = false;
            c.active = false;

            // Auto Record's take, which the user has just thrown away.
            if m.get("source").and_then(|v| v.as_str()) == Some("autoRecord") && c.editing_riff_id.is_empty() {
                forget_take(c);
            }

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A take that waited for a signal begins inside a bar: the trim starts on the next one.
    #[test]
    fn a_take_that_waited_is_trimmed_from_the_next_bar() {
        let mut st = ClientState::default();
        let started = json!({ "takeId": "t", "sampleRate": 48000.0, "barAlignOffsetSamples": 24000 });
        apply("riffCaptureStarted", &started, &mut st);
        let stopped = json!({ "takeId": "t", "capturedSamples": 96000, "sampleRate": 48000.0, "waveformPeaks": [0.5] });
        apply("riffCaptureStopped", &stopped, &mut st);
        let c = &st.ext.riffs.capture;
        assert!((c.start_ratio - 0.25).abs() < 1e-6, "{}", c.start_ratio);
        assert_eq!(c.end_ratio, 1.0);
    }
}
