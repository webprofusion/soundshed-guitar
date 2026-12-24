use super::*;

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        // ── Presets metadata & folders ───────────────────────────────────
        "presetFolders" => {
            if let Some(af) = m.get("activeFolderId").and_then(|v| v.as_str()) {
                state.ext.active_folder_id = af.to_string();
            }

            if let Some(arr) = m.get("folders").and_then(|v| v.as_array()) {
                state.ext.preset_folders = arr.iter().filter_map(|f| parse_folder_node(f, "")).collect();
            }

            true
        }
        "presetRatings" => {
            if let Some(obj) = m.get("ratings").and_then(|v| v.as_object()) {
                state.ext.preset_ratings.clear();

                for (k, v) in obj {
                    if let Some(r) = v.as_i64() {
                        state.ext.preset_ratings.insert(k.clone(), r as i32);
                    }
                }
            }

            true
        }
        "presetRecents" => {
            if let Some(arr) = m.get("presetIds").and_then(|v| v.as_array()) {
                state.ext.preset_recents = arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
            }

            true
        }
        "presetDirtyChanged" => {
            if let Some(d) = m.get("dirty").and_then(|v| v.as_bool()) {
                state.active_preset_dirty = d;

                if state.ext.composite_edit.active {
                    state.ext.composite_edit.dirty = d;
                }
            }

            true
        }
        "outputMutedChanged" => {
            if let Some(muted) = m.get("muted").and_then(|v| v.as_bool()) {
                state.output_muted = muted;
            }

            true
        }
        "compositePresetList" => {
            if let Some(arr) = m.get("compositePresets").and_then(|v| v.as_array()) {
                state.ext.mixer.composite_presets = arr
                    .iter()
                    .filter_map(|c| {
                        let id = c.get("id").and_then(|x| x.as_str())?.to_string();
                        let name = c.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
                        let description = c.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let tags = c
                            .get("tags")
                            .and_then(|x| x.as_array())
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                            .unwrap_or_default();
                        let mut slot_preset_ids = Vec::new();
                        let mut slot_names = Vec::new();

                        if let Some(slots) = c.get("slots").and_then(|x| x.as_array()) {
                            for sl in slots {
                                if let Some(pid) = sl.get("presetId").and_then(|x| x.as_str()) {
                                    slot_preset_ids.push(pid.to_string());
                                }

                                if let Some(sn) = sl
                                    .get("presetName")
                                    .or_else(|| sl.get("name"))
                                    .and_then(|x| x.as_str())
                                    .filter(|s| !s.is_empty())
                                {
                                    slot_names.push(sn.to_string());
                                }
                            }
                        }

                        Some(crate::model_ext::CompositePresetSummary {
                            id,
                            name,
                            description,
                            tags,
                            slot_preset_ids,
                            slot_names,
                        })
                    })
                    .collect();
            }

            if !state.ext.mixer.active_composite_preset_id.is_empty()
                && !state
                    .ext
                    .mixer
                    .composite_presets
                    .iter()
                    .any(|cp| cp.id == state.ext.mixer.active_composite_preset_id)
            {
                state.ext.mixer.active_composite_preset_id.clear();
            }

            true
        }
        "compositePresetLoaded" | "compositePresetSaved" => {
            if let Some(id) = m
                .get("compositePresetId")
                .or_else(|| m.get("id"))
                .or_else(|| m.get("preset").and_then(|p| p.get("id")))
                .and_then(|v| v.as_str())
            {
                state.ext.mixer.active_composite_preset_id = id.to_string();
            }

            true
        }
        // ── Demo preview status ──────────────────────────────────────────
        "scaleGuidePlayback" => {
            let sg = &mut state.ext.scale_guide;
            sg.play_notes = m
                .get("notes")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|n| {
                            Some(ScaleGuideTimedNote {
                                string: n.get("string")?.as_i64()? as i32,
                                fret: n.get("fret")?.as_i64()? as i32,
                                start_ms: n.get("startMs").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                length_ms: n.get("lengthMs").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                step: n.get("step").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                                chord: n.get("chord").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            sg.play_delay_ms = m.get("delayMs").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
            sg.play_notes_at = Some(std::time::Instant::now());
            sg.play_last_chord = None;
            true
        }
        "previewStarted" if m.get("id").and_then(|v| v.as_str()) == Some(SCALE_GUIDE_PREVIEW_ID) => {
            let sg = &mut state.ext.scale_guide;
            sg.playing = true;
            sg.play_requested_at = None;
            true
        }
        "previewComplete" | "previewStopped"
            if m.get("id").and_then(|v| v.as_str()) == Some(SCALE_GUIDE_PREVIEW_ID) =>
        {
            state.ext.scale_guide.clear_playback();
            true
        }
        "previewStarted" => {
            let pid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");

            if pid != SCALE_GUIDE_PREVIEW_ID {
                state.demo_playing = true;
                let capture = &mut state.ext.riffs.capture;
                capture.preview_at = capture.is_preview_of(pid).then(std::time::Instant::now);
                capture.preview_from = capture.start_ratio;

                if !pid.is_empty() {
                    if state.demo_clips.iter().any(|c| c.id == pid) {
                        state.active_demo_clip_id = pid.to_string();
                    } else if state
                        .ext
                        .riffs
                        .riffs
                        .iter()
                        .any(|r| r.takes.iter().any(|t| t.id == pid))
                    {
                        state.active_demo_clip_id = format!("riff:{pid}");
                        state.ext.riffs.playing_take_id = pid.to_string();
                    }
                }
            }

            true
        }
        "previewComplete" | "previewStopped" => {
            let pid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");

            if pid != SCALE_GUIDE_PREVIEW_ID {
                state.demo_playing = false;
                state.ext.riffs.playing_take_id.clear();
                state.ext.riffs.capture.preview_at = None;
            }

            true
        }
        "demoAudioRenderSaved" => {
            let path = m.get("path").and_then(|v| v.as_str()).unwrap_or("WAV");
            state.set_toast(tr_args("app.demoWavSaved", &[("path", &path)]));
            true
        }
        "demoAudioRenderFailed" => {
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.renderFailed"));
            state.set_toast(tr_args("app.demoRenderFailed", &[("msg", &msg)]));
            true
        }
        // ── Telemetry: Spectrum (`sldS`), Loudness (`sldL`), Analyzer (`sldA`), Spatial, DSP Perf ──
        "sldRoster" => {
            if let Some(sr) = m.get("spectrogramRange").and_then(|v| v.as_array())
                && sr.len() >= 4
            {
                state.ext.analyzer.spectrogram_range = [
                    sr[0].as_f64().unwrap_or(-90.0),
                    sr[1].as_f64().unwrap_or(0.0),
                    sr[2].as_f64().unwrap_or(20.0),
                    sr[3].as_f64().unwrap_or(20000.0),
                ];
            }

            if let Some(br) = m.get("barkRange").and_then(|v| v.as_array())
                && br.len() >= 4
            {
                state.ext.analyzer.bark_range = [
                    br[0].as_f64().unwrap_or(-90.0),
                    br[1].as_f64().unwrap_or(0.0),
                    br[2].as_f64().unwrap_or(20.0),
                    br[3].as_f64().unwrap_or(20000.0),
                ];
            }

            false
        }
        "sldS" => {
            if let Some(bins) = m.get("s").and_then(|v| v.as_array()) {
                state.spectrum_bins = bins.iter().filter_map(|x| x.as_f64()).collect();
                let now = std::time::Instant::now();
                let since = state
                    .spectrum_updated_at
                    .map_or(0.5, |at| (now - at).as_secs_f64().min(0.5));
                let fall_db = 30.0 * since;
                state.spectrum_updated_at = Some(now);

                if let Some(ob) = m.get("o").and_then(|v| v.as_array()) {
                    state.output_spectrum_bins = ob.iter().filter_map(|x| x.as_f64()).collect();
                }

                if let Some(r) = m.get("r").and_then(|v| v.as_array())
                    && r.len() >= 2
                    && !state.spectrum_bins.is_empty()
                {
                    let min_hz = r[0].as_f64().unwrap_or(20.0).max(1.0);
                    let max_hz = r[1].as_f64().unwrap_or(20000.0).max(min_hz + 1.0);
                    let n = state.spectrum_bins.len();
                    state.spectrum_freqs = (0..n)
                        .map(|i| {
                            let t = i as f64 / (n.saturating_sub(1).max(1)) as f64;
                            min_hz * (max_hz / min_hz).powf(t)
                        })
                        .collect();
                }

                if let Some(bands) = m.get("b").and_then(|v| v.as_array()) {
                    let last = std::mem::take(&mut state.ext.multiband_bands);
                    state.ext.multiband_bands = bands
                        .iter()
                        .enumerate()
                        .filter_map(|(i, bv)| {
                            let arr = bv.as_array()?;

                            if arr.len() < 4 {
                                return None;
                            }

                            Some(MultibandBandState {
                                low_hz: arr[0].as_f64().unwrap_or(20.0),
                                high_hz: arr[1].as_f64().unwrap_or(20000.0),
                                // A band letting go falls back steadily rather than flickering.
                                gr_db: arr[2]
                                    .as_f64()
                                    .unwrap_or(0.0)
                                    .max(last.get(i).map_or(0.0, |b| b.gr_db - fall_db)),
                                level_db: arr[3].as_f64().unwrap_or(-120.0),
                                threshold_db: arr.get(4).and_then(|x| x.as_f64()),
                            })
                        })
                        .collect();
                }

                return Some(true);
            }

            false
        }
        "sldL" => {
            if let Some(arr) = m.get("l").and_then(|v| v.as_array())
                && arr.len() >= 4
            {
                let lr = LoudnessReading {
                    momentary: arr[0].as_f64().filter(|x| x.is_finite() && *x > -119.5),
                    short_term: arr[1].as_f64().filter(|x| x.is_finite() && *x > -119.5),
                    integrated: arr[2].as_f64().filter(|x| x.is_finite() && *x > -119.5),
                    integrated_seconds: arr[3].as_f64().unwrap_or(0.0),
                };

                if m.get("scope").and_then(|v| v.as_str()) == Some("output") {
                    state.ext.dsp_perf.output_loudness = lr;
                } else {
                    state.ext.dsp_perf.node_loudness = lr;
                }

                return Some(true);
            }

            false
        }
        "sldA" => {
            // One entry per analyzer: a chain can have several, each sending its own.
            let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let an = state.ext.analyzers.entry(id.clone()).or_default();
            an.node_id = id;

            // Engine `sldA.l`: [peakPercent, rmsPercent, rmsDbu, rmsDbv, rmsVolts, momentaryLufs, shortTermLufs, integratedLufs, activeChannelCount, stereoFlag, loudnessValidFlag]
            if let Some(l) = m.get("l").and_then(|v| v.as_array()) {
                if l.len() >= 2 {
                    an.peak_percent = l[0].as_f64().unwrap_or(0.0);
                    an.rms_percent = l[1].as_f64().unwrap_or(0.0);
                    an.peak_dbfs = if an.peak_percent > 1e-4 {
                        20.0 * (an.peak_percent / 100.0).log10()
                    } else {
                        -120.0
                    };
                    an.rms_dbfs = if an.rms_percent > 1e-4 {
                        20.0 * (an.rms_percent / 100.0).log10()
                    } else {
                        -120.0
                    };
                }

                if l.len() >= 5 {
                    an.rms_dbu = l[2].as_f64().unwrap_or(-120.0);
                    an.rms_dbv = l[3].as_f64().unwrap_or(-120.0);
                    an.rms_volts = l[4].as_f64().unwrap_or(0.0);
                }

                if l.len() >= 8 {
                    an.momentary_lufs = l[5].as_f64().unwrap_or(-120.0);
                    an.short_term_lufs = l[6].as_f64().unwrap_or(-120.0);
                    an.integrated_lufs = l[7].as_f64().unwrap_or(-120.0);
                }

                if l.len() >= 11 {
                    an.active_channels = l[8].as_f64().unwrap_or(0.0).round() as i32;
                    an.stereo = l[9].as_f64().unwrap_or(0.0) >= 0.5;
                    an.loudness_valid = l[10].as_f64().unwrap_or(0.0) >= 0.5;
                }
            }

            if let Some(b) = m.get("b").and_then(|v| v.as_array()) {
                an.bark_bands = b.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            if let Some(s) = m.get("s").and_then(|v| v.as_array()) {
                let row: Vec<f32> = s.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();

                if !row.is_empty() {
                    an.spectrogram_rows.push(row);

                    if an.spectrogram_rows.len() > 96 {
                        an.spectrogram_rows.remove(0);
                    }
                }
            }

            true
        }
        "spatialPosition" => {
            if let Some(nodes) = m.get("nodes").and_then(|v| v.as_array()) {
                let spatial = &mut state.ext.spatial;
                let id_of = |n: &Value| n.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                spatial.retain(|id, _| nodes.iter().any(|n| id_of(n) == *id));

                for n in nodes {
                    let num = |key: &str, fallback: f64| n.get(key).and_then(|x| x.as_f64()).unwrap_or(fallback);
                    let sp = spatial.entry(id_of(n)).or_default();
                    sp.azimuth = num("azimuth", 0.0);
                    sp.elevation = num("elevation", 0.0);
                    sp.distance = num("distance", 1.0);
                    sp.itd_us = num("itdUs", 0.0);
                    sp.ild_db = num("ildDb", 0.0);
                    sp.moving = n.get("moving").and_then(|x| x.as_bool()).unwrap_or(false);

                    // Its path, for as long as it moves.
                    if sp.moving {
                        sp.trail.push((sp.azimuth as f32, sp.distance as f32));

                        if sp.trail.len() > 96 {
                            sp.trail.remove(0);
                        }
                    } else {
                        sp.trail.clear();
                    }
                }

                return Some(!nodes.is_empty());
            }

            false
        }
        "dspPerformance" => {
            if let Some(stats) = m.get("stats").and_then(|v| v.as_object()) {
                let dp = &mut state.ext.dsp_perf;
                dp.total_processing_us = stats
                    .get("totalProcessingTimeUs")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                dp.real_time_us = stats.get("realTimeUs").and_then(|v| v.as_f64()).unwrap_or(10667.0);
                dp.dsp_load_percent = stats.get("dspLoadPercent").and_then(|v| v.as_f64()).unwrap_or(0.0);
                dp.peak_dsp_load_percent = stats
                    .get("peakDspLoadPercent")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(dp.dsp_load_percent);
                dp.total_latency_samples =
                    stats.get("totalLatencySamples").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                dp.load_history.push(dp.dsp_load_percent as f32);

                if dp.load_history.len() > 100 {
                    dp.load_history.remove(0);
                }

                if let Some(nt) = stats.get("nodeProcessingTimesUs").and_then(|v| v.as_object()) {
                    dp.node_times_us.clear();

                    for (k, v) in nt {
                        if let Some(f) = v.as_f64() {
                            dp.node_times_us.insert(k.clone(), f);
                        }
                    }
                }

                if let Some(nl) = stats.get("nodeLatencySamples").and_then(|v| v.as_object()) {
                    dp.node_latency_samples.clear();

                    for (k, v) in nl {
                        if let Some(i) = v.as_i64() {
                            dp.node_latency_samples.insert(k.clone(), i as i32);
                        }
                    }
                }
            }

            if let Some(sr) = m.get("sampleRate").and_then(|v| v.as_f64()) {
                state.ext.dsp_perf.sample_rate = sr;
                state.telemetry.sample_rate = sr;
            }

            if let Some(bs) = m.get("blockSize").and_then(|v| v.as_i64()) {
                state.ext.dsp_perf.block_size = bs as i32;
            }

            true
        }
        // ── Gate Learn & IR Alignment ────────────────────────────────────
        "gateLearnStatus" => {
            let gl = &mut state.ext.gate_learn;
            let scope = m.get("scope").and_then(|v| v.as_str()).unwrap_or("");
            let node_id = m.get("nodeId").and_then(|v| v.as_str()).unwrap_or("");
            // Another gate's noise is not this one's. Its own last noise floor stays drawn while it
            // listens again, and when that fails.
            const NOT_HEARD: f64 = -120.0;

            if gl.scope != scope || gl.node_id != node_id {
                *gl = GateLearnState {
                    scope: scope.to_string(),
                    node_id: node_id.to_string(),
                    noise_floor_db: NOT_HEARD,
                    ..GateLearnState::default()
                };
            }

            gl.state = m.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
            gl.progress = m.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
            gl.level_db = m.get("levelDb").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            gl.spread_db = m.get("spreadDb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            gl.threshold_db = m.get("thresholdDb").and_then(|v| v.as_f64()).unwrap_or(-60.0);
            gl.reason = m.get("reason").and_then(|v| v.as_str()).unwrap_or("").to_string();
            // What a listen stopped by playing heard is not noise.
            let heard_playing = gl.state == "failed" && gl.reason == "playing";

            if let Some(floor) = m.get("noiseFloorDb").and_then(|v| v.as_f64())
                && !heard_playing
            {
                gl.noise_floor_db = floor;
            }

            if let Some(bands) = m.get("bands").and_then(|v| v.as_array()) {
                gl.bands_floor_db = bands
                    .iter()
                    .enumerate()
                    .map(|(i, b)| {
                        let floor = b.get("noiseFloorDb").and_then(|x| x.as_f64());
                        let last = gl.bands_floor_db.get(i).copied();
                        floor.filter(|_| !heard_playing).or(last).unwrap_or(NOT_HEARD)
                    })
                    .collect();
                gl.bands_level_db = bands
                    .iter()
                    .map(|b| b.get("levelDb").and_then(|x| x.as_f64()).unwrap_or(-120.0))
                    .collect();
                gl.bands_threshold_db = bands
                    .iter()
                    .map(|b| b.get("thresholdDb").and_then(|x| x.as_f64()).unwrap_or(-60.0))
                    .collect();
            }

            true
        }
        "irAlignment" => {
            let ia = &mut state.ext.ir_alignment;

            // Nothing of the last pair's stays up: its waveforms, a 0 % match and a 0 ms Auto-Align.
            if let Some(err) = m.get("error").and_then(|v| v.as_str()) {
                let error = if err.is_empty() {
                    tr("app.noAnalysisCameBack").to_string()
                } else {
                    err.to_string()
                };
                *ia = IrAlignmentData {
                    error,
                    ..IrAlignmentData::default()
                };
                return Some(true);
            }

            ia.error.clear();
            ia.sample_rate = m.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(48000.0);
            ia.aligned_offset_ms = m.get("alignedOffsetMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            ia.invert_b = m.get("invertB").and_then(|v| v.as_bool()).unwrap_or(false);
            ia.match_score = m.get("match").and_then(|v| v.as_f64()).unwrap_or(0.0);
            ia.onset_a_ms = m.get("onsetAMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            ia.onset_b_ms = m.get("onsetBMs").and_then(|v| v.as_f64()).unwrap_or(0.0);

            if let Some(a) = m.get("waveformA") {
                ia.waveform_a = parse_waveform_f32(a);
            }

            if let Some(b) = m.get("waveformB") {
                ia.waveform_b = parse_waveform_f32(b);
            }

            if let Some(mo) = m.get("matchByOffset").and_then(|v| v.as_array()) {
                ia.match_by_offset = mo.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            true
        }
        "irAlignmentResponse" => {
            let ia = &mut state.ext.ir_alignment;

            if let Some(f) = m.get("frequencies").and_then(|v| v.as_array()) {
                ia.summed_freqs = f.iter().filter_map(|x| x.as_f64()).collect();
            }

            if let Some(s) = m.get("summedDb").and_then(|v| v.as_array()) {
                ia.summed_db = s.iter().filter_map(|x| x.as_f64()).collect();
            }

            if let Some(u) = m.get("unrelatedDb").and_then(|v| v.as_array()) {
                ia.unrelated_db = u.iter().filter_map(|x| x.as_f64()).collect();
            }

            true
        }
        "simpleCabIrMatch" => {
            let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let rms = m.get("rmsErrorDb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let res_id = m.get("resourceId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut params = std::collections::BTreeMap::new();

            if let Some(obj) = m.get("params").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(f) = v.as_f64() {
                        params.insert(k.clone(), f);
                    }
                }
            }

            if !err.is_empty() {
                state.set_toast(format!("{}: {err}", tr("effects.matchFailed")));
            } else {
                let ir_name = state
                    .resources
                    .get("ir")
                    .and_then(|list| list.iter().find(|r| r.id == res_id))
                    .map(|r| r.name.as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(&res_id);
                let error = tr_args("effects.shapeWithinDb", &[("rmsErrorDb", &format!("{rms:.1}"))]);
                state.set_toast(format!("{}: {ir_name}{error}", tr("effects.cabinetMatched")));
            }

            state.ext.cab_busy = None;
            state.ext.simple_cab_match = Some(SimpleCabMatchResult {
                resource_id: res_id,
                rms_error_db: rms,
                params,
                error: err,
            });
            true
        }
        _ => return None,
    })
}
