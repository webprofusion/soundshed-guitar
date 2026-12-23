use super::*;

pub fn fx_item_key(effect_type: &str, blend_id: &str, custom_effect_id: &str) -> String {
    format!(
        "{}|{}|{}",
        effect_type.trim().to_lowercase(),
        blend_id.trim(),
        custom_effect_id.trim()
    )
}

pub(super) fn parse_unique_strings(arr: &[Value], max_len: Option<usize>) -> Vec<String> {
    let mut out = Vec::new();

    for v in arr {
        if let Some(s) = v.as_str() {
            let trimmed = s.trim();

            if !trimmed.is_empty() && !out.iter().any(|x: &String| x == trimmed) {
                out.push(trimmed.to_string());

                if let Some(limit) = max_len
                    && out.len() >= limit
                {
                    break;
                }
            }
        }
    }

    out
}

pub(super) fn apply_ui_settings_obj(obj: &serde_json::Map<String, Value>, state: &mut ClientState) -> bool {
    let mut changed = false;

    if let Some(value) = obj.get("zoom")
        && let Some(zoom) = value.as_f64()
        && state.ext.ui_settings_sent.accepts("zoom", value)
    {
        state.zoom = (zoom as f32).clamp(crate::ui_shared::ZOOM_MIN, crate::ui_shared::ZOOM_MAX);
        changed = true;
    }

    for key in crate::model_ext::UiSettings::KEYS {
        if let Some(value) = obj.get(key)
            && state.ext.ui_settings_sent.accepts(key, value)
        {
            state.ext.ui_settings.set(key, value);
            changed = true;
        }
    }

    if let Some(favs) = obj.get("fxFavorites").and_then(|v| v.as_array()) {
        state.ext.fx_favorites = parse_unique_strings(favs, None);
        changed = true;
    }

    if let Some(recs) = obj.get("fxRecents").and_then(|v| v.as_array()) {
        state.ext.fx_recents = parse_unique_strings(recs, Some(12));
        changed = true;
    }

    changed
}

pub(super) fn apply_metronome_obj(metro: &serde_json::Map<String, Value>, state: &mut ClientState) {
    let mt = &mut state.ext.metronome;

    if let Some(bpm) = metro.get("bpm").and_then(|v| v.as_f64()) {
        mt.bpm = bpm;
    }

    if let Some(en) = metro.get("enabled").and_then(|v| v.as_bool()) {
        mt.enabled = en;
    }

    if let Some(v) = metro.get("volumeDb").and_then(|v| v.as_f64()) {
        mt.volume_db = v;
    }

    if let Some(v) = metro.get("pan").and_then(|v| v.as_f64()) {
        mt.pan = v;
    }

    if let Some(v) = metro.get("clickType").and_then(|v| v.as_str()) {
        mt.click_type = v.to_string();
    }

    if let Some(v) = metro.get("timeSigNum").and_then(|v| v.as_i64()) {
        mt.time_sig_num = v as i32;
    }

    if let Some(v) = metro.get("timeSigDen").and_then(|v| v.as_i64()) {
        mt.time_sig_den = v as i32;
    }

    if let Some(v) = metro.get("grouping").and_then(|v| v.as_str()) {
        mt.grouping = v.to_string();
    }

    if let Some(v) = metro.get("subdivision").and_then(|v| v.as_str()) {
        mt.subdivision = v.to_string();
    }

    if let Some(v) = metro.get("tempoLocked").and_then(|v| v.as_bool()) {
        mt.tempo_locked = v;
    }

    if let Some(v) = metro.get("editable").and_then(|v| v.as_bool()) {
        mt.editable = v;
    }

    if let Some(v) = metro.get("source").and_then(|v| v.as_str()) {
        mt.source = v.to_string();
    }

    if let Some(subs) = metro.get("subdivisions").and_then(|v| v.as_array()) {
        let parsed: Vec<(String, i32)> = subs
            .iter()
            .filter_map(|s| {
                let id = s.get("id").and_then(|x| x.as_str())?.to_string();
                let ticks = s.get("ticksPerBeat").and_then(|x| x.as_i64()).unwrap_or(1).max(1) as i32;
                Some((id, ticks))
            })
            .collect();

        if !parsed.is_empty() {
            mt.subdivisions = parsed;
        }
    }

    if let Some(cts) = metro.get("clickTypes").and_then(|v| v.as_array()) {
        let parsed: Vec<(String, String)> = cts
            .iter()
            .filter_map(|c| {
                let id = c.get("id").and_then(|x| x.as_str())?.to_string();
                let lbl = c
                    .get("label")
                    .or_else(|| c.get("name"))
                    .and_then(|x| x.as_str())
                    .unwrap_or(&id)
                    .to_string();
                Some((id, lbl))
            })
            .collect();

        if !parsed.is_empty() {
            mt.click_types = parsed;
        }
    }

    // The engine sends beatPattern as a string ("HLLL", "HMLL", ...).
    if let Some(s) = metro.get("beatPattern").and_then(|v| v.as_str()) {
        let pat = beat_pattern_levels(s);

        if !pat.is_empty() {
            mt.beat_pattern = pat;
        }
    }
}

/// The engine's beat pattern letters ("HLML") as the UI's level names.
pub fn beat_pattern_levels(pattern: &str) -> Vec<String> {
    pattern
        .chars()
        .map(|c| match c.to_ascii_uppercase() {
            'H' | 'A' => "accent".to_string(),
            'M' => "medium".to_string(),
            'S' | '.' | '-' => "silent".to_string(),
            _ => "normal".to_string(),
        })
        .collect()
}

/// The UI's beat levels as the engine's letters.
pub fn beat_pattern_wire(levels: &[String]) -> String {
    levels
        .iter()
        .map(|level| match level.as_str() {
            "accent" => 'H',
            "medium" => 'M',
            "silent" => 'S',
            _ => 'L',
        })
        .collect()
}

pub(super) fn apply_riff_library_obj(lib: &serde_json::Map<String, Value>, out: &mut RiffLibraryState) {
    if let Some(p) = lib.get("path").and_then(|v| v.as_str()) {
        out.storage_path = p.to_string();
    }

    if let Some(arr) = lib.get("riffs").and_then(|v| v.as_array()) {
        out.riffs = arr
            .iter()
            .filter_map(|rv| {
                let id = rv.get("id").and_then(|x| x.as_str())?.to_string();
                let preferred_take_id = rv
                    .get("preferredTakeId")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let takes: Vec<RiffTake> = rv
                    .get("takes")
                    .and_then(|x| x.as_array())
                    .map(|ta| {
                        ta.iter()
                            .filter_map(|tv| {
                                let tid = tv.get("id").and_then(|x| x.as_str())?.to_string();
                                Some(RiffTake {
                                    id: tid,
                                    tempo_bpm: tv.get("tempoBpm").and_then(|x| x.as_f64()).unwrap_or(120.0),
                                    time_sig_num: tv.get("timeSigNum").and_then(|x| x.as_i64()).unwrap_or(4) as i32,
                                    time_sig_den: tv.get("timeSigDen").and_then(|x| x.as_i64()).unwrap_or(4) as i32,
                                    duration_sec: tv.get("durationSec").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                    preset_id: tv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                    preset_name: tv
                                        .get("presetName")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    trim_start_ratio: tv.get("trimStartRatio").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                    trim_end_ratio: tv.get("trimEndRatio").and_then(|x| x.as_f64()).unwrap_or(1.0),
                                    waveform_peaks: tv
                                        .get("waveformPeaks")
                                        .and_then(|x| x.as_array())
                                        .map(|a| a.iter().filter_map(|f| f.as_f64().map(|v| v as f32)).collect())
                                        .unwrap_or_default(),
                                    bars: tv.get("bars").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                    full_duration_sec: tv
                                        .get("fullDurationSec")
                                        .and_then(|x| x.as_f64())
                                        .unwrap_or(0.0),
                                    click_enabled: tv.get("metronomeClickEnabled").and_then(|x| x.as_bool()),
                                    beat_pattern: tv
                                        .get("beatPattern")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let primary_take = takes
                    .iter()
                    .find(|t| !preferred_take_id.is_empty() && t.id == preferred_take_id)
                    .or_else(|| takes.first());
                let take_id = primary_take
                    .map(|t| t.id.clone())
                    .or_else(|| {
                        rv.get("takeId")
                            .or_else(|| rv.get("latestTakeId"))
                            .and_then(|x| x.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_else(|| id.clone());
                let tempo_bpm = primary_take
                    .map(|t| t.tempo_bpm)
                    .unwrap_or_else(|| rv.get("tempoBpm").and_then(|x| x.as_f64()).unwrap_or(120.0));
                let time_sig_num = primary_take
                    .map(|t| t.time_sig_num)
                    .unwrap_or_else(|| rv.get("timeSigNum").and_then(|x| x.as_i64()).unwrap_or(4) as i32);
                let time_sig_den = primary_take
                    .map(|t| t.time_sig_den)
                    .unwrap_or_else(|| rv.get("timeSigDen").and_then(|x| x.as_i64()).unwrap_or(4) as i32);
                let duration_sec = primary_take
                    .map(|t| t.duration_sec)
                    .unwrap_or_else(|| rv.get("durationSec").and_then(|x| x.as_f64()).unwrap_or(0.0));
                let preset_id = primary_take
                    .map(|t| t.preset_id.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| rv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string());
                let waveform_peaks = primary_take
                    .map(|t| t.waveform_peaks.clone())
                    .filter(|w| !w.is_empty())
                    .unwrap_or_else(|| {
                        rv.get("waveformPeaks")
                            .and_then(|x| x.as_array())
                            .map(|a| a.iter().filter_map(|f| f.as_f64().map(|v| v as f32)).collect())
                            .unwrap_or_default()
                    });
                Some(RiffItem {
                    id,
                    take_id,
                    preferred_take_id,
                    takes,
                    title: rv
                        .get("title")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("app.untitledRiff"))
                        .to_string(),
                    favorite: rv.get("favorite").and_then(|x| x.as_bool()).unwrap_or(false),
                    used: rv.get("used").and_then(|x| x.as_bool()).unwrap_or(false),
                    song_title: rv
                        .get("usedSongTitle")
                        .or_else(|| rv.get("songTitle"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    notes: rv.get("notes").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    categories: rv
                        .get("categories")
                        .and_then(|x| x.as_array())
                        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
                    tags: rv
                        .get("tags")
                        .and_then(|x| x.as_array())
                        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
                    tempo_bpm,
                    time_sig_num,
                    time_sig_den,
                    preset_id,
                    duration_sec,
                    waveform_peaks,
                })
            })
            .collect();
    }
}

pub(super) fn apply_automation_obj(obj: &serde_json::Map<String, Value>, out: &mut AutomationState) {
    if let Some(kl) = obj.get("keyLearnSlotId").and_then(|v| v.as_str()) {
        out.key_learn_slot_id = kl.to_string();
    }

    if let Some(n) = obj.get("maxCustomSlots").and_then(|v| v.as_u64()) {
        out.max_custom_slots = n as usize;
    }

    if let Some(n) = obj.get("maxPresetSlots").and_then(|v| v.as_u64()) {
        out.max_preset_slots = n as usize;
    }

    if let Some(reg) = obj.get("registry").and_then(|v| v.as_array()) {
        out.registry = reg
            .iter()
            .filter_map(|rv| {
                let address = rv.get("address").and_then(|x| x.as_str())?.to_string();
                Some(AutomationRegistryItem {
                    label: rv.get("label").and_then(|x| x.as_str()).unwrap_or(&address).to_string(),
                    address,
                    unit: rv.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    min: rv.get("min").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    max: rv.get("max").and_then(|x| x.as_f64()).unwrap_or(1.0),
                    is_stepped: rv.get("isStepped").and_then(|x| x.as_bool()).unwrap_or(false),
                    is_trigger: rv.get("isTrigger").and_then(|x| x.as_bool()).unwrap_or(false),
                })
            })
            .collect();
    }

    if let Some(arr) = obj.get("slots").and_then(|v| v.as_array()) {
        out.slots = arr
            .iter()
            .filter_map(|sv| {
                let slot_id = sv
                    .get("slotId")
                    .or_else(|| sv.get("id"))
                    .and_then(|x| x.as_str())?
                    .to_string();
                let mut midi_ev = 0i32;
                let mut midi_ch = 0i32;
                let mut midi_cc = 0i32;
                let mut midi_mode = 0i32;
                let midi_desc = sv
                    .get("midiMap")
                    .and_then(|m| m.as_object())
                    .map(|m| {
                        midi_ch = m.get("channel").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        midi_cc = m.get("controller").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        midi_mode = m.get("mode").and_then(|x| x.as_i64()).unwrap_or(0) as i32;

                        let ev = match m.get("eventType") {
                            Some(Value::String(s)) => s.as_str(),
                            Some(Value::Number(n)) => {
                                midi_ev = n.as_i64().unwrap_or(0) as i32;

                                match midi_ev {
                                    1 => "PC",
                                    2 => "NoteOn",
                                    3 => "NoteOff",
                                    4 => "PB",
                                    _ => "CC",
                                }
                            }
                            _ => "CC",
                        };

                        let ch_disp = if midi_ch < 0 {
                            tr("common.any").to_string()
                        } else {
                            format!("{}", midi_ch + 1)
                        };
                        tr_args("app.ch", &[("chDisp", &ch_disp), ("value", &ev), ("midiCc", &midi_cc)])
                    })
                    .unwrap_or_default();
                let key_map_keys: Vec<String> = sv
                    .get("keyMap")
                    .and_then(|k| k.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|k| k.get("key").and_then(|x| x.as_str()))
                            .filter(|k| !k.is_empty())
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let key_desc = sv
                    .get("keyMap")
                    .and_then(|k| k.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|k| {
                                let raw = k.get("key").and_then(|x| x.as_str())?;

                                if raw.is_empty() {
                                    return None;
                                }

                                let disp = if raw == " " { "Space" } else { raw };
                                let mode = k.get("mode").and_then(|x| x.as_i64()).unwrap_or(0);

                                // KeyboardMap::Mode: 0 fires the slot, 1 sets a value.
                                Some(if mode == 0 {
                                    format!("{disp}(trig)")
                                } else {
                                    let v = k.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0);
                                    format!("{disp}(={v:.2})")
                                })
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                Some(AutomationSlot {
                    slot_id,
                    label: sv
                        .get("label")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.slot"))
                        .to_string(),
                    address: sv.get("address").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    preset_id: sv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    node_selector: sv
                        .get("nodeSelector")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    is_default: sv.get("isDefault").and_then(|x| x.as_bool()).unwrap_or(false),
                    midi_desc,
                    midi_event_type: midi_ev,
                    midi_channel: midi_ch,
                    midi_controller: midi_cc,
                    midi_mode,
                    midi_map: sv.get("midiMap").cloned().unwrap_or_default(),
                    key_desc,
                    key_map_keys,
                    value: sv.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0),
                })
            })
            .collect();
    }
}

pub(super) fn apply_preset_archive_session(v: &Value, state: &mut ClientState) {
    let active = v.get("active").and_then(|x| x.as_bool()).unwrap_or(false);

    if !active {
        state.ext.preset_archive_session = PresetArchiveSessionState::default();
        return;
    }

    state.ext.preset_archive_session = PresetArchiveSessionState {
        active: true,
        archive_name: v
            .get("archiveName")
            .and_then(|x| x.as_str())
            .unwrap_or(tr("app.archiveSession"))
            .to_string(),
        archive_key: v.get("archiveKey").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        preset_count: v.get("presetCount").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
    };
}
