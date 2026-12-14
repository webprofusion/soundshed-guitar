#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

// ── Additional Canonical Effect GUIDs (core/src/dsp/EffectGuids.h) ─────────────
pub const GUID_AMP_NAM_BLEND: &str = "8a22c0f8-413b-42c1-b9ba-d543cf011d9e";
pub const GUID_PICKUP_MATCH: &str = "df1f4ed4-5d84-4a21-9474-ad6ab014fca5";
pub const GUID_EQ_PITCH_TRACKING: &str = "b8b9922c-72d0-4a5b-a387-4ebd13789e37";
pub const GUID_DYNAMICS_GATE: &str = "e8388de1-d262-4123-a123-8dbc56f657bc";
pub const GUID_MULTIBAND_GATE: &str = "51e2f89c-c174-4c1b-aa40-2e5a08dc745c";
pub const GUID_MULTIBAND_COMP: &str = "2bdf5236-8d4a-485c-9302-3a0479c3614d";
pub const GUID_MULTIBAND_DIST: &str = "86222aa0-53a4-4768-a05a-c68ef29a2bf4";
pub const GUID_INPUT_ANALYZER: &str = "2ea17ea3-8f2a-4eea-8e14-babf0d8be5a6";
pub const GUID_SPATIAL_3D: &str = "a3196960-a89b-4388-829e-cbf8d8dd91c3";
pub const GUID_PITCH_SHIFT: &str = "0c15f065-8335-4932-9d2f-366d436ec30a";
pub const GUID_HARMONIZER: &str = "dc741ddb-1224-46a9-8256-39977d8953cb";
pub const GUID_PLUGIN_HOST: &str = "7ebf3f9a-bf7d-4f1c-b11c-73a4b3c27546";
pub const GUID_WASM_HOST: &str = "b96693c3-b1f4-44f8-99b4-016620f89d95";

// ── Host Environment & Standalone Audio Device State ───────────────────────────
#[derive(Clone, Debug, Default)]
pub struct EnvironmentState {
    pub standalone: bool,
    pub audio_device_settings: bool,
    pub native_editor: bool,
    pub native_editor_only: bool,
    pub rune_native_editor: bool,
    pub version: String,
    pub os: String,
    pub cpu: String,
}

#[derive(Clone, Debug, Default)]
pub struct AudioChannelOption {
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiInputOption {
    pub identifier: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiOutputOption {
    pub identifier: String,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct AudioDeviceState {
    pub known: bool,
    pub device_types: Vec<String>,
    pub device_type: String,
    pub separate_io: bool,
    pub input_devices: Vec<String>,
    pub output_devices: Vec<String>,
    pub input_device: String,
    pub output_device: String,
    pub device_open: bool,
    pub input_channels: Vec<AudioChannelOption>,
    pub output_channels: Vec<AudioChannelOption>,
    pub sample_rates: Vec<f64>,
    pub buffer_sizes: Vec<i32>,
    pub sample_rate: f64,
    pub buffer_size: i32,
    pub input_latency: i32,
    pub output_latency: i32,
    pub has_control_panel: bool,
    pub can_mute_input: bool,
    pub input_muted: bool,
    pub feedback_risk: bool,
    pub input_permission: String,
    pub midi_inputs: Vec<MidiInputOption>,
    pub midi_outputs: Vec<MidiOutputOption>,
    pub midi_output: String,
    pub show_midi_output: bool,
    pub input_level_db: f64,
    pub xruns: i32,
    pub sample_rate_hint: String,
    pub buffer_size_hint: String,
}

#[derive(Clone, Debug, Default)]
pub struct MultibandBandState {
    pub low_hz: f64,
    pub high_hz: f64,
    pub gr_db: f64,
    pub level_db: f64,
    pub threshold_db: Option<f64>,
}

// ── Preset Folders, Ratings, Recents ───────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct PresetFolder {
    pub id: String,
    pub name: String,
    pub parent_id: String,
    pub preset_ids: Vec<String>,
    pub children: Vec<PresetFolder>,
}

impl PresetFolder {
    pub fn total_preset_count(&self) -> usize {
        self.preset_ids.len() + self.children.iter().map(|c| c.total_preset_count()).sum::<usize>()
    }

    pub fn collect_all_preset_ids(&self, out: &mut HashSet<String>) {
        for p in &self.preset_ids {
            out.insert(p.clone());
        }
        for c in &self.children {
            c.collect_all_preset_ids(out);
        }
    }
}

// ── Multi-Rig Mixer ────────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct MixerSlotState {
    pub preset_id: String,
    pub mix: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub input_source: String, // "all" | "left" | "right"
}

#[derive(Clone, Debug)]
pub struct MultiRigMixerState {
    pub active_preset_ids: Vec<String>,
    pub slots: HashMap<String, MixerSlotState>,
    pub mix_gain_db: f64,
    pub composite_presets: Vec<(String, String)>, // (id, name)
}

impl Default for MultiRigMixerState {
    fn default() -> Self {
        Self {
            active_preset_ids: Vec::new(),
            slots: HashMap::new(),
            mix_gain_db: 0.0,
            composite_presets: Vec::new(),
        }
    }
}

// ── Tuner & Intonation (1:1 port of core/ui/ts/tunerIntonation.ts) ─────────────
pub const INTONATION_MAX_FRET: i32 = 24;
pub const INTONATION_ATTACK_READINGS: usize = 4;
pub const INTONATION_SETTLE_READINGS: usize = 6;
pub const INTONATION_SETTLE_WINDOW: usize = 16;
pub const INTONATION_SPREAD_CENTS: f64 = 4.0;
pub const INTONATION_STEADY_SHARE: f64 = 0.75;
pub const INTONATION_NEW_PLUCK_DB: f64 = 6.0;
pub const INTONATION_NEW_NOTE_SEMITONES: f64 = 0.5;
pub const INTONATION_NUT_FRETS: i32 = 3;
pub const INTONATION_SADDLE_FRETS: i32 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntonationQuality {
    Excellent,
    Good,
    Fair,
    Poor,
}

impl IntonationQuality {
    pub fn from_cents(cents: f64) -> Self {
        let off = cents.abs();
        if off <= 2.0 {
            Self::Excellent
        } else if off <= 5.0 {
            Self::Good
        } else if off <= 10.0 {
            Self::Fair
        } else {
            Self::Poor
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Excellent => "Excellent",
            Self::Good => "Good",
            Self::Fair => "Fair",
            Self::Poor => "Poor",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FretReading {
    pub fret: i32,
    pub cents: f64,
    pub target_frequency: f64,
}

pub fn fret_reading(open_frequency: f64, frequency: f64) -> Option<FretReading> {
    if !(open_frequency > 0.0) || !(frequency > 0.0) {
        return None;
    }
    let semitones = 12.0 * (frequency / open_frequency).log2();
    let fret = semitones.round() as i32;
    if !(0..=INTONATION_MAX_FRET).contains(&fret) {
        return None;
    }
    let cents = (semitones - fret as f64) * 100.0;
    Some(FretReading {
        fret,
        cents: if cents == 0.0 { 0.0 } else { cents },
        target_frequency: open_frequency * 2.0_f64.powf(fret as f64 / 12.0),
    })
}

pub fn nearest_note_name(frequency: f64, reference_hz: f64) -> (String, f64) {
    const SHARP_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    if !(frequency > 0.0) || !(reference_hz > 0.0) {
        return ("-".to_string(), 0.0);
    }
    let midi_float = 69.0 + 12.0 * (frequency / reference_hz).log2();
    let midi = midi_float.round() as i32;
    let octave = midi.div_euclid(12) - 1;
    let idx = midi.rem_euclid(12) as usize;
    (format!("{}{octave}", SHARP_NAMES[idx]), (midi_float - midi as f64) * 100.0)
}

pub fn format_intonation_cents(cents: f64) -> String {
    let rounded = (cents * 10.0).round() / 10.0;
    let sign = if rounded > 0.0 {
        "+"
    } else if rounded < 0.0 {
        "−"
    } else {
        "±"
    };
    format!("{sign}{:.1}¢", rounded.abs())
}

const SADDLE_SHARP: &str = "Move this string's saddle further from the fretboard (lengthens the string).";
const SADDLE_FLAT: &str = "Move this string's saddle closer to the fretboard (shortens the string).";
const NUT_HIGH: &str =
    "The nut slot may be cut too high: fretting near the nut stretches the string sharp. Fret lightly to rule out finger pressure.";

pub fn intonation_advice(fret: i32, cents: f64) -> &'static str {
    let q = IntonationQuality::from_cents(cents);
    if matches!(q, IntonationQuality::Excellent | IntonationQuality::Good) {
        return "";
    }
    let sharp = cents > 0.0;
    if fret == 0 {
        return "The open string has drifted: retune it and set it again.";
    }
    if fret <= INTONATION_NUT_FRETS {
        return if sharp {
            NUT_HIGH
        } else {
            "Flat this close to the nut: check the open string is still in tune."
        };
    }
    if fret < INTONATION_SADDLE_FRETS {
        return if sharp {
            "Sharp: fret lightly, then check the 12th fret to see whether the saddle needs moving."
        } else {
            "Flat: check the 12th fret to see whether the saddle needs moving."
        };
    }
    if sharp { SADDLE_SHARP } else { SADDLE_FLAT }
}

pub fn string_advice(frets: &[IntonationFret]) -> Vec<String> {
    let mut out = Vec::new();
    let saddle = frets
        .iter()
        .filter(|f| f.fret >= INTONATION_SADDLE_FRETS)
        .min_by_key(|f| (f.fret - 12).abs());
    if let Some(s) = saddle {
        let q = IntonationQuality::from_cents(s.cents);
        if !matches!(q, IntonationQuality::Excellent | IntonationQuality::Good) {
            out.push(if s.cents > 0.0 { SADDLE_SHARP } else { SADDLE_FLAT }.to_string());
        } else {
            out.push(format!(
                "Saddle is right: fret {} is within {}¢.",
                s.fret,
                s.cents.abs().ceil() as i32
            ));
        }
    }
    let low: Vec<&IntonationFret> = frets
        .iter()
        .filter(|f| f.fret >= 1 && f.fret <= INTONATION_NUT_FRETS)
        .collect();
    if !low.is_empty() {
        let low_cents = low.iter().map(|f| f.cents).sum::<f64>() / low.len() as f64;
        let high_cents = saddle.map(|s| s.cents).unwrap_or(0.0);
        if low_cents > 5.0 && (low_cents - high_cents) > 4.0 {
            out.push(NUT_HIGH.to_string());
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct NoteSettler {
    seen: usize,
    last_semitones: Option<f64>,
    last_level_db: Option<f64>,
    window: Vec<f64>,
}

impl NoteSettler {
    pub fn reset(&mut self) {
        self.seen = 0;
        self.last_semitones = None;
        self.last_level_db = None;
        self.window.clear();
    }

    pub fn push(&mut self, detected: bool, frequency: f64, level_db: Option<f64>) -> Option<f64> {
        if !detected || !(frequency > 0.0) {
            self.reset();
            return None;
        }
        let semitones = 12.0 * (frequency / 440.0).log2();
        let jumped = self
            .last_semitones
            .is_some_and(|prev| (semitones - prev).abs() > INTONATION_NEW_NOTE_SEMITONES);
        let plucked = match (level_db, self.last_level_db) {
            (Some(cur), Some(prev)) => (cur - prev) >= INTONATION_NEW_PLUCK_DB,
            _ => false,
        };
        if jumped || plucked {
            self.reset();
        }
        self.last_semitones = Some(semitones);
        self.last_level_db = level_db;

        self.seen += 1;
        if self.seen <= INTONATION_ATTACK_READINGS {
            return None;
        }
        self.window.push(semitones);
        if self.window.len() > INTONATION_SETTLE_WINDOW {
            self.window.remove(0);
        }
        if self.window.len() < INTONATION_SETTLE_READINGS {
            return None;
        }
        let mut sorted = self.window.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mid = sorted.len() / 2;
        let centre = if sorted.len() % 2 == 1 {
            sorted[mid]
        } else {
            (sorted[mid - 1] + sorted[mid]) * 0.5
        };
        let steady: Vec<f64> = self
            .window
            .iter()
            .copied()
            .filter(|s| (s - centre).abs() * 100.0 < INTONATION_SPREAD_CENTS)
            .collect();
        let need = (self.window.len() as f64 * INTONATION_STEADY_SHARE).ceil() as usize;
        if steady.len() < need {
            return None;
        }
        let mean = steady.iter().sum::<f64>() / steady.len() as f64;
        Some(440.0 * 2.0_f64.powf(mean / 12.0))
    }
}

#[derive(Clone, Debug)]
pub struct IntonationFret {
    pub fret: i32,
    pub cents: f64,
    pub quality: IntonationQuality,
}

#[derive(Clone, Debug)]
pub struct IntonationString {
    pub name: String,
    pub open_frequency: f64,
    pub frets: Vec<IntonationFret>,
}

#[derive(Clone, Debug)]
pub struct IntonationMeasurement {
    pub fret: i32,
    pub cents: f64,
    pub quality: IntonationQuality,
    pub frequency: f64,
    pub target_frequency: f64,
}

#[derive(Clone, Debug)]
pub struct IntonationTest {
    pub settler: NoteSettler,
    pub strings: Vec<IntonationString>,
    pub current_index: Option<usize>,
    pub last_steady_hz: Option<f64>,
    pub measurement: Option<IntonationMeasurement>,
    pub off_string: bool,
    pub reference_hz: f64,
}

impl Default for IntonationTest {
    fn default() -> Self {
        Self {
            settler: NoteSettler::default(),
            strings: Vec::new(),
            current_index: None,
            last_steady_hz: None,
            measurement: None,
            off_string: false,
            reference_hz: 440.0,
        }
    }
}

impl IntonationTest {
    pub fn current_string(&self) -> Option<&IntonationString> {
        self.current_index.and_then(|i| self.strings.get(i))
    }

    pub fn candidate(&self) -> Option<(String, f64, f64)> {
        let hz = self.last_steady_hz?;
        let (name, cents) = nearest_note_name(hz, self.reference_hz);
        Some((name, hz, cents))
    }

    pub fn push(&mut self, detected: bool, frequency: f64, level_db: Option<f64>) {
        let Some(steady_hz) = self.settler.push(detected, frequency, level_db) else {
            if detected {
                self.off_string = false;
            }
            return;
        };
        self.last_steady_hz = Some(steady_hz);
        self.measurement = None;
        self.off_string = false;
        if let Some(idx) = self.current_index {
            if let Some(open_hz) = self.strings.get(idx).map(|s| s.open_frequency) {
                match fret_reading(open_hz, steady_hz) {
                    None => self.off_string = true,
                    Some(fr) => {
                        let m = IntonationMeasurement {
                            fret: fr.fret,
                            cents: fr.cents,
                            quality: IntonationQuality::from_cents(fr.cents),
                            frequency: steady_hz,
                            target_frequency: fr.target_frequency,
                        };
                        if fr.fret > 0 {
                            if let Some(st) = self.strings.get_mut(idx) {
                                let entry = IntonationFret {
                                    fret: m.fret,
                                    cents: m.cents,
                                    quality: m.quality,
                                };
                                if let Some(pos) = st.frets.iter().position(|f| f.fret == m.fret) {
                                    st.frets[pos] = entry;
                                } else {
                                    st.frets.push(entry);
                                    st.frets.sort_by_key(|f| f.fret);
                                }
                            }
                        }
                        self.measurement = Some(m);
                    }
                }
            }
        }
    }

    pub fn set_open_string(&mut self) -> bool {
        let Some(hz) = self.last_steady_hz else {
            return false;
        };
        let (name, _) = nearest_note_name(hz, self.reference_hz);
        let entry = IntonationString {
            name: name.clone(),
            open_frequency: hz,
            frets: Vec::new(),
        };
        if let Some(pos) = self.strings.iter().position(|s| s.name == name) {
            self.strings[pos] = entry;
        } else {
            self.strings.push(entry);
        }
        self.strings
            .sort_by(|a, b| a.open_frequency.partial_cmp(&b.open_frequency).unwrap_or(std::cmp::Ordering::Equal));
        self.current_index = self.strings.iter().position(|s| s.name == name);
        self.measurement = None;
        self.off_string = false;
        true
    }

    pub fn new_string(&mut self) {
        self.current_index = None;
        self.measurement = None;
        self.off_string = false;
    }

    pub fn clear(&mut self) {
        self.strings.clear();
        self.current_index = None;
        self.measurement = None;
        self.off_string = false;
        self.last_steady_hz = None;
        self.settler.reset();
    }

    pub fn reset_readings(&mut self) {
        self.settler.reset();
        self.measurement = None;
        self.off_string = false;
    }
}

#[derive(Clone, Debug)]
pub struct TunerState {
    pub active: bool,
    pub live_mode: bool,
    pub reference_hz: f64,
    pub show_hz: bool,
    pub intonation_mode: bool,
    pub detected: bool,
    pub note_name: String,
    pub octave: i32,
    pub frequency: f64,
    pub cent_offset: f64,
    pub confidence: f64,
    pub level_db: f64,
    pub heard_key: String,
    pub heard_chord: String,
    pub heard_recent: Vec<String>,
    pub chroma: Vec<f64>,
    pub intonation: IntonationTest,
}

impl Default for TunerState {
    fn default() -> Self {
        Self {
            active: false,
            live_mode: true,
            reference_hz: 440.0,
            show_hz: false,
            intonation_mode: false,
            detected: false,
            note_name: "--".to_string(),
            octave: 4,
            frequency: 0.0,
            cent_offset: 0.0,
            confidence: 0.0,
            level_db: -120.0,
            heard_key: String::new(),
            heard_chord: String::new(),
            heard_recent: Vec::new(),
            chroma: Vec::new(),
            intonation: IntonationTest::default(),
        }
    }
}

// ── Metronome & Tap Tempo ──────────────────────────────────────────────────────
#[derive(Clone, Debug)]
pub struct MetronomeState {
    pub enabled: bool,
    pub bpm: f64,
    pub volume_db: f64,
    pub pan: f64,
    pub click_type: String,
    pub click_types: Vec<(String, String)>, // (id, label)
    pub time_sig_num: i32,
    pub time_sig_den: i32,
    pub grouping: String,
    pub subdivision: String,
    pub beat_pattern: Vec<String>, // UI tokens "accent"|"medium"|"normal"|"silent" (encoded to "H"/"M"/"L"/"S" string on wire!)
    pub current_beat: i32,
    pub tempo_locked: bool,
    pub editable: bool,
    pub source: String, // "standalone" | "host"
    pub tap_times: Vec<Instant>,
}

impl Default for MetronomeState {
    fn default() -> Self {
        Self {
            enabled: false,
            bpm: 120.0,
            volume_db: -12.0,
            pan: 0.0,
            click_type: "kit1".to_string(),
            click_types: vec![
                ("kit1".into(), "Woodblock".into()),
                ("kit2".into(), "Click".into()),
                ("kit3".into(), "Synth Beep".into()),
                ("kit4".into(), "Drum Kit".into()),
            ],
            time_sig_num: 4,
            time_sig_den: 4,
            grouping: String::new(),
            subdivision: "1/4".to_string(),
            beat_pattern: vec![
                "accent".to_string(),
                "normal".to_string(),
                "normal".to_string(),
                "normal".to_string(),
            ],
            current_beat: -1,
            tempo_locked: false,
            editable: true,
            source: "standalone".to_string(),
            tap_times: Vec::new(),
        }
    }
}

impl MetronomeState {
    pub fn record_tap(&mut self) -> Option<f64> {
        let now = Instant::now();
        if let Some(last) = self.tap_times.last() {
            if now.duration_since(*last).as_secs_f64() > 2.5 {
                self.tap_times.clear();
            }
        }
        self.tap_times.push(now);
        if self.tap_times.len() > 8 {
            self.tap_times.remove(0);
        }
        // Require 3 taps for stability (matches WebView metronome.ts)
        if self.tap_times.len() >= 3 {
            let total = self
                .tap_times
                .last()
                .unwrap()
                .duration_since(*self.tap_times.first().unwrap())
                .as_secs_f64();
            let avg = total / (self.tap_times.len() - 1) as f64;
            if avg > 0.15 {
                let bpm = (60.0 / avg).clamp(30.0, 300.0);
                self.bpm = (bpm * 10.0).round() / 10.0;
                return Some(self.bpm);
            }
        }
        None
    }
}

// ── Looper ─────────────────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct LooperLayer {
    pub id: String,
    pub title: String,
    pub level: f64,
    pub balance: f64,
    pub muted: bool,
    pub solo: bool,
    pub preset_name: String,
    pub has_original: bool,
    pub recording: bool,
    pub tone_changed: bool,
    pub is_reamped: bool,
    pub retone_progress: f64,
    pub peaks: Vec<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LooperProjectSummary {
    pub id: String,
    pub title: String,
    pub layer_count: usize,
    pub length_sec: f64,
}

#[derive(Clone, Debug)]
pub struct LooperState {
    pub available: bool,
    pub enabled: bool,
    pub state: String, // "empty"|"armed"|"countIn"|"recording"|"playing"|"overdubbing"|"stopped"
    pub playing: bool,
    pub position_sec: f64,
    pub length_sec: f64,
    pub can_undo: bool,
    pub can_redo: bool,
    pub layer_count: usize,
    pub memory_mb: f64,
    pub memory_budget_mb: f64,
    pub armed_waiting_sec: f64,
    pub recorded_sec: f64,
    pub live_peaks: Vec<f32>,
    pub tempo_locked: bool,
    pub click: bool,
    pub bars: i32,
    pub bar_index: i32,
    pub count_in_beats_left: i32,
    pub start_mode: String,  // "press" | "armed"
    pub length_mode: String, // "free" | "bars"
    pub after_record: String, // "play" | "overdub"
    pub count_in_bars: i32,
    pub click_while_recording: bool,
    pub arm_threshold_db: f64,
    pub level: f64,
    pub max_seconds: f64,
    pub align_offset_ms: f64,
    pub project_id: String,
    pub project_title: String,
    pub dirty: bool,
    pub recoverable: bool,
    pub notice: String,
    pub layers: Vec<LooperLayer>,
    pub projects: Vec<LooperProjectSummary>,
}

impl Default for LooperState {
    fn default() -> Self {
        Self {
            available: true,
            enabled: false,
            state: "empty".to_string(),
            playing: false,
            position_sec: 0.0,
            length_sec: 0.0,
            can_undo: false,
            can_redo: false,
            layer_count: 0,
            memory_mb: 0.0,
            memory_budget_mb: 512.0,
            armed_waiting_sec: 0.0,
            recorded_sec: 0.0,
            live_peaks: Vec::new(),
            tempo_locked: false,
            click: false,
            bars: 4,
            bar_index: 0,
            count_in_beats_left: 0,
            start_mode: "press".to_string(),
            length_mode: "free".to_string(),
            after_record: "play".to_string(),
            count_in_bars: 0,
            click_while_recording: true,
            arm_threshold_db: -42.0,
            level: 1.0,
            max_seconds: 120.0,
            align_offset_ms: 0.0,
            project_id: String::new(),
            project_title: "Untitled Loop".to_string(),
            dirty: false,
            recoverable: false,
            notice: String::new(),
            layers: Vec::new(),
            projects: Vec::new(),
        }
    }
}

// ── Practice Tool ──────────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct PracticeLoopItem {
    pub name: String,
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Clone, Debug, Default)]
pub struct PracticeStem {
    pub name: String,
    pub gain: f64,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Clone, Debug)]
pub struct SmartMetronomeState {
    pub enabled: bool,
    pub valid: bool,
    pub bpm: f64,
    pub effective_bpm: f64,
    pub time_sig_num: i32,
    pub time_sig_den: i32,
    pub offset_sec: f64,
    pub confidence: f64,
}

impl Default for SmartMetronomeState {
    fn default() -> Self {
        Self {
            enabled: false,
            valid: false,
            bpm: 120.0,
            effective_bpm: 120.0,
            time_sig_num: 4,
            time_sig_den: 4,
            offset_sec: 0.0,
            confidence: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PracticeToolState {
    pub file_path: String,
    pub title: String,
    pub duration_sec: f64,
    pub position_sec: f64,
    pub transport: String, // "stopped"|"playing"|"paused"
    pub waveform_peaks: Vec<f32>,
    pub waveform_peaks_r: Vec<f32>,
    pub speed: f64,
    pub pitch_st: i32,
    pub gain: f64,
    pub balance: f64,
    pub eq_enabled: bool,
    pub eq_bands_db: [f64; 4],
    pub eq_freqs: [f64; 4],
    pub eq_qs: [f64; 4],
    pub eq_low_shape: i32,  // 0 = Shelf, 1 = Bell
    pub eq_high_shape: i32, // 0 = Shelf, 1 = Bell
    pub looping: bool,
    pub loop_start_sec: f64,
    pub loop_end_sec: f64,
    pub active_loop_idx: Option<usize>,
    pub saved_loops: Vec<PracticeLoopItem>,
    pub stems_available: bool,
    pub stems_model_downloaded: bool,
    pub stems_cached_available: bool,
    pub stems_status: String,
    pub stems_progress: f64,
    pub stems_stage: String,
    pub stems_error: String,
    pub stems: Vec<PracticeStem>,
    pub jump_back_sec: f64,
    pub smart_metro: SmartMetronomeState,
    pub tab_id: String,
    pub tab_file_name: String,
    pub tab_staves: String, // "tab" | "scoretab" | "score"
    pub tab_data_len: usize,
    pub tab_error: String,
    pub tab_sync_points: Vec<(i32, i32, f64, f64)>, // (barIndex, barOccurence, barPosition, msOffset)
    pub links: Vec<(String, String)>, // (title, url)
}

impl Default for PracticeToolState {
    fn default() -> Self {
        let default_stems = ["Guitar", "Drums", "Bass", "Vocals", "Piano", "Other"]
            .into_iter()
            .map(|n| PracticeStem {
                name: n.to_string(),
                gain: 1.0,
                muted: false,
                solo: false,
            })
            .collect();
        Self {
            file_path: String::new(),
            title: String::new(),
            duration_sec: 0.0,
            position_sec: 0.0,
            transport: "stopped".to_string(),
            waveform_peaks: Vec::new(),
            waveform_peaks_r: Vec::new(),
            speed: 1.0,
            pitch_st: 0,
            gain: 1.0,
            balance: 0.0,
            eq_enabled: false,
            eq_bands_db: [0.0; 4],
            eq_freqs: [100.0, 400.0, 2000.0, 8000.0],
            eq_qs: [0.707, 1.0, 1.0, 0.707],
            eq_low_shape: 0,
            eq_high_shape: 0,
            looping: false,
            loop_start_sec: 0.0,
            loop_end_sec: 0.0,
            active_loop_idx: None,
            saved_loops: Vec::new(),
            stems_available: true,
            stems_model_downloaded: false,
            stems_cached_available: false,
            stems_status: "idle".to_string(),
            stems_progress: 0.0,
            stems_stage: String::new(),
            stems_error: String::new(),
            stems: default_stems,
            jump_back_sec: 0.0,
            smart_metro: SmartMetronomeState::default(),
            tab_id: String::new(),
            tab_file_name: String::new(),
            tab_staves: "tab".to_string(),
            tab_data_len: 0,
            tab_error: String::new(),
            tab_sync_points: Vec::new(),
            links: Vec::new(),
        }
    }
}

// ── Riff Library & Capture ─────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct RiffTake {
    pub id: String,
    pub tempo_bpm: f64,
    pub time_sig_num: i32,
    pub time_sig_den: i32,
    pub duration_sec: f64,
    pub preset_id: String,
    pub preset_name: String,
    pub trim_start_ratio: f64,
    pub trim_end_ratio: f64,
    pub waveform_peaks: Vec<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct RiffItem {
    pub id: String,
    pub take_id: String,
    pub preferred_take_id: String,
    pub takes: Vec<RiffTake>,
    pub title: String,
    pub favorite: bool,
    pub used: bool,
    pub song_title: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub tempo_bpm: f64,
    pub time_sig_num: i32,
    pub time_sig_den: i32,
    pub preset_id: String,
    pub duration_sec: f64,
    pub waveform_peaks: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct RiffCaptureState {
    pub active: bool,
    pub armed: bool,
    pub take_id: String,
    pub tempo_bpm: f64,
    pub time_sig_num: i32,
    pub time_sig_den: i32,
    pub bars: i32,
    pub count_in_bars: i32,
    pub click_enabled: bool,
    pub has_audio: bool,
    pub waveform_peaks: Vec<f32>,
    pub start_ratio: f64,
    pub end_ratio: f64,
    pub full_duration_sec: f64,
    pub editing_riff_id: String,
    pub editing_take_id: String,
}

impl Default for RiffCaptureState {
    fn default() -> Self {
        Self {
            active: false,
            armed: false,
            take_id: String::new(),
            tempo_bpm: 120.0,
            time_sig_num: 4,
            time_sig_den: 4,
            bars: 4,
            count_in_bars: 1,
            click_enabled: true,
            has_audio: false,
            waveform_peaks: Vec::new(),
            start_ratio: 0.0,
            end_ratio: 1.0,
            full_duration_sec: 0.0,
            editing_riff_id: String::new(),
            editing_take_id: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RiffLibraryState {
    pub storage_path: String,
    pub riffs: Vec<RiffItem>,
    pub capture: RiffCaptureState,
    pub playing_take_id: String,
    pub use_preset_on_playback: bool,
    pub selected_takes: HashMap<String, String>,
}

// ── Scale Guide ────────────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct ScaleGuideDot {
    pub string: i32,
    pub fret: i32,
    pub midi: i32,
    pub note: String,
    pub interval: String,
    pub degree: String,
    pub is_root: bool,
    pub is_chord_tone: bool,
    pub finger: i32,
    pub order: i32,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideState {
    pub loaded: bool,
    pub mode: String, // "scale" | "chord" | "arpeggio"
    pub key: String,
    pub scale: String,
    pub chord: String,
    pub progression: String,
    pub tuning: String,
    pub capo: i32,
    pub position: i32,
    pub dots_mode: String, // "notes" | "intervals" | "degrees"
    pub left_handed: bool,
    pub listen_enabled: bool,
    pub play_volume: f64,
    pub arpeggio_style: String, // "sweep" | "two" | "box"
    pub arpeggio_strings: i32,  // 0 = default, or 1..8
    pub arpeggio_slides: bool,
    pub arpeggio_string_choices: Vec<i32>,
    pub keys: Vec<String>,
    pub scales: Vec<(String, String)>,       // (id, name)
    pub chords: Vec<(String, String)>,       // (id, name)
    pub progressions: Vec<(String, String)>, // (id, name)
    pub tunings: Vec<(String, String)>,      // (id, name)
    pub string_labels: Vec<String>,
    pub dots: Vec<ScaleGuideDot>,
    pub scale_notes: Vec<String>,
    pub diatonic_chords: Vec<String>,
    pub diatonic_details: Vec<(String, String, String, i32)>, // (name, numeral, quality, root_pc)
    pub progression_chords: Vec<String>,
    pub progression_step: i32,
    pub current_chord_frets: Vec<i32>,
    pub live_chroma: [f32; 12],
    pub heard_chord: String,
    pub heard_key: String,
    pub summary_text: String,
    pub active_step: usize,
}

impl Default for ScaleGuideState {
    fn default() -> Self {
        Self {
            loaded: false,
            mode: "scale".to_string(),
            key: "E".to_string(),
            scale: "minor_pentatonic".to_string(),
            chord: "minor".to_string(),
            progression: String::new(),
            tuning: "standard".to_string(),
            capo: 0,
            position: 0,
            dots_mode: "notes".to_string(),
            left_handed: false,
            listen_enabled: false,
            play_volume: 0.75,
            arpeggio_style: "box".to_string(),
            arpeggio_strings: 0,
            arpeggio_slides: false,
            arpeggio_string_choices: Vec::new(),
            keys: vec![
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            scales: vec![
                ("minor_pentatonic".into(), "Minor Pentatonic".into()),
                ("major_pentatonic".into(), "Major Pentatonic".into()),
                ("natural_minor".into(), "Natural Minor (Aeolian)".into()),
                ("major".into(), "Major (Ionian)".into()),
                ("blues".into(), "Blues".into()),
                ("dorian".into(), "Dorian".into()),
                ("phrygian".into(), "Phrygian".into()),
                ("lydian".into(), "Lydian".into()),
                ("mixolydian".into(), "Mixolydian".into()),
                ("harmonic_minor".into(), "Harmonic Minor".into()),
            ],
            chords: vec![
                ("major".into(), "Major".into()),
                ("minor".into(), "Minor".into()),
                ("7".into(), "Dominant 7".into()),
                ("maj7".into(), "Major 7".into()),
                ("m7".into(), "Minor 7".into()),
                ("5".into(), "Power (5)".into()),
            ],
            progressions: vec![
                ("".into(), "None".into()),
                ("i-VI-III-VII".into(), "i - VI - III - VII".into()),
                ("I-V-vi-IV".into(), "I - V - vi - IV".into()),
                ("12bar-blues".into(), "12-Bar Blues".into()),
                ("ii-V-I".into(), "ii - V - I".into()),
            ],
            tunings: vec![
                ("standard".into(), "E Standard".into()),
                ("drop_d".into(), "Drop D".into()),
                ("eb_standard".into(), "Eb Standard".into()),
                ("d_standard".into(), "D Standard".into()),
                ("drop_c".into(), "Drop C".into()),
            ],
            string_labels: vec!["E", "A", "D", "G", "B", "e"]
                .into_iter()
                .map(String::from)
                .collect(),
            dots: Vec::new(),
            scale_notes: Vec::new(),
            diatonic_chords: Vec::new(),
            diatonic_details: Vec::new(),
            progression_chords: Vec::new(),
            progression_step: 0,
            current_chord_frets: Vec::new(),
            live_chroma: [0.0; 12],
            heard_chord: String::new(),
            heard_key: String::new(),
            summary_text: String::new(),
            active_step: 0,
        }
    }
}

// ── Setlists / Performance Pads ────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct SetlistBank {
    pub id: String,
    pub name: String,
    pub bank_number: i32,
    pub slots: Vec<String>, // preset IDs (empty = unassigned)
}

#[derive(Clone, Debug, Default)]
pub struct EffectPadAssignment {
    pub pad_index: usize,
    pub node_id: String,
    pub effect_type: String,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct SetlistsState {
    pub banks: Vec<SetlistBank>,
    pub active_setlist_id: String,
    pub cursor_index: i32,
    pub pad_count: usize, // 4, 6, or 8
    pub effects_mode: bool,
    pub effect_pad_nodes: Vec<String>,
    pub effect_assignments: HashMap<String, Vec<EffectPadAssignment>>, // keyed by presetId
}

impl Default for SetlistsState {
    fn default() -> Self {
        Self {
            banks: Vec::new(),
            active_setlist_id: String::new(),
            cursor_index: -1,
            pad_count: 8,
            effects_mode: false,
            effect_pad_nodes: vec![String::new(); 8],
            effect_assignments: HashMap::new(),
        }
    }
}

// ── Input Levelling, Input Mode, Gate Learn, IR Alignment, DSP Perf, Analyzer ──
#[derive(Clone, Debug, Default)]
pub struct InputLevellingProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub trim_db: f64,
}

#[derive(Clone, Debug)]
pub struct InputLevellingState {
    pub profiles: Vec<InputLevellingProfile>,
    pub active_id: String,
    pub training_active: bool,
    pub target_peak_dbfs: f64,
    pub live_peak_dbfs: f64,
    pub captured_peak_dbfs: f64,
    pub recommended_trim_db: f64,
    pub clipped: bool,
}

impl Default for InputLevellingState {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            active_id: String::new(),
            training_active: false,
            target_peak_dbfs: -12.0,
            live_peak_dbfs: -120.0,
            captured_peak_dbfs: -120.0,
            recommended_trim_db: 0.0,
            clipped: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct InputModeState {
    pub mode: String, // "mono1"|"mono2"|"monoSum"|"stereo"|"dualMono"
    pub effective_mode: String,
    pub host_controlled: bool,
    pub input_channels: i32,
    pub output_channels: i32,
    pub dual_mono_shared: i32,
}

impl Default for InputModeState {
    fn default() -> Self {
        Self {
            mode: "mono1".to_string(),
            effective_mode: "mono".to_string(),
            host_controlled: false,
            input_channels: 2,
            output_channels: 2,
            dual_mono_shared: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OtherInputHintState {
    pub suggested_mode: Option<String>, // "mono1" | "mono2"
    pub source_mode: String,
    pub active_channel: i32,
    pub selected_channel: i32,
    pub shown_at: Option<Instant>,
    pub dismissed_pair: Option<String>,
    pub hovered: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FolderRoot {
    pub id: String,
    pub label: String,
    pub path: String,
}

#[derive(Clone, Debug, Default)]
pub struct LocalIndexEntry {
    pub name: String,
    pub display_name: String,
    pub path: String,
    pub resource_type: String,
    pub category: String,
    pub tags: Vec<String>,
    pub size_bytes: u64,
    pub index_entry_id: String,
    pub content_hash: String,
    pub index_status: String,
    pub already_in_library: bool,
    pub library_id: String,
    pub architecture: String,
    pub architecture_version: String,
    pub creator: String,
    pub gear: String,
}

#[derive(Clone, Debug, Default)]
pub struct LocalIndexState {
    pub total_entries: usize,
    pub present_locations: usize,
    pub offline_locations: usize,
    pub missing_locations: usize,
    pub duplicate_entries: usize,
    pub running: bool,
    pub all_facet_total: usize,
    pub active_request_id: String,
    pub loading: bool,
    pub query_total: usize,
    pub has_more: bool,
    pub offset: usize,
    pub items: Vec<LocalIndexEntry>,
    pub tag_counts: Vec<(String, usize)>,
    pub last_query_sig: String,
}

#[derive(Clone, Debug, Default)]
pub struct GateLearnState {
    pub scope: String,
    pub node_id: String,
    pub state: String, // ""|"listening"|"done"|"failed"|"cancelled"
    pub progress: f64,
    pub level_db: f64,
    pub noise_floor_db: f64,
    pub spread_db: f64,
    pub threshold_db: f64,
    pub reason: String,
    pub bands_floor_db: Vec<f64>,
    pub bands_level_db: Vec<f64>,
    pub bands_threshold_db: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct IrAlignmentData {
    pub node_id: String,
    pub sample_rate: f64,
    pub waveform_a: Vec<f32>,
    pub waveform_b: Vec<f32>,
    pub aligned_offset_ms: f64,
    pub invert_b: bool,
    pub match_score: f64,
    pub onset_a_ms: f64,
    pub onset_b_ms: f64,
    pub match_by_offset: Vec<f32>,
    pub summed_freqs: Vec<f64>,
    pub summed_db: Vec<f64>,
    pub unrelated_db: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct LoudnessReading {
    pub momentary: Option<f64>,
    pub short_term: Option<f64>,
    pub integrated: Option<f64>,
    pub integrated_seconds: f64,
}

impl LoudnessReading {
    pub fn fmt_lufs(v: Option<f64>) -> String {
        match v {
            Some(x) if x.is_finite() && x > -119.5 => format!("{x:.1} LUFS"),
            _ => "—".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DspPerfState {
    pub total_processing_us: f64,
    pub real_time_us: f64,
    pub dsp_load_percent: f64,
    pub peak_dsp_load_percent: f64,
    pub total_latency_samples: i32,
    pub sample_rate: f64,
    pub block_size: i32,
    pub node_times_us: HashMap<String, f64>,
    pub node_latency_samples: HashMap<String, i32>,
    pub load_history: Vec<f32>,
    pub output_loudness: LoudnessReading,
    pub node_loudness: LoudnessReading,
    pub clip_counts: HashMap<String, u32>,
    pub input_raw_peak_10s: f64,
}

#[derive(Clone, Debug, Default)]
pub struct AnalyzerState {
    pub node_id: String,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub peak_percent: f64,
    pub rms_percent: f64,
    pub rms_dbu: f64,
    pub rms_dbv: f64,
    pub rms_volts: f64,
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub active_channels: i32,
    pub stereo: bool,
    pub loudness_valid: bool,
    pub bark_bands: Vec<f32>,
    pub spectrogram_rows: Vec<Vec<f32>>, // rolling waterfall
    pub spectrogram_range: [f64; 4],     // [minDb, maxDb, minHz, maxHz]
    pub bark_range: [f64; 4],
}

#[derive(Clone, Debug, Default)]
pub struct SpatialState {
    pub node_id: String,
    pub azimuth: f64,
    pub elevation: f64,
    pub distance: f64,
    pub itd_us: f64,
    pub ild_db: f64,
    pub moving: bool,
    pub trail: Vec<(f32, f32)>,
}

// ── Automation & MIDI ──────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct AutomationSlot {
    pub slot_id: String,
    pub label: String,
    pub address: String,
    pub preset_id: String,
    pub node_selector: String,
    pub is_default: bool,
    pub midi_desc: String,
    pub midi_event_type: i32,
    pub midi_channel: i32,
    pub midi_controller: i32,
    pub midi_mode: i32,
    pub key_desc: String,
    pub value: f64,
}

#[derive(Clone, Debug, Default)]
pub struct AutomationRegistryItem {
    pub address: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub is_stepped: bool,
    pub is_trigger: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiLogEntry {
    pub timestamp: String,
    pub midi_type: String,
    pub channel: i32,
    pub data1: i32,
    pub data2: i32,
}

#[derive(Clone, Debug, Default)]
pub struct AutomationState {
    pub slots: Vec<AutomationSlot>,
    pub registry: Vec<AutomationRegistryItem>,
    pub midi_learn_slot_id: String,
    pub key_learn_slot_id: String,
    pub midi_log_enabled: bool,
    pub midi_log: Vec<MidiLogEntry>,
}

// ── Collections: Blends, Composites, Custom WASM Effects, Layout Images ───────
#[derive(Clone, Debug, Default)]
pub struct BlendModelMapping {
    pub resource_id: String,
    pub name: String,
    pub parameter_id: String,
    pub parameter_value: f64,
    pub parameters: BTreeMap<String, f64>,
    pub level_trim_db: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BlendDefinition {
    pub id: String,
    pub name: String,
    pub mode: String, // "interpolate" | "snap"
    pub axis: String, // "params" | "sweep"
    pub factory: bool,
    pub model_mappings: Vec<BlendModelMapping>,
}

#[derive(Clone, Debug, Default)]
pub struct CompositeExposedParam {
    pub param_id: String,
    pub display_name: String,
    pub node_id: String,
    pub node_param_key: String,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub default_value: Option<f64>,
    pub unit: String,
    pub curve: String, // "linear" | "log" | "exp"
}

#[derive(Clone, Debug, Default)]
pub struct CompositeExposedResource {
    pub resource_id: String,
    pub display_name: String,
    pub node_id: String,
    pub resource_type: String,
    pub resource_index: i32,
    pub allow_browse_file: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CompositeDefinition {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    pub exposed_params: Vec<CompositeExposedParam>,
    pub exposed_resources: Vec<CompositeExposedResource>,
    pub node_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct CustomEffectEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub origin: String,
    pub wasm_resource_id: String,
    pub tags: Vec<String>,
    pub descriptor_summary: String,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutImageRef {
    pub id: String,
    pub file_name: String,
    pub url: String,
    pub category: String,
    pub factory: bool,
    pub license: String,
    pub credit: String,
}

#[derive(Clone, Debug, Default)]
pub struct SimpleCabMatchResult {
    pub resource_id: String,
    pub rms_error_db: f64,
    pub params: BTreeMap<String, f64>,
    pub error: String,
}

// ── Community Tone Sharing, Tone3000 & Backing Track Search ────────────────────
#[derive(Clone, Debug, Default)]
pub struct ToneSharingUser {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub handle: String,
    pub bio: String,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityPackItem {
    pub item_id: String,
    pub title: String,
    pub kind: String,
    pub sort_order: i32,
    pub description: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityPackDetail {
    pub id: String,
    pub title: String,
    pub description: String,
    pub creator_name: String,
    pub items: Vec<CommunityPackItem>,
    pub loading: bool,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct ToneSharingPublishState {
    pub preset_id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub step: String, // "" | "building" | "uploading" | "publishing" | "done" | "error"
    pub error: String,
    pub public_b64: String,
    pub private_b64: String,
    pub public_asset_id: String,
    pub private_asset_id: String,
    pub published_item_id: String,
}
#[derive(Clone, Debug, Default)]
pub struct CommunityItem {
    pub id: String,
    pub kind: String, // "preset" | "pack"
    pub title: String,
    pub description: String,
    pub creator_name: String,
    pub creator_handle: String,
    pub downloads: i64,
    pub favorites: i64,
    pub rating: f64,
    pub tags: Vec<String>,
    pub thumbnail_url: String,
    pub archive_url: String,
    pub installed: bool,
    pub preset_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Tone {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub gear: String,
    pub category: String,
    pub format: String, // "nam" | "ir"
    pub downloads: i64,
    pub favorites: i64,
    pub models_count: usize,
    pub irs_count: usize,
    pub thumbnail_url: String,
    pub description: String,
    pub license: String,
    pub architecture: String,
    pub tags: Vec<String>,
    pub makes: Vec<String>,
    pub models: Vec<Tone3000Model>,
}

#[derive(Clone, Debug, Default)]
pub struct CompositeEditState {
    pub active: bool,
    pub composite_id: String,
    pub name: String,
    pub dirty: bool,
    pub tab: usize, // 0=Chain, 1=Properties
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Model {
    pub id: String,
    pub name: String,
    pub download_url: String,
    pub size_label: String,
    pub architecture: String,
}

#[derive(Clone, Debug, Default)]
pub struct BackingTrackVideo {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub thumbnail_url: String,
}

// ── App Settings & Feature Flags ───────────────────────────────────────────────
#[derive(Clone, Debug)]
pub struct AppInfoState {
    pub version: String,
    pub os: String,
    pub cpu: String,
    pub update_available_version: String,
    pub update_notes: String,
    pub update_url: String,
    pub update_checked: bool,
    pub update_checking: bool,
    pub update_error: String,
}

impl Default for AppInfoState {
    fn default() -> Self {
        Self {
            version: "dev".to_string(),
            os: std::env::consts::OS.to_string(),
            cpu: std::env::consts::ARCH.to_string(),
            update_available_version: String::new(),
            update_notes: String::new(),
            update_url: String::new(),
            update_checked: false,
            update_checking: false,
            update_error: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000OAuthState {
    pub status: String, // "disconnected"|"pending"|"connected"
    pub username: String,
    pub auth_url: String,
    pub error: String,
}

#[derive(Clone, Debug)]
pub struct ExtendedState {
    pub preset_folders: Vec<PresetFolder>,
    pub active_folder_id: String,
    pub preset_ratings: HashMap<String, i32>,
    pub preset_recents: Vec<String>,
    pub environment: EnvironmentState,
    pub audio_device: AudioDeviceState,
    pub multiband_bands: Vec<MultibandBandState>,
    pub hosted_plugin_loading_node: String,
    pub hosted_plugin_errors: HashMap<String, String>,
    pub hosted_plugin_favorites: HashSet<String>,
    pub watch_folders: Vec<String>,
    pub folder_roots: Vec<FolderRoot>,
    pub local_index: LocalIndexState,
    pub local_index_items: Vec<crate::model::LibraryResource>,
    pub fx_favorites: Vec<String>,
    pub fx_recents: Vec<String>,
    pub layout_library: crate::layouts::LayoutLibrary,
    pub other_input_hint: OtherInputHintState,
    pub scale_open_midis: Vec<i32>,
    pub t3k_page: i32,
    pub t3k_total_pages: i32,
    pub t3k_sort: String,
    pub t3k_arch: String,
    pub t3k_query_cache: HashMap<String, (Instant, Vec<Tone3000Tone>, i32)>,
    pub community_page: i32,
    pub community_has_more: bool,
    pub community_tag_filter: String,
    pub community_item_detail: Option<CommunityItem>,
    pub composite_edit: CompositeEditState,
    pub folder_browser_path: String,
    pub folder_browser_dirs: Vec<(String, String)>,
    pub folder_browser_files: Vec<LocalIndexEntry>,
    pub resource_usage_text: String,
    pub resource_cleanup_summary: String,
    pub visualizer_bg_image: String,
    pub visualizer_bg_fade: f64,
    pub inspected_preset: Option<crate::model::Preset>,
    pub tuner_cent_history: Vec<f64>,
    pub mixer: MultiRigMixerState,
    pub tuner: TunerState,
    pub metronome: MetronomeState,
    pub looper: LooperState,
    pub practice: PracticeToolState,
    pub riffs: RiffLibraryState,
    pub scale_guide: ScaleGuideState,
    pub setlists: SetlistsState,
    pub input_levelling: InputLevellingState,
    pub input_mode: InputModeState,
    pub gate_learn: GateLearnState,
    pub ir_alignment: IrAlignmentData,
    pub dsp_perf: DspPerfState,
    pub analyzer: AnalyzerState,
    pub spatial: SpatialState,
    pub automation: AutomationState,
    pub app_settings: BTreeMap<String, serde_json::Value>,
    pub app_info: AppInfoState,
    pub t3k_oauth: Tone3000OAuthState,
    pub resource_favorites: HashSet<String>,
    pub previewing_community_title: String,
    // Remote fetched data
    pub community_items: Vec<CommunityItem>,
    pub community_loading: bool,
    pub community_error: String,
    pub community_account_name: String,
    pub community_user: Option<ToneSharingUser>,
    pub community_pack_detail: Option<CommunityPackDetail>,
    pub community_publish: ToneSharingPublishState,
    pub community_auth_step: String, // "email" | "code"
    pub community_auth_busy: bool,
    pub community_auth_error: String,
    pub prior_preset_before_preview: String,
    pub t3k_preview_active: bool,
    pub t3k_preview_node_id: String,
    pub t3k_preview_name: String,
    pub t3k_health_status: String,
    pub blends: Vec<BlendDefinition>,
    pub composites: Vec<CompositeDefinition>,
    pub custom_effects: Vec<CustomEffectEntry>,
    pub layout_images: Vec<LayoutImageRef>,
    pub simple_cab_match: Option<SimpleCabMatchResult>,
    pub t3k_tones: Vec<Tone3000Tone>,
    pub t3k_loading: bool,
    pub t3k_error: String,
    pub t3k_selected_tone: Option<Tone3000Tone>,
    pub backing_tracks: Vec<BackingTrackVideo>,
    pub backing_favorites: Vec<BackingTrackVideo>,
    pub backing_loading: bool,
    pub backing_error: String,
    pub active_backing_track: Option<BackingTrackVideo>,
    pub signal_test_result: String,
    pub audio_device_available: bool,
    pub audio_device_error: String,
}

impl Default for ExtendedState {
    fn default() -> Self {
        Self {
            preset_folders: Vec::new(),
            active_folder_id: String::new(),
            preset_ratings: HashMap::new(),
            preset_recents: Vec::new(),
            environment: EnvironmentState::default(),
            audio_device: AudioDeviceState::default(),
            multiband_bands: Vec::new(),
            hosted_plugin_loading_node: String::new(),
            hosted_plugin_errors: HashMap::new(),
            hosted_plugin_favorites: HashSet::new(),
            watch_folders: Vec::new(),
            folder_roots: Vec::new(),
            local_index: LocalIndexState::default(),
            local_index_items: Vec::new(),
            fx_favorites: Vec::new(),
            fx_recents: Vec::new(),
            layout_library: crate::layouts::LayoutLibrary::default(),
            other_input_hint: OtherInputHintState::default(),
            scale_open_midis: vec![40, 45, 50, 55, 59, 64],
            t3k_page: 1,
            t3k_total_pages: 1,
            t3k_sort: "downloads-all-time".to_string(),
            t3k_arch: String::new(),
            t3k_query_cache: HashMap::new(),
            community_page: 1,
            community_has_more: false,
            community_tag_filter: String::new(),
            community_item_detail: None,
            composite_edit: CompositeEditState::default(),
            folder_browser_path: String::new(),
            folder_browser_dirs: Vec::new(),
            folder_browser_files: Vec::new(),
            resource_usage_text: String::new(),
            resource_cleanup_summary: String::new(),
            visualizer_bg_image: String::new(),
            visualizer_bg_fade: 0.35,
            inspected_preset: None,
            tuner_cent_history: Vec::new(),
            mixer: MultiRigMixerState::default(),
            tuner: TunerState::default(),
            metronome: MetronomeState::default(),
            looper: LooperState::default(),
            practice: PracticeToolState::default(),
            riffs: RiffLibraryState::default(),
            scale_guide: ScaleGuideState::default(),
            setlists: SetlistsState::default(),
            input_levelling: InputLevellingState::default(),
            input_mode: InputModeState::default(),
            gate_learn: GateLearnState::default(),
            ir_alignment: IrAlignmentData::default(),
            dsp_perf: DspPerfState::default(),
            analyzer: AnalyzerState::default(),
            spatial: SpatialState::default(),
            automation: AutomationState::default(),
            app_settings: BTreeMap::new(),
            app_info: AppInfoState::default(),
            t3k_oauth: Tone3000OAuthState::default(),
            resource_favorites: HashSet::new(),
            previewing_community_title: String::new(),
            community_items: Vec::new(),
            community_loading: false,
            community_error: String::new(),
            community_account_name: String::new(),
            community_user: None,
            community_pack_detail: None,
            community_publish: ToneSharingPublishState::default(),
            community_auth_step: "email".to_string(),
            community_auth_busy: false,
            community_auth_error: String::new(),
            prior_preset_before_preview: String::new(),
            t3k_preview_active: false,
            t3k_preview_node_id: String::new(),
            t3k_preview_name: String::new(),
            t3k_health_status: String::new(),
            blends: Vec::new(),
            composites: Vec::new(),
            custom_effects: Vec::new(),
            layout_images: Vec::new(),
            simple_cab_match: None,
            t3k_tones: Vec::new(),
            t3k_loading: false,
            t3k_error: String::new(),
            t3k_selected_tone: None,
            backing_tracks: Vec::new(),
            backing_favorites: Vec::new(),
            backing_loading: false,
            backing_error: String::new(),
            active_backing_track: None,
            signal_test_result: String::new(),
            audio_device_available: false,
            audio_device_error: String::new(),
        }
    }
}

impl ExtendedState {
    pub fn setting_bool(&self, key: &str, default: bool) -> bool {
        self.app_settings
            .get(key)
            .and_then(|v| v.as_bool())
            .unwrap_or(default)
    }

    pub fn setting_f64(&self, key: &str, default: f64) -> f64 {
        self.app_settings
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(default)
    }

    pub fn setting_str(&self, key: &str, default: &str) -> String {
        self.app_settings
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or(default)
            .to_string()
    }

    /// Evaluates any of the 21 WebView feature flags (`core/ui/ts/featureFlags.ts`),
    /// respecting Core defaults (`true`), Power defaults (`false`), and `legacyAdvanced` fallback.
    pub fn feature_enabled(&self, id: &str) -> bool {
        let (key, default_on, legacy_advanced) = match id {
            // 11 Core features (default true)
            "factoryPresetPacks" => ("features.factoryPresetPacks.enabled", true, false),
            "tone3000" => ("features.tone3000.enabled", true, false),
            "resourceLibrary" => ("features.resourceLibrary.enabled", true, false),
            "blendTools" => ("features.blendTools.enabled", true, false),
            "riffLibrary" => ("features.riffLibrary.enabled", true, false),
            "toneSharing" => ("features.toneSharing.enabled", true, false),
            "jam" => ("features.jam.enabled", true, false),
            "practiceTool" => ("features.practiceTool.enabled", true, false),
            "practiceStems" => ("features.practiceStems.enabled", true, false),
            "multiRig" => ("features.multiRig.enabled", true, false),
            "looper" => ("features.looper.enabled", true, false),
            // 10 Power features (default false; most fall back to ui.advancedOptionsEnabled)
            "toneBuilder" => ("features.toneBuilder.enabled", false, false),
            "experimentalEffects" => ("features.experimentalEffects.enabled", false, true),
            "pickupMatch" => ("features.pickupMatch.enabled", false, false),
            "customEffects" => ("features.customEffects.enabled", false, true),
            "compositeEffects" => ("features.compositeEffects.enabled", false, true),
            "effectLayouts" => ("features.effectLayouts.enabled", false, true),
            "resourceCleanup" => ("features.resourceCleanup.enabled", false, true),
            "factoryPresetArchives" => ("features.factoryPresetArchives.enabled", false, true),
            "debugStateCapture" => ("features.debugStateCapture.enabled", false, true),
            "effectsPerformancePads" => ("features.effectsPerformancePads.enabled", false, true),
            _ => return true,
        };
        if let Some(v) = self.app_settings.get(key) {
            if let Some(b) = v.as_bool() {
                return b;
            }
            if let Some(s) = v.as_str() {
                return s == "true";
            }
        }
        if legacy_advanced {
            if let Some(adv) = self.app_settings.get("ui.advancedOptionsEnabled").and_then(|v| v.as_bool()) {
                return adv;
            }
        }
        default_on
    }

    pub fn are_advanced_library_features_enabled(&self) -> bool {
        self.feature_enabled("compositeEffects")
            || self.feature_enabled("blendTools")
            || self.feature_enabled("effectLayouts")
    }

    pub fn is_jam_experience_enabled(&self) -> bool {
        self.feature_enabled("jam")
            || self.feature_enabled("riffLibrary")
            || self.feature_enabled("practiceTool")
    }
}
