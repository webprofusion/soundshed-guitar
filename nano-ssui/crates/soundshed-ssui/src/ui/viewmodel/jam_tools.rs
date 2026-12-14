//! ViewModel structs & builders for Jam (Backing Tracks, Scale Guide, Riffs, Practice Tool) and Global Tools (Tuner, Metronome, MIDI, Looper).

use super::SimpleItemVm;
use crate::app_state::AppState;
use crate::model_ext::{
    INTONATION_MAX_FRET, format_intonation_cents, fret_reading, string_advice_for,
};
use crate::ui::generated::tokens as tok;
use std::collections::HashSet;

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const NOTE_ENHARMONIC: [&str; 12] = [
    "C", "C#/Db", "D", "D#/Eb", "E", "F", "F#/Gb", "G", "G#/Ab", "A", "A#/Bb", "B",
];

#[derive(Clone, Debug, Default)]
pub struct JamVm {
    pub activeSection: i64,
    pub tracksStatus: String,
    pub tracks: Vec<SimpleItemVm>,
    pub sgMode: String,
    pub sgKey: String,
    pub sgScaleName: String,
    pub sgProgLabel: String,
    pub sgChordLabel: String,
    pub sgTuningLabel: String,
    pub sgCapoText: String,
    pub sgLeftHanded: bool,
    pub sgListenWholeNeck: bool,
    pub sgArpStyleIndex: i64,
    pub sgDotsIndex: i64,
    pub sgPositionLabel: String,
    pub sgDotsMode: String,
    pub sgPlaying: bool,
    pub sgListening: bool,
    pub sgVolumeNorm: f64,
    pub sgRootBadge: String,
    pub sgKindLabel: String,
    pub sgTonesText: String,
    pub sgReferenceText: String,
    pub sgHeardText: String,
    pub sgHasChordBox: bool,
    pub riffFilter: i64,
    pub riffs: Vec<SimpleItemVm>,
    pub practiceProjectLabel: String,
    pub practiceHasFile: bool,
    pub practiceTrackName: String,
    pub practicePlaying: bool,
    pub practiceTimeText: String,
    pub practiceSpeedText: String,
    pub practiceSpeedNorm: f64,
    pub practicePitchText: String,
    pub practiceTab: i64,
    pub practiceStemsStatus: String,
    pub practiceSmartMetroOn: bool,
    pub practiceSmartMetroText: String,
    pub practiceStems: Vec<StemVm>,
    pub practiceLoops: Vec<SimpleItemVm>,
    pub practiceLinks: Vec<SimpleItemVm>,
}

#[derive(Clone, Debug, Default)]
pub struct StemVm {
    pub key: String,
    pub name: String,
    pub gainNorm: f64,
    pub gainText: String,
    pub muted: bool,
    pub solo: bool,
}


#[derive(Clone, Debug, Default)]
pub struct TunerVm {
    pub detected: bool,
    pub inTune: bool,
    pub intonationMode: bool,
    pub liveMode: bool,
    pub showHz: bool,
    pub refHzText: String,
    pub readout: String,
    pub prevLabel: String,
    pub mainLabel: String,
    pub octaveLabel: String,
    pub nextLabel: String,
    pub flatArrow: bool,
    pub sharpArrow: bool,
    pub intonationHint: String,
    pub intonationActionLabel: String,
    pub intonationHasString: bool,
    pub intonationFrets: Vec<SimpleItemVm>,
    pub intonationAdvice: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct MetronomeVm {
    pub enabled: bool,
    pub editingBpm: bool,
    pub bpm: f64,
    pub bpmText: String,
    pub timeSigText: String,
    pub groupingText: String,
    pub soundLabel: String,
    pub subdivLabel: String,
    pub volumeNorm: f64,
    pub volumeText: String,
    pub panNorm: f64,
    pub panText: String,
    pub beats: Vec<BeatCellVm>,
}

#[derive(Clone, Debug, Default)]
pub struct BeatCellVm {
    pub idx: i64,
    pub label: String,
    pub level: String,
    pub dotSize: f64,
    pub active: bool,
    pub groupStart: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiVm {
    pub activeTab: i64,
    pub pcChannelLabel: String,
    pub bankSelectEnabled: bool,
    pub slots: Vec<SimpleItemVm>,
    pub keyBindings: Vec<SimpleItemVm>,
    pub logLines: Vec<String>,
    pub learnTargetLabel: String,
    pub learnX: f64,
    pub learnY: f64,
}

#[derive(Clone, Debug, Default)]
pub struct LooperVm {
    pub stateLabel: String,
    pub recording: bool,
    pub playing: bool,
    pub overdubbing: bool,
    pub layersOpen: bool,
    pub optionsOpen: bool,
    pub projectsOpen: bool,
    pub startModeLabel: String,
    pub lengthModeLabel: String,
    pub afterRecLabel: String,
    pub clickWhileRec: bool,
    pub barProgressText: String,
    pub projects: Vec<SimpleItemVm>,
    pub layers: Vec<LooperLayerVm>,
}

#[derive(Clone, Debug, Default)]
pub struct LooperLayerVm {
    pub id: String,
    pub name: String,
    pub volumeNorm: f64,
    pub muted: bool,
    pub reversed: bool,
    pub reamp: bool,
}


pub(super) fn build_jam_vm(s: &AppState) -> JamVm {
    let sg = &s.client.ext.scale_guide;
    let pt = &s.client.ext.practice;
    let heard = &s.client.ext.tuner;

    let tracks = s
        .client
        .ext
        .backing_tracks
        .iter()
        .take(30)
        .map(|bt| SimpleItemVm {
            id: bt.video_id.clone(),
            name: bt.title.clone(),
            detail: bt.channel.clone(),
            active: false,
            badge: String::new(),
        })
        .collect();

    let riffs = s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .take(50)
        .map(|r| SimpleItemVm {
            id: r.id.clone(),
            name: r.title.clone(),
            detail: format!("{:.1}s", r.duration_sec),
            active: s.client.ext.riffs.playing_take_id == r.take_id && !r.take_id.is_empty(),
            badge: if r.favorite { "★".into() } else { String::new() },
        })
        .collect();

    let stems = pt
        .stems
        .iter()
        .map(|st| StemVm {
            key: st.name.to_lowercase(),
            name: st.name.clone(),
            gainNorm: (st.gain / 2.0).clamp(0.0, 1.0),
            gainText: format!("{:.0}%", st.gain * 100.0),
            muted: st.muted,
            solo: st.solo,
        })
        .collect();

    let loops = pt
        .saved_loops
        .iter()
        .enumerate()
        .map(|(i, lp)| SimpleItemVm {
            id: i.to_string(),
            name: lp.name.clone(),
            detail: format!("{:.1}s – {:.1}s", lp.start_sec, lp.end_sec),
            active: pt.active_loop_idx == Some(i) && pt.looping,
            badge: String::new(),
        })
        .collect();

    let fmt_t = |sec: f64| {
        let total = sec.max(0.0) as u64;
        format!("{}:{:02}", total / 60, total % 60)
    };

    let scale_mode = sg.mode == "scale";
    let shown_name = if !sg.summary_name.is_empty() {
        sg.summary_name.clone()
    } else if scale_mode {
        sg.scale.clone()
    } else {
        sg.chord.clone()
    };

    let sg_scale_label = sg
        .scales
        .iter()
        .find(|(id, _)| *id == sg.scale)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| shown_name.clone());
    let sg_prog_label = sg
        .progressions
        .iter()
        .find(|(id, _)| *id == sg.progression)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| "None".into());
    let sg_chord_label = sg
        .chords
        .iter()
        .find(|(id, _)| *id == sg.chord)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| "Major".into());
    let sg_tuning_label = sg
        .tunings
        .iter()
        .find(|(id, _)| *id == sg.tuning)
        .map(|(_, l)| format!("{l} ▾"))
        .unwrap_or_else(|| "E Standard ▾".into());
    let sg_arp_idx = match sg.arpeggio_style.as_str() {
        "two" => 1,
        "box" => 2,
        _ => 0,
    };
    let sg_dots_idx = match sg.dots_mode.as_str() {
        "intervals" => 1,
        "degrees" => 2,
        _ => 0,
    };
    let links: Vec<SimpleItemVm> = pt
        .links
        .iter()
        .enumerate()
        .map(|(i, (t, u))| SimpleItemVm {
            id: i.to_string(),
            name: if t.is_empty() { u.clone() } else { t.clone() },
            detail: u.clone(),
            active: false,
            badge: String::new(),
        })
        .collect();

    JamVm {
        activeSection: s.jam_section as i64,
        tracksStatus: if s.client.ext.backing_loading {
            "Searching backing tracks…".into()
        } else {
            format!("{} tracks", s.client.ext.backing_tracks.len())
        },
        tracks,
        sgMode: sg.mode.clone(),
        sgKey: sg.key.clone(),
        sgScaleName: sg_scale_label,
        sgProgLabel: sg_prog_label,
        sgChordLabel: sg_chord_label,
        sgTuningLabel: sg_tuning_label,
        sgCapoText: if sg.capo == 0 { "None".into() } else { format!("Fret {}", sg.capo) },
        sgLeftHanded: sg.left_handed,
        sgListenWholeNeck: s.sg_listen_whole_neck,
        sgArpStyleIndex: sg_arp_idx,
        sgDotsIndex: sg_dots_idx,
        sgPositionLabel: if sg.position == 0 {
            "All".into()
        } else {
            format!("Pos {}", sg.position)
        },
        sgDotsMode: sg.dots_mode.clone(),
        sgPlaying: sg.playing,
        sgListening: sg.listen_enabled,
        sgVolumeNorm: sg.play_volume.clamp(0.0, 1.0),
        sgRootBadge: sg.scale_notes.first().cloned().unwrap_or_else(|| sg.key.clone()),
        sgKindLabel: if sg.mode == "arpeggio" {
            "Arpeggio".into()
        } else if sg.mode == "chord" {
            "Chord".into()
        } else {
            "Scale".into()
        },
        sgTonesText: sg.scale_notes.join("  "),
        sgReferenceText: if !sg.summary_text.is_empty() {
            sg.summary_text.clone()
        } else {
            "Tap any fretboard note to audition. Choose a position to isolate one box.".into()
        },
        sgHeardText: if !sg.heard_chord.is_empty() {
            format!("Chord: {}", sg.heard_chord)
        } else if heard.detected {
            format!("Note: {}{}", heard.note_name, heard.octave)
        } else {
            "Play guitar to detect".into()
        },
        sgHasChordBox: !sg.current_chord_frets.is_empty(),
        riffFilter: s.jam_riff_filter as i64,
        riffs,
        practiceProjectLabel: if pt.title.is_empty() { "Saved Projects".into() } else { pt.title.clone() },
        practiceHasFile: !pt.file_path.is_empty(),
        practiceTrackName: if pt.title.is_empty() {
            "No track loaded".into()
        } else {
            pt.title.clone()
        },
        practicePlaying: pt.transport == "playing",
        practiceTimeText: format!("{} / {}", fmt_t(pt.position_sec), fmt_t(pt.duration_sec)),
        practiceSpeedText: format!("{:.0}%", pt.speed * 100.0),
        practiceSpeedNorm: ((pt.speed - 0.5) / 1.0).clamp(0.0, 1.0),
        practicePitchText: format!("{:+} st", pt.pitch_st),
        practiceTab: s.jam_practice_tab as i64,
        practiceStemsStatus: if pt.stems_status.is_empty() || pt.stems_status == "idle" {
            "Ready to separate 6 stems (Guitar, Drums, Bass, Vocals, Piano, Other)".into()
        } else {
            format!("Stems: {} ({:.0}%)", pt.stems_status, pt.stems_progress * 100.0)
        },
        practiceSmartMetroOn: pt.smart_metro.enabled,
        practiceSmartMetroText: if pt.smart_metro.valid {
            format!(
                "{:.1} BPM ({}/{})",
                pt.smart_metro.effective_bpm, pt.smart_metro.time_sig_num, pt.smart_metro.time_sig_den
            )
        } else {
            "Load track to detect beat grid".into()
        },
        practiceStems: stems,
        practiceLoops: loops,
        practiceLinks: links,
    }
}


pub(super) fn build_tuner_vm(s: &AppState, locale: &str) -> TunerVm {
    let t = &s.client.ext.tuner;
    let fret_readout = if t.intonation_mode && t.detected {
        t.intonation
            .current_string()
            .and_then(|st| fret_reading(st.open_frequency, t.frequency))
    } else {
        None
    };
    let active_cents = fret_readout.as_ref().map(|fr| fr.cents).unwrap_or(t.cent_offset);
    let in_tune = t.detected && active_cents.abs() <= 3.0;

    let (prev_label, main_label, octave_label, next_label) = if let Some(fr) = &fret_readout {
        (
            if fr.fret > 0 { format!("{}", fr.fret - 1) } else { String::new() },
            if fr.fret == 0 { "Open".into() } else { format!("{}", fr.fret) },
            "FRET".into(),
            if fr.fret < INTONATION_MAX_FRET { format!("{}", fr.fret + 1) } else { String::new() },
        )
    } else {
        let primary = t.note_name.split('/').next().unwrap_or(t.note_name.as_str()).trim();
        let idx = NOTE_NAMES.iter().position(|&n| n.eq_ignore_ascii_case(primary));
        (
            idx.map(|i| NOTE_ENHARMONIC[(i + 11) % 12]).unwrap_or("").into(),
            if t.detected { t.note_name.clone() } else { "--".into() },
            if t.detected { format!("{}", t.octave) } else { String::new() },
            idx.map(|i| NOTE_ENHARMONIC[(i + 1) % 12]).unwrap_or("").into(),
        )
    };

    let readout = if !t.detected {
        "Play a string…".into()
    } else if fret_readout.is_some() {
        format_intonation_cents(active_cents)
    } else if t.show_hz {
        format!("{:.1} Hz", t.frequency)
    } else {
        format!("{:+.1} cents", t.cent_offset)
    };

    let cur_str = t.intonation.current_string();
    let cand = t.intonation.candidate();
    let hint = if cur_str.is_none() {
        if let Some((cname, _, cc)) = &cand {
            format!("Heard {cname} ({}). Set it as the open string.", format_intonation_cents(*cc))
        } else {
            "Tune an open string, pick gently and let it ring, then set it as the reference.".into()
        }
    } else {
        format!(
            "Play the {} string at the 12th fret to check intonation.",
            cur_str.map(|x| x.name.as_str()).unwrap_or("")
        )
    };

    let int_frets: Vec<SimpleItemVm> = cur_str
        .map(|cs| {
            cs.frets
                .iter()
                .map(|fr| SimpleItemVm {
                    id: fr.fret.to_string(),
                    name: format!("Fret {}", fr.fret),
                    detail: format_intonation_cents(fr.cents),
                    active: true,
                    badge: fr.quality.label_for(locale).to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let int_advice = cur_str
        .map(|cs| string_advice_for(locale, &cs.frets))
        .unwrap_or_default();

    TunerVm {
        detected: t.detected,
        inTune: in_tune,
        intonationMode: t.intonation_mode,
        liveMode: t.live_mode,
        showHz: t.show_hz,
        refHzText: format!("A4 = {:.1} Hz", t.reference_hz),
        readout,
        prevLabel: prev_label,
        mainLabel: main_label,
        octaveLabel: octave_label,
        nextLabel: next_label,
        flatArrow: t.detected && active_cents < -3.0,
        sharpArrow: t.detected && active_cents > 3.0,
        intonationHint: hint,
        intonationActionLabel: cand
            .as_ref()
            .map(|(n, _, _)| format!("Set {n} as open string"))
            .unwrap_or_else(|| "Set open string".into()),
        intonationHasString: cur_str.is_some(),
        intonationFrets: int_frets,
        intonationAdvice: int_advice,
    }
}

pub(super) fn build_metronome_vm(s: &AppState) -> MetronomeVm {
    let m = &s.client.ext.metronome;
    let mut group_heads = HashSet::new();
    if !m.grouping.is_empty() {
        let mut acc = 0usize;
        for part in m.grouping.split('+') {
            if let Ok(n) = part.trim().parse::<usize>() {
                if acc > 0 {
                    group_heads.insert(acc);
                }
                acc += n;
            }
        }
    }
    let beats = m
        .beat_pattern
        .iter()
        .enumerate()
        .map(|(i, lvl)| {
            let code = match lvl.as_str() {
                "accent" | "H" => "H",
                "medium" | "M" => "M",
                "silent" | "S" => "S",
                _ => "L",
            };
            let dot_sz = match code {
                "H" => tok::BEAT_DOT_H as f64,
                "M" => tok::BEAT_DOT_M as f64,
                "S" => tok::BEAT_DOT_S as f64,
                _ => tok::BEAT_DOT_L as f64,
            };
            BeatCellVm {
                idx: i as i64,
                label: format!("{}", i + 1),
                level: code.to_string(),
                dotSize: dot_sz,
                active: m.current_beat == i as i32 && s.client.metronome_enabled,
                groupStart: group_heads.contains(&i),
            }
        })
        .collect();

    let vol_norm = ((m.volume_db + 36.0) / 36.0).clamp(0.0, 1.0);
    let sound_label = m
        .click_types
        .iter()
        .find(|(k, _)| *k == m.click_type)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| m.click_type.clone());
    MetronomeVm {
        enabled: s.client.metronome_enabled,
        editingBpm: s.metronome_bpm_editing,
        bpm: m.bpm,
        bpmText: format!("{:.1}", m.bpm),
        timeSigText: format!("{}/{}", m.time_sig_num, m.time_sig_den),
        groupingText: m.grouping.clone(),
        soundLabel: sound_label,
        subdivLabel: m.subdivision.clone(),
        volumeNorm: vol_norm,
        volumeText: format!("{:.1} dB", m.volume_db),
        panNorm: ((m.pan + 1.0) * 0.5).clamp(0.0, 1.0),
        panText: if m.pan.abs() < 0.05 { "C".into() } else { format!("{:+.0}", m.pan * 100.0) },
        beats,
    }
}

pub(super) fn build_midi_vm(s: &AppState) -> MidiVm {
    let auto = &s.client.ext.automation;
    let slots: Vec<SimpleItemVm> = auto
        .slots
        .iter()
        .map(|sl| SimpleItemVm {
            id: sl.slot_id.clone(),
            name: sl.label.clone(),
            detail: if !sl.midi_desc.is_empty() {
                sl.midi_desc.clone()
            } else {
                sl.address.clone()
            },
            active: auto.midi_learn_slot_id == sl.slot_id,
            badge: sl.midi_desc.clone(),
        })
        .collect();
    let key_bindings: Vec<SimpleItemVm> = auto
        .slots
        .iter()
        .filter(|sl| !sl.key_desc.is_empty() || auto.key_learn_slot_id == sl.slot_id)
        .map(|sl| SimpleItemVm {
            id: sl.slot_id.clone(),
            name: sl.label.clone(),
            detail: if sl.key_desc.is_empty() { "Press key…".into() } else { sl.key_desc.clone() },
            active: auto.key_learn_slot_id == sl.slot_id,
            badge: sl.key_desc.clone(),
        })
        .collect();

    let (lbl, lx, ly) = s
        .midi_learn_menu
        .as_ref()
        .map(|(_, l, x, y)| (l.clone(), *x as f64, *y as f64))
        .unwrap_or_default();
    let pc_ch = s
        .client
        .ext
        .app_settings
        .get("midi.programChangeChannel")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let pc_label = match pc_ch {
        -1 => "Off".into(),
        0 => "Omni".into(),
        c => format!("Ch {c}"),
    };

    MidiVm {
        activeTab: s.midi_modal_tab as i64,
        pcChannelLabel: pc_label,
        bankSelectEnabled: s.client.ext.setting_bool("midi.bankSelectEnabled", true),
        slots,
        keyBindings: key_bindings,
        logLines: auto
            .midi_log
            .iter()
            .rev()
            .take(24)
            .map(|e| format!("{}  {} ch{}  d1={} d2={}", e.timestamp, e.midi_type, e.channel, e.data1, e.data2))
            .collect(),
        learnTargetLabel: lbl,
        learnX: lx,
        learnY: ly,
    }
}

pub(super) fn build_looper_vm(s: &AppState) -> LooperVm {
    let lp = &s.client.ext.looper;
    let layers = lp
        .layers
        .iter()
        .map(|ly| LooperLayerVm {
            id: ly.id.clone(),
            name: if ly.title.is_empty() { format!("Layer {}", ly.id) } else { ly.title.clone() },
            volumeNorm: ly.level.clamp(0.0, 1.5) / 1.5,
            muted: ly.muted,
            reversed: false,
            reamp: ly.is_reamped,
        })
        .collect();
    let projects: Vec<SimpleItemVm> = lp
        .projects
        .iter()
        .map(|pr| SimpleItemVm {
            id: pr.id.clone(),
            name: pr.title.clone(),
            detail: format!("{} layers", pr.layer_count),
            active: lp.project_id == pr.id,
            badge: String::new(),
        })
        .collect();

    LooperVm {
        stateLabel: lp.state.to_uppercase(),
        recording: lp.state == "recording",
        playing: lp.state == "playing" || lp.state == "overdubbing",
        overdubbing: lp.state == "overdubbing",
        layersOpen: s.looper_layers_open,
        optionsOpen: s.looper_options_open,
        projectsOpen: s.looper_projects_open,
        startModeLabel: if lp.start_mode == "armed" { "Armed".into() } else { "Press".into() },
        lengthModeLabel: if lp.length_mode == "bars" { "Bars".into() } else { "Free".into() },
        afterRecLabel: if lp.after_record == "overdub" { "Overdub".into() } else { "Play".into() },
        clickWhileRec: lp.click_while_recording,
        barProgressText: format!("Bar {} / {}", (lp.bar_index + 1).max(1), lp.bars.max(1)),
        projects,
        layers,
    }
}