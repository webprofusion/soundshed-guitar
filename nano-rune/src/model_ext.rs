#![allow(dead_code)]

use crate::app_config;
use crate::i18n::{tr, tr_args};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

// ── Additional Canonical Effect GUIDs (core/src/dsp/EffectGuids.h) ─────────────
pub const GUID_AMP_NAM_BLEND: &str = app_config::effect_guids::AMP_NAM_BLEND;
pub const GUID_PICKUP_MATCH: &str = app_config::effect_guids::PICKUP_MATCH;
pub const GUID_EQ_PITCH_TRACKING: &str = app_config::effect_guids::EQ_PITCH_TRACKING;
pub const GUID_TRANSPOSE_STFT: &str = app_config::effect_guids::TRANSPOSE_STFT;
pub const GUID_TRANSPOSE_HYBRID: &str = app_config::effect_guids::TRANSPOSE_HYBRID;
pub const GUID_DYNAMICS_GATE: &str = app_config::effect_guids::DYNAMICS_GATE;
pub const GUID_MULTIBAND_GATE: &str = app_config::effect_guids::MULTIBAND_GATE;
pub const GUID_MULTIBAND_COMP: &str = app_config::effect_guids::MULTIBAND_COMPRESSOR;
pub const GUID_MULTIBAND_DIST: &str = app_config::effect_guids::MULTIBAND_DISTORTION;
pub const GUID_INPUT_ANALYZER: &str = app_config::effect_guids::INPUT_ANALYZER;
pub const GUID_SPATIAL_3D: &str = app_config::effect_guids::SPATIAL3_D;
pub const GUID_PITCH_SHIFT: &str = app_config::effect_guids::PITCH_SHIFT;
pub const GUID_HARMONIZER: &str = app_config::effect_guids::HARMONIZER;
pub const GUID_PLUGIN_HOST: &str = app_config::effect_guids::PLUGIN_HOST;
pub const GUID_WASM_HOST: &str = app_config::effect_guids::WASM_HOST;

// ── Host Environment & Standalone Audio Device State ───────────────────────────
#[derive(Clone, Debug, Default)]
pub struct EnvironmentState {
    pub standalone: bool,
    pub audio_device_settings: bool,
    pub native_editor: bool,
    pub native_editor_only: bool,
    pub rune_native_editor: bool,
    /// The host can show its editors in tabs (`ui.compareEditors`, a debug setting).
    pub compare_editors: bool,
    /// The languages to offer in Settings, as (code, name).
    pub languages: Vec<(String, String)>,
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
#[derive(Clone, Debug)]
pub struct MixerSlotState {
    pub preset_id: String,
    pub mix: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub input_source: String, // "all" | "left" | "right"
}

impl Default for MixerSlotState {
    fn default() -> Self {
        Self {
            preset_id: String::new(),
            mix: 1.0,
            pan: 0.0,
            muted: false,
            solo: false,
            input_source: "all".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PendingResourceAssign {
    pub request_id: String,
    pub node_id: String,
    pub resource_type: String,
    pub resource_index: i32,
    pub for_cab_match: bool,
    pub preset_id: String,
}

#[derive(Clone, Debug)]
pub struct CompletedResourceAssign {
    pub node_id: String,
    pub resource_type: String,
    pub resource_id: String,
    pub resource_index: i32,
    pub for_cab_match: bool,
    pub preset_id: String,
}

#[derive(Clone, Debug)]
pub struct MultiRigMixerState {
    pub active_preset_ids: Vec<String>,
    pub slots: HashMap<String, MixerSlotState>,
    pub mix_gain_db: f64,
    pub composite_presets: Vec<(String, String)>, // (id, name)
    pub active_composite_preset_id: String,
}

impl Default for MultiRigMixerState {
    fn default() -> Self {
        Self {
            active_preset_ids: Vec::new(),
            slots: HashMap::new(),
            mix_gain_db: 0.0,
            composite_presets: Vec::new(),
            active_composite_preset_id: String::new(),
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
            Self::Excellent => tr("common.excellent"),
            Self::Good => tr("common.good"),
            Self::Fair => tr("common.fair"),
            Self::Poor => tr("common.poor"),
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
    (
        format!("{}{octave}", SHARP_NAMES[idx]),
        (midi_float - midi as f64) * 100.0,
    )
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

fn saddle_sharp() -> &'static str {
    tr("tuner.moveThisStringsSaddleFurther")
}
fn saddle_flat() -> &'static str {
    tr("tuner.moveThisStringsSaddleCloser")
}
fn nut_high() -> &'static str {
    tr("tuner.theNutSlotMayBe")
}

pub fn intonation_advice(fret: i32, cents: f64) -> &'static str {
    let q = IntonationQuality::from_cents(cents);

    if matches!(q, IntonationQuality::Excellent | IntonationQuality::Good) {
        return "";
    }

    let sharp = cents > 0.0;

    if fret == 0 {
        return tr("tuner.theOpenStringHasDrifted");
    }

    if fret <= INTONATION_NUT_FRETS {
        return if sharp {
            nut_high()
        } else {
            tr("tuner.flatThisCloseToThe")
        };
    }

    if fret < INTONATION_SADDLE_FRETS {
        return if sharp {
            tr("tuner.sharpFretLightlyThenCheck")
        } else {
            tr("tuner.flatCheckThe12thFret")
        };
    }

    if sharp { saddle_sharp() } else { saddle_flat() }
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
            out.push(if s.cents > 0.0 { saddle_sharp() } else { saddle_flat() }.to_string());
        } else {
            out.push(tr_args(
                "tuner.saddleIsRightFretIs",
                &[("fret", &s.fret), ("cents", &(s.cents.abs().ceil() as i32))],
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
            out.push(nut_high().to_string());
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

        self.strings.sort_by(|a, b| {
            a.open_frequency
                .partial_cmp(&b.open_frequency)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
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
    pub subdivisions: Vec<(String, i32)>, // engine-provided (id, ticksPerBeat)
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
                ("kit1".into(), tr("app.woodblock").into()),
                ("kit2".into(), tr("common.click").into()),
                ("kit3".into(), tr("app.synthBeep").into()),
                ("kit4".into(), tr("common.drumKit").into()),
            ],
            time_sig_num: 4,
            time_sig_den: 4,
            grouping: String::new(),
            subdivision: "1/4".to_string(),
            subdivisions: Vec::new(),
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
                let bpm = (60.0 / avg).round().clamp(30.0, 300.0);
                self.bpm = bpm;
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
    /// A re-tone in progress, 0..1.
    pub retone_progress: Option<f64>,
    pub peaks: Vec<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LooperProjectSummary {
    pub id: String,
    pub title: String,
    pub layer_count: usize,
    pub length_sec: f64,
    pub bars: i32,
}

#[derive(Clone, Debug)]
pub struct LooperState {
    /// A looperState has arrived: until then the rest is a guess.
    pub known: bool,
    pub available: bool,
    /// The engine's `enabled` setting, which follows the feature flag (AppState::sync_looper_enabled).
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
    pub tempo_bpm: f64,
    pub click: bool,
    pub bars: i32,
    /// The length of the loop there is, 0 for a free one; `bars` is the setting for the next.
    pub loop_bars: i32,
    pub bar_index: i32,
    /// How far a riff on its way in as a layer has been rendered, 0..1 (the first, when several are).
    pub adding_riff_progress: Option<f64>,
    pub count_in_beats_left: i32,
    pub start_mode: String,   // "press" | "armed"
    pub length_mode: String,  // "free" | "bars"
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
    pub notice_detail: String,
    pub layers: Vec<LooperLayer>,
    pub projects: Vec<LooperProjectSummary>,
}

impl Default for LooperState {
    fn default() -> Self {
        Self {
            known: false,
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
            tempo_bpm: 0.0,
            click: false,
            bars: 4,
            loop_bars: 0,
            bar_index: 0,
            adding_riff_progress: None,
            count_in_beats_left: 0,
            start_mode: "press".to_string(),
            length_mode: "free".to_string(),
            after_record: "play".to_string(),
            count_in_bars: 0,
            click_while_recording: true,
            arm_threshold_db: crate::ui_shared::LOOPER_ARM_THRESHOLD_DEFAULT,
            level: 1.0,
            max_seconds: 120.0,
            align_offset_ms: 0.0,
            project_id: String::new(),
            project_title: String::new(),
            dirty: false,
            recoverable: false,
            notice: String::new(),
            notice_detail: String::new(),
            layers: Vec::new(),
            projects: Vec::new(),
        }
    }
}

// ── Practice Tool ──────────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct PracticeLoopItem {
    /// Kept across saves, as the web UI keys loops (and projects) by it.
    pub id: String,
    pub name: String,
    pub start_sec: f64,
    pub end_sec: f64,
    /// Applied when the loop is picked and kept up to date while it plays (web UI
    /// PracticeToolLoopRegion.settings); none on loops saved before loops had their own.
    pub settings: Option<PracticeLoopSettings>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PracticeLoopSettings {
    pub gain: f64,
    pub balance: f64,
    pub speed: f64,
    pub pitch_semitones: f64,
}

impl PracticeLoopSettings {
    pub fn of(p: &PracticeToolState) -> Self {
        Self {
            gain: p.gain,
            balance: p.balance,
            speed: p.speed,
            pitch_semitones: p.pitch_st as f64,
        }
    }

    /// The four values, when all are real numbers: a partial set would apply a mix.
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        let n = |k: &str| v.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite());
        Some(Self {
            gain: n("gain")?,
            balance: n("balance")?,
            speed: n("speed")?,
            pitch_semitones: n("pitchSemitones")?,
        })
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "gain": self.gain, "balance": self.balance, "speed": self.speed, "pitchSemitones": self.pitch_semitones })
    }
}

/// A loop id unlike any other in the list ("loop-<time>-<n>").
pub fn new_practice_loop_id(existing: &[PracticeLoopItem]) -> String {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut n = existing.len();

    loop {
        let id = format!("loop-{stamp:x}-{n}");

        if !existing.iter().any(|l| l.id == id) {
            return id;
        }

        n += 1;
    }
}

#[derive(Clone, Debug, Default)]
pub struct PracticeStem {
    pub name: String,
    pub gain: f64,
    pub muted: bool,
    pub solo: bool,
    pub waveform_peaks: Vec<f32>,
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
    pub from_drums: bool,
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
            from_drums: false,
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
    pub tab_data_base64: String,
    pub tab_generation: u64,
    pub tab_tracks: Vec<String>,
    pub tab_track_idx: usize,
    pub tab_webview_unavailable: bool,
    pub pending_tab_seek_sec: Option<f64>,
    pub tab_error: String,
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
                waveform_peaks: Vec::new(),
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
            tab_data_base64: String::new(),
            tab_generation: 0,
            tab_tracks: Vec::new(),
            tab_track_idx: 0,
            tab_webview_unavailable: false,
            pending_tab_seek_sec: None,
            tab_error: String::new(),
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
    pub categories: Vec<String>,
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
            bars: 64,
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
    /// Inside the chosen position (the engine's `inPosition`); notes outside it are dimmed.
    pub in_position: bool,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideToneInfo {
    pub name: String,
    pub interval: String,
    pub degree: i32,
    pub pitch_class: i32,
    pub is_root: bool,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideBarre {
    pub fret: i32,
    pub from_string: i32,
    pub to_string: i32,
    pub finger: i32,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideShape {
    pub frets: Vec<i32>,
    pub fingers: Vec<i32>,
    pub barres: Vec<ScaleGuideBarre>,
    pub position: i32,
    pub caged: String,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideProgChord {
    pub name: String,
    pub numeral: String,
    pub root_pc: i32,
    pub shape: Option<ScaleGuideShape>,
    pub position: i32,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideRunNote {
    pub string: i32,
    pub fret: i32,
    pub tone: i32,
    pub name: String,
    pub interval: String,
    pub is_root: bool,
    pub finger: i32,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideRunStep {
    pub note: usize,
    pub stroke: String, // "down" | "up" | "hammer" | "pull" | "slide"
}

#[derive(Clone, Debug)]
pub struct ScaleGuideRun {
    pub name: String,
    pub start: String,
    pub fret_from: i32,
    pub fret_to: i32,
    pub notes: Vec<ScaleGuideRunNote>,
    pub steps: Vec<ScaleGuideRunStep>,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideProgBar {
    pub chord: usize,
    pub name: String,
    pub numeral: String,
    pub from: usize,
    pub count: usize,
    pub run: String,
    pub fret_from: i32,
    pub fret_to: i32,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideProgRun {
    pub name: String,
    pub slides: bool,
    pub fret_from: i32,
    pub fret_to: i32,
    pub notes: Vec<ScaleGuideRunNote>,
    pub steps: Vec<ScaleGuideRunStep>,
    pub bars: Vec<ScaleGuideProgBar>,
}

#[derive(Clone, Debug)]
pub struct ScaleGuideTimedNote {
    pub string: i32,
    pub fret: i32,
    pub start_ms: f64,
    pub length_ms: f64,
    pub step: i32,
    pub chord: i32,
}

/// Parses a pitch class (0..11) from engine note names such as `"E"`, `"C#/Db"`, `"F♯"`, `"B♭"`.
pub fn parse_pitch_class(name: &str) -> Option<usize> {
    let part = name.trim().split('/').next()?.trim();
    let mut chars = part.chars();
    let letter = chars.next()?.to_ascii_uppercase();

    let base: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };

    let mut acc: i32 = 0;

    for ch in chars {
        match ch {
            '#' | '♯' => acc += 1,
            'b' | '♭' => acc -= 1,
            '0'..='9' | '-' => break,
            _ => {}
        }
    }

    Some((base + acc).rem_euclid(12) as usize)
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
    /// The position currently shown on the neck (`view.position`), which in an arpeggio progression
    /// is the active chord's run in the walk while `position` holds the anchor chord's run.
    pub view_position: i32,
    /// What each position the engine found is (scale positions, chord shapes or arpeggio runs),
    /// as the web UI's positionsView titles them; POS steps through All and these.
    pub position_titles: Vec<String>,
    /// Short sub-label shown inside each Position/Shape segment (CAGED letter in Chords, start interval in Arpeggios).
    pub position_hints: Vec<String>,
    pub dots_mode: String, // "notes" | "intervals" | "degrees"
    pub left_handed: bool,
    pub listen_enabled: bool,
    pub listen_all_positions: bool,
    pub play_volume: f64,
    pub arpeggio_style: String, // "sweep" | "two" | "box"
    pub arpeggio_strings: i32,  // 0 = default, or 1..8
    pub arpeggio_slides: bool,
    pub arpeggio_string_choices: Vec<i32>,
    pub keys: Vec<String>,
    pub scales: Vec<(String, String)>,                         // (id, name)
    pub chords: Vec<(String, String)>,                         // (id, name)
    pub progressions: Vec<(String, String)>,                   // (id, name)
    pub user_progressions: Vec<(String, String, Vec<String>)>, // (id, name, chords)
    pub tunings: Vec<(String, String)>,                        // (id, name)
    pub string_labels: Vec<String>,
    pub dots: Vec<ScaleGuideDot>,
    pub scale_notes: Vec<String>,
    pub diatonic_chords: Vec<String>,
    pub diatonic_details: Vec<(String, String, String, i32)>, // (name, numeral, quality, root_pc)
    pub progression_chords: Vec<String>,
    pub progression_chord_items: Vec<ScaleGuideProgChord>,
    pub progression_step: i32,
    /// In Arpeggios: the progression chord whose run the player chose; the others follow from it.
    pub progression_anchor_step: i32,
    pub current_chord_frets: Vec<i32>,
    pub shapes: Vec<ScaleGuideShape>,
    pub tones: Vec<ScaleGuideToneInfo>,
    pub flats: bool,
    pub run: Option<ScaleGuideRun>,
    pub progression_run: Option<ScaleGuideProgRun>,
    pub live_chroma: [f32; 12],
    pub heard_chord: String,
    /// The heard chord's root pitch class and the engine's chord id ("m", "maj7"), for opening it.
    pub heard_chord_root: Option<i32>,
    pub heard_chord_id: String,
    pub heard_chord_ringing: bool,
    pub heard_recent_chords: Vec<(String, i32, String)>, // (name, root_pc, id)
    pub heard_key: String,
    pub heard_key_tonic: Option<i32>,
    pub heard_key_minor: bool,
    pub heard_key_scale: String,
    pub heard_key_scale_name: String,
    pub heard_key_alt: String,
    /// Last heard single note (pitch class 0..11, midi, note label, timestamp) for stable neck highlighting.
    pub last_heard_note: Option<(usize, i32, String, std::time::Instant)>,
    pub summary_text: String,
    /// The summary card's fields, as the WebView's renderSummary reads the view: the scale's
    /// steps ("3 2 2 3 2"), the scale or chord name with its quality, each tone's interval
    /// (parallel to `scale_notes`), the progression's next chord and the arpeggio's advice.
    pub steps: String,
    pub summary_name: String,
    pub tone_intervals: Vec<String>,
    pub progression_next: String,
    pub arpeggio_advice: String,
    pub active_step: usize,
    /// The neck length the engine drew the view for (`view.frets`).
    pub neck_frets: i32,
    /// Play is sounding (previewStarted for the guide's id until it completes or stops).
    pub playing: bool,
    /// When Play was last asked for: until the engine reports the start, a second press stops it.
    pub play_requested_at: Option<std::time::Instant>,
    /// The engine's timing for what Play sounds (scaleGuidePlayback).
    pub play_notes: Vec<ScaleGuideTimedNote>,
    /// When those timings arrived, and how long Play waits for the bar line first.
    pub play_notes_at: Option<std::time::Instant>,
    pub play_delay_ms: f64,
    /// Last progression chord index followed during the current playback, so each chord change
    /// requests the engine's view once.
    pub play_last_chord: Option<i32>,
}

/// A progression's next chord is asked for this long before its first note, so the neck is drawn in
/// time (matching WebView's `STEP_LEAD_MS` and Nano Q's `kPlaybackStepLeadMs`).
pub const SCALE_GUIDE_PLAYBACK_STEP_LEAD_MS: f64 = 80.0;

impl ScaleGuideState {
    /// Play is sounding, or was just asked for and has not been reported yet (600 ms grace).
    pub fn play_busy(&self) -> bool {
        self.playing || self.play_requested_at.is_some_and(|t| t.elapsed().as_millis() < 600)
    }

    /// The progression chord due at `elapsed_ms` (80 ms ahead of its first note), or `None` if no
    /// chord-tagged note is due yet.
    pub fn playback_chord_at(&self, elapsed_ms: f64) -> Option<i32> {
        let mut chord: Option<i32> = None;
        let mut chord_from = f64::NEG_INFINITY;

        for n in &self.play_notes {
            if n.chord < 0 {
                continue;
            }

            let start = self.play_delay_ms + n.start_ms;

            if elapsed_ms >= start - SCALE_GUIDE_PLAYBACK_STEP_LEAD_MS && start >= chord_from {
                chord = Some(n.chord);
                chord_from = start;
            }
        }

        chord
    }

    /// The progression chord currently due during playback, if any.
    pub fn playback_chord(&self) -> Option<i32> {
        if !self.playing {
            return None;
        }

        let at = self.play_notes_at?;
        self.playback_chord_at(at.elapsed().as_secs_f64() * 1000.0)
    }

    /// Whether the note at (string, fret) is sounding now in Play's run.
    pub fn note_sounding(&self, string: i32, fret: i32) -> bool {
        let Some(at) = self.play_notes_at else { return false };

        if !self.playing {
            return false;
        }

        let t = at.elapsed().as_secs_f64() * 1000.0 - self.play_delay_ms;
        self.play_notes
            .iter()
            .any(|n| n.string == string && n.fret == fret && t >= n.start_ms && t < n.start_ms + n.length_ms)
    }

    /// Whether tab step `step_idx` is sounding now in Play's run.
    pub fn step_sounding(&self, step_idx: usize) -> bool {
        let Some(at) = self.play_notes_at else { return false };

        if !self.playing {
            return false;
        }

        let t = at.elapsed().as_secs_f64() * 1000.0 - self.play_delay_ms;
        let idx = step_idx as i32;
        self.play_notes
            .iter()
            .any(|n| n.step == idx && t >= n.start_ms && t < n.start_ms + n.length_ms)
    }

    pub fn clear_playback(&mut self) {
        self.playing = false;
        self.play_requested_at = None;
        self.play_notes.clear();
        self.play_notes_at = None;
        self.play_delay_ms = 0.0;
        self.play_last_chord = None;
    }
}

impl Default for ScaleGuideState {
    fn default() -> Self {
        Self {
            loaded: false,
            mode: "scale".to_string(),
            key: "E".to_string(),
            // The engine catalog's ids (MusicCatalog.cpp), as the WebView's defaults use them.
            scale: "minpent".to_string(),
            chord: "maj".to_string(),
            progression: String::new(),
            tuning: "std".to_string(),
            capo: 0,
            position: 0,
            view_position: 0,
            position_titles: Vec::new(),
            position_hints: Vec::new(),
            dots_mode: "notes".to_string(),
            left_handed: false,
            listen_enabled: true,
            listen_all_positions: true,
            play_volume: 1.0,
            arpeggio_style: "sweep".to_string(),
            arpeggio_strings: 0,
            arpeggio_slides: false,
            arpeggio_string_choices: Vec::new(),
            playing: false,
            play_requested_at: None,
            play_notes: Vec::new(),
            play_notes_at: None,
            play_delay_ms: 0.0,
            play_last_chord: None,
            keys: vec!["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
                .into_iter()
                .map(String::from)
                .collect(),
            scales: vec![
                ("minor_pentatonic".into(), tr("app.minorPentatonic").into()),
                ("major_pentatonic".into(), tr("app.majorPentatonic").into()),
                ("natural_minor".into(), tr("app.naturalMinorAeolian").into()),
                ("major".into(), tr("app.majorIonian").into()),
                ("blues".into(), tr("common.blues").into()),
                ("dorian".into(), tr("app.dorian").into()),
                ("phrygian".into(), tr("app.phrygian").into()),
                ("lydian".into(), tr("app.lydian").into()),
                ("mixolydian".into(), tr("app.mixolydian").into()),
                ("harmonic_minor".into(), tr("app.harmonicMinor").into()),
            ],
            chords: vec![
                ("major".into(), tr("app.major").into()),
                ("minor".into(), tr("app.minor").into()),
                ("7".into(), tr("app.dominant7").into()),
                ("maj7".into(), tr("app.major7").into()),
                ("m7".into(), tr("app.minor7").into()),
                ("5".into(), tr("app.power5").into()),
            ],
            progressions: vec![
                ("".into(), tr("common.none").into()),
                ("i-VI-III-VII".into(), "i - VI - III - VII".into()),
                ("I-V-vi-IV".into(), tr("app.iVViIv").into()),
                ("12bar-blues".into(), tr("app.12BarBlues").into()),
                ("ii-V-I".into(), "ii - V - I".into()),
            ],
            user_progressions: Vec::new(),
            tunings: vec![
                ("standard".into(), tr("app.eStandard").into()),
                ("drop_d".into(), tr("app.dropD").into()),
                ("eb_standard".into(), tr("app.ebStandard").into()),
                ("d_standard".into(), tr("app.dStandard").into()),
                ("drop_c".into(), tr("app.dropC").into()),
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
            progression_chord_items: Vec::new(),
            progression_step: 0,
            progression_anchor_step: 0,
            current_chord_frets: Vec::new(),
            shapes: Vec::new(),
            tones: Vec::new(),
            flats: false,
            run: None,
            progression_run: None,
            live_chroma: [0.0; 12],
            heard_chord: String::new(),
            heard_chord_root: None,
            heard_chord_id: String::new(),
            heard_chord_ringing: false,
            heard_recent_chords: Vec::new(),
            heard_key: String::new(),
            heard_key_tonic: None,
            heard_key_minor: false,
            heard_key_scale: String::new(),
            heard_key_scale_name: String::new(),
            heard_key_alt: String::new(),
            last_heard_note: None,
            summary_text: String::new(),
            steps: String::new(),
            summary_name: String::new(),
            tone_intervals: Vec::new(),
            progression_next: String::new(),
            arpeggio_advice: String::new(),
            active_step: 0,
            neck_frets: 24,
        }
    }
}

/// The pitch class (0 = C … 11 = B) of a key label: "E", "F#", "Bb" or the catalog's "C#/Db".
pub fn key_label_pitch_class(label: &str) -> Option<i32> {
    let first = label.split('/').next()?.trim();
    let mut chars = first.chars();

    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };

    let shift: i32 = chars
        .map(|c| match c {
            '#' | '♯' => 1,
            'b' | '♭' => -1,
            _ => 0,
        })
        .sum();
    Some((base + shift).rem_euclid(12))
}

impl ScaleGuideState {
    /// The key as the engine and the shared `scaleGuide.view` setting carry it: a pitch class
    /// 0-11 (ScaleGuideRequest.cpp reads `key` as a number and falls back to E otherwise).
    pub fn key_pitch_class(&self) -> i32 {
        key_label_pitch_class(&self.key).unwrap_or(4)
    }

    /// Selects a key by pitch class, labelled as the catalog spells it so its button lights.
    pub fn set_key_pitch_class(&mut self, pc: i32) {
        let pc = pc.rem_euclid(12);
        self.key = self
            .keys
            .iter()
            .find(|k| key_label_pitch_class(k) == Some(pc))
            .cloned()
            .unwrap_or_else(|| {
                ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][pc as usize].to_string()
            });
    }

    /// The label choice as the WebView stores it (`name`, `interval`, `degree`, `order`,
    /// `finger`, `none`), from Rune's dots mode.
    pub fn labels_setting(&self) -> &'static str {
        match self.dots_mode.as_str() {
            "intervals" => "interval",
            "degrees" => "degree",
            "order" => "order",
            "fingers" => "finger",
            "none" => "none",
            _ => "name",
        }
    }

    /// Rune's dots mode from the stored `labels` choice.
    pub fn set_labels_setting(&mut self, labels: &str) {
        self.dots_mode = match labels {
            "interval" => "intervals",
            "degree" => "degrees",
            "order" => "order",
            "finger" => "fingers",
            "none" => "none",
            _ => "notes",
        }
        .to_string();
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
    pub peak_dbfs: Option<f64>,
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
    /// Set by `inputLevellingSaved` (`ok: true`) so `poll_engine` closes the training modal only on confirmed save.
    pub save_succeeded: bool,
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
            save_succeeded: false,
        }
    }
}

/// A mode as the engine lists it (`core/src/controller/InputModePresentation.h`).
#[derive(Clone, Debug, Default)]
pub struct InputModeOption {
    pub mode: String,
    pub icon: String,
    pub name: String,
    pub description: String,
    /// Why it cannot be had with this input and output; empty when it can.
    pub unavailable: String,
}

/// The input mode control as `inputModeChanged` describes it, in the engine's words.
#[derive(Clone, Debug)]
pub struct InputModeState {
    pub mode: String, // "mono1"|"mono2"|"monoSum"|"stereo"|"dualMono"
    pub effective_mode: String,
    pub host_controlled: bool,
    pub input_channels: i32,
    pub dual_mono_shared: i32,
    pub options: Vec<InputModeOption>,
    /// The listed mode that is ticked: in a DAW anything but dual mono is "as the track is".
    pub shown_mode: String,
    /// What runs, when that is not what the ticked mode would run; else empty.
    pub fallback: String,
    pub note: String,
}

impl InputModeState {
    pub fn shown(&self) -> Option<&InputModeOption> {
        self.options.iter().find(|o| o.mode == self.shown_mode)
    }

    /// In dual mono, the hosted plugins that still hear both inputs.
    pub fn shares_plugins(&self) -> bool {
        self.effective_mode == "dualMono" && self.dual_mono_shared > 0
    }

    /// Ticks a mode at once; the engine's answer brings the rest.
    pub fn choose(&mut self, mode: &str) {
        self.mode = mode.to_string();

        if self.options.iter().any(|o| o.mode == mode) {
            self.shown_mode = mode.to_string();
        }
    }
}

impl Default for InputModeState {
    fn default() -> Self {
        Self {
            mode: "mono1".to_string(),
            effective_mode: "mono".to_string(),
            host_controlled: false,
            input_channels: 2,
            dual_mono_shared: 0,
            options: Vec::new(),
            shown_mode: "mono1".to_string(),
            fallback: String::new(),
            note: String::new(),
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
    /// Cached existence check populated when folder roots are loaded/added so `view()` never
    /// performs synchronous disk I/O per frame.
    pub exists: bool,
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
    /// Why the engine could not analyse the pair, if it could not.
    pub error: String,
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
            Some(x) if x.is_finite() && x > -119.5 => tr_args("common.lufs", &[("value", &format!("{:.1}", x))]),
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
    /// Structured `sldRoster` entries `(scope, preset_id, node_id)` in engine-reported order.
    pub sld_roster: Vec<(String, String, String)>,
    /// 10-second rolling peak hold per scoped node key (`owner::node_id`).
    pub node_peak_10s: HashMap<String, (f64, std::time::Instant)>,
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
    /// Every key the slot's keyMap holds, to decide which presses go to the engine.
    pub key_map_keys: Vec<String>,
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
    pub category: String,
    pub mode: String, // "interpolate" | "snap"
    pub axis: String, // "params" | "sweep"
    pub factory: bool,
    pub parameters: Vec<String>,
    pub models: Vec<String>,
    pub tone_group_id: String,
    pub tone_group_title: String,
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
    pub child_composite_ids: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct CustomEffectEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub origin: String,
    pub wasm_resource_id: String,
    /// The module's library type (moduleResourceType, normally "wasm").
    pub module_resource_type: String,
    pub base_effect_type: String,
    /// The entry's saved knob values (defaultParams), sent as the new node's params.
    pub default_params: serde_json::Map<String, serde_json::Value>,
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
    /// The user's pack to add the item to once it is published ("" for none).
    pub pack_id: String,
}
#[derive(Clone, Debug, Default)]
pub struct CommunityItem {
    pub id: String,
    pub kind: String, // "preset" | "pack"
    pub item_type: String,
    pub title: String,
    pub description: String,
    pub creator_name: String,
    pub creator_handle: String,
    pub creator_avatar_url: String,
    pub creator_bio: String,
    pub downloads: i64,
    pub favorites: i64,
    pub rating: f64,
    pub rating_count: i64,
    pub tags: Vec<String>,
    pub thumbnail_url: String,
    pub archive_url: String,
    pub installed: bool,
    pub preset_count: usize,
    pub moderation_status: String,
    pub moderation_note: String,
    pub featured: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityItemDetailData {
    pub item_id: String,
    pub loading: bool,
    pub error: String,
    pub preset: Option<crate::model::Preset>,
    pub resource_names: HashMap<String, String>,
    pub blend_names: HashMap<String, String>,
    pub bundled_resource_ids: HashSet<String>,
    pub remote_resource_names: HashMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Creator {
    pub username: String,
    pub name: String,
    pub avatar_url: String,
    pub bio: String,
    pub verified: bool,
    pub tones_count: i64,
    pub downloads_count: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Tone {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub creator_name: String,
    pub creator_avatar_url: String,
    pub creator_verified: bool,
    pub gear: String,
    pub category: String,
    pub format: String, // "nam" | "ir"
    pub platform: String,
    pub downloads: i64,
    pub favorites: i64,
    pub models_count: usize,
    pub irs_count: usize,
    pub thumbnail_url: String,
    pub description: String,
    pub license: String,
    pub architecture: String,
    pub published_at: String,
    pub url: String,
    pub tags: Vec<String>,
    pub makes: Vec<String>,
    pub models: Vec<Tone3000Model>,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000SimilarModel {
    pub model_id: String,
    pub model_name: String,
    pub download_url: String,
    pub size_label: String,
    pub architecture: String,
    pub tone: Tone3000Tone,
    pub score: f64,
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
    pub data_folder: String,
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
            data_folder: String::new(),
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

#[derive(Clone, Debug, Default)]
pub struct PresetLevelMeasurement {
    pub request_id: String,
    pub preset_id: String,
    pub scene_id: String,
    pub loading: bool,
    pub integrated_lufs: Option<f64>,
    pub peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub duration_seconds: f64,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct PresetArchiveSessionState {
    pub active: bool,
    pub archive_name: String,
    pub archive_key: String,
    pub preset_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PendingBlendImport {
    pub title: String,
    pub category: String,
    pub expected_req_ids: HashSet<String>,
    pub imported_model_ids: Vec<String>,
    pub ready: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OutputStatusSmoothed {
    pub peak_db: f64,
    pub rms_db: f64,
    pub dsp_load_percent: f64,
    pub peak_dsp_load_percent: f64,
    pub total_processing_us: f64,
    pub total_latency_samples: i32,
    pub sample_rate: f64,
    pub momentary: Option<f64>,
    pub short_term: Option<f64>,
    pub integrated: Option<f64>,
    pub updated_at: Option<Instant>,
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
    pub community_latest_packs: Vec<CommunityItem>,
    pub community_tag_filter: String,
    pub community_item_detail: Option<CommunityItem>,
    pub community_item_detail_data: CommunityItemDetailData,
    pub previewing_community_item_id: String,
    pub community_consent_accepted: Option<bool>,
    pub composite_edit: CompositeEditState,
    pub folder_browser_path: String,
    pub folder_browser_dirs: Vec<(String, String)>,
    pub folder_browser_files: Vec<LocalIndexEntry>,
    pub resource_usage_text: String,
    /// The library id `resource_usage_text` describes, so a row only shows its own usage.
    pub resource_usage_id: String,
    pub resource_cleanup_summary: String,
    pub visualizer_bg_image: String,
    pub visualizer_bg_fade: f64,
    pub inspected_preset: Option<crate::model::Preset>,
    pub inspected_preset_errors: HashMap<String, String>,
    pub tuner_cent_history: Vec<f64>,
    pub tuner_freq_history: Vec<f64>,
    pub tuner_conf_history: Vec<f64>,
    pub pending_tuner_modal: Option<bool>,
    pub pending_imported_layout: Option<(String, String, serde_json::Value)>,
    pub raw_input_peak_hold: Option<(f64, Instant)>,
    pub preset_validation: Option<(bool, Vec<String>, String)>,
    pub preset_cleanup_report: Vec<String>,
    pub preset_cleanup_cleaned: Option<serde_json::Value>,
    pub pending_open_url: Option<String>,
    pub window_custom_caption: bool,
    pub pending_deep_link: Option<String>,
    pub resource_tag_facets: Vec<(String, i64)>,
    pub resource_tag_merges: Vec<(String, Vec<(String, i64)>)>,
    pub collection_usage: HashMap<String, (bool, i64, Vec<String>)>,
    pub collection_usage_checked: bool,
    pub blend_tool_result: Option<serde_json::Value>,
    pub layout_preference_rules: Vec<serde_json::Value>,
    pub resolved_layout_pref: Option<(String, String, Vec<String>)>,
    pub last_tone_sharing_result: Option<serde_json::Value>,
    pub last_tone3000_result: Option<serde_json::Value>,
    pub last_jam_backing_result: Option<serde_json::Value>,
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
    /// `sldRoster`'s plot ranges; each analyzer's readings are in `analyzers`.
    pub analyzer: AnalyzerState,
    /// Each Signal Analyzer's last `sldA`, by node id.
    pub analyzers: HashMap<String, AnalyzerState>,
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
    /// The request id of the community list last asked for: a reply to an older one (another
    /// section, page or search) is dropped.
    pub community_request: String,
    pub community_error: String,
    pub community_account_name: String,
    pub community_user: Option<ToneSharingUser>,
    pub community_my_packs: Vec<(String, String)>,
    pub community_pack_detail: Option<CommunityPackDetail>,
    pub community_publish: ToneSharingPublishState,
    pub community_publish_gen: u64,
    pub community_pack_save_busy: bool,
    pub community_pack_saved_close: bool,
    pub community_profile_save_busy: bool,
    pub community_profile_saved_close: bool,
    pub community_auth_just_verified: bool,
    pub community_session_expired: bool,
    pub community_auth_step: String, // "email" | "code"
    pub community_auth_busy: bool,
    pub community_auth_error: String,
    pub prior_preset_before_preview: String,
    /// The community item (id, title) the engine last reported loaded for preview, while it still
    /// is: a later preview that fails goes back to it.
    pub previewing_community_confirmed: Option<(String, String)>,
    /// A preview stopped before the engine loaded it, as (item id, preset Stop restored): when it
    /// loads after all, that preset is restored again.
    pub preview_cancelled: Option<(String, String)>,
    /// A preset to load at the next poll: the one a late preview replaced.
    pub preview_restore_now: Option<String>,
    pub t3k_preview_active: bool,
    pub t3k_preview_loading: bool,
    pub t3k_preview_node_id: String,
    pub t3k_preview_name: String,
    pub t3k_auth_expired: bool,
    pub t3k_fav_refresh_attempted: bool,
    pub t3k_fav_needs_refresh: bool,
    pub t3k_fav_retry_after_refresh: bool,
    pub t3k_audio_picked_path: Option<String>,
    pub t3k_health_status: String,
    pub blends: Vec<BlendDefinition>,
    pub composites: Vec<CompositeDefinition>,
    pub custom_effects: Vec<CustomEffectEntry>,
    pub layout_images: Vec<LayoutImageRef>,
    /// Result of most recent async layout save (`Ok(layoutId)` / `Err(message)`).
    pub layout_save_status: Option<Result<String, String>>,
    pub simple_cab_match: Option<SimpleCabMatchResult>,
    pub simple_cab_match_preset_id: String,
    pub t3k_tones: Vec<Tone3000Tone>,
    pub t3k_loading: bool,
    /// The TONE3000 list last asked for (its cache key, as `t3k:<mode>:…`): replies to older
    /// requests are cached but not shown.
    pub t3k_request: String,
    pub t3k_error: String,
    pub t3k_selected_tone: Option<Tone3000Tone>,
    pub t3k_tone_stack: Vec<Tone3000Tone>,
    pub t3k_discover_tones: Vec<Tone3000Tone>,
    pub t3k_discover_creators: Vec<Tone3000Creator>,
    pub t3k_discover_loading: bool,
    pub t3k_discover_error: String,
    pub t3k_discover_fetched_at: Option<Instant>,
    pub t3k_creators_failed: bool,
    pub t3k_models_loading_for: String,
    pub t3k_models_pending: HashMap<String, u8>,
    pub t3k_models_arrived_for: Option<String>,
    pub t3k_creator_more_tones: Vec<Tone3000Tone>,
    pub t3k_creator_more_for: String,
    pub t3k_similar_tones: Vec<Tone3000Tone>,
    pub t3k_similar_for: String,
    pub t3k_similar_label: String,
    pub t3k_similar_query: String,
    pub t3k_favorites_ids: HashSet<String>,
    /// Tones whose favourite is being added or removed: their buttons wait for the reply.
    pub t3k_favorites_pending: HashSet<String>,
    pub t3k_audio_results: Vec<Tone3000SimilarModel>,
    pub t3k_audio_loading: bool,
    pub t3k_audio_req_seq: u64,
    pub t3k_audio_pending_wav: Vec<u8>,
    pub t3k_audio_status: String,
    pub t3k_audio_error: String,
    pub t3k_audio_source_label: String,
    pub t3k_audio_seed_model: Option<(Tone3000Tone, Tone3000Model)>,
    pub t3k_audio_gear: String,
    pub t3k_audio_verified_only: bool,
    /// Decoded remote image responses queued by `protocol_ext::handle_http_response` for `Assets`.
    pub incoming_remote_images: Vec<(String, Option<Vec<u8>>)>,
    /// Missing models already reported this session, as "type:id", so each is raised once.
    pub missing_reported: HashSet<String>,
    /// Missing TONE3000 models the user chose to download, awaiting their tone's model list.
    pub missing_downloads: Vec<MissingResource>,
    /// Model-list replies seen per tone id (each tone is asked twice: A1 and A2 lists).
    pub missing_replies: HashMap<String, u8>,
    /// (model, url) pairs found and waiting for the app to send importRemoteResource.
    pub missing_imports_ready: Vec<(MissingResource, String)>,
    /// Ids sent for import; when one lands the preset's slots are reloaded.
    pub missing_importing: HashSet<String>,
    pub missing_reload_pending: bool,
    /// Resource-picker TONE3000 import pending completion.
    pub pending_resource_assign: Option<PendingResourceAssign>,
    /// Populated once `resourceImported` arrives for `pending_resource_assign`.
    pub completed_resource_assign: Option<CompletedResourceAssign>,
    /// Deferred Community Preset Details demo play: `(item_id, scene_id)` waiting for `presetArchivePreviewed`.
    pub preview_play_demo_pending: Option<(String, String)>,
    /// Consumed by `AppState` once `presetArchivePreviewed` confirms the preview loaded.
    pub preview_play_demo_now: Option<String>,
    /// Set when the engine reports an error while loading a Practice Tool audio file.
    pub practice_load_failed: bool,
    pub backing_tracks: Vec<BackingTrackVideo>,
    pub backing_favorites: Vec<BackingTrackVideo>,
    pub backing_loading: bool,
    pub backing_error: String,
    pub active_backing_track: Option<BackingTrackVideo>,
    pub backing_search_cache_pending: Option<serde_json::Value>,
    pub signal_test_result: String,
    pub signal_test_passed: bool,
    pub audio_device_available: bool,
    pub audio_device_error: String,
    pub preset_level: PresetLevelMeasurement,
    pub preset_archive_session: PresetArchiveSessionState,
    pub output_status_smoothed: OutputStatusSmoothed,
    pub pending_blend_import: Option<PendingBlendImport>,
    pub community_is_admin: bool,
    pub community_deep_link_filter: String,
    pub resource_thumbnails: HashMap<String, String>,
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
            community_latest_packs: Vec::new(),
            community_tag_filter: String::new(),
            community_item_detail: None,
            community_item_detail_data: CommunityItemDetailData::default(),
            previewing_community_item_id: String::new(),
            community_consent_accepted: None,
            composite_edit: CompositeEditState::default(),
            folder_browser_path: String::new(),
            folder_browser_dirs: Vec::new(),
            folder_browser_files: Vec::new(),
            resource_usage_text: String::new(),
            resource_usage_id: String::new(),
            resource_cleanup_summary: String::new(),
            visualizer_bg_image: String::new(),
            visualizer_bg_fade: 0.30,
            inspected_preset: None,
            inspected_preset_errors: HashMap::new(),
            tuner_cent_history: Vec::new(),
            tuner_freq_history: Vec::new(),
            tuner_conf_history: Vec::new(),
            pending_tuner_modal: None,
            pending_imported_layout: None,
            raw_input_peak_hold: None,
            preset_validation: None,
            preset_cleanup_report: Vec::new(),
            preset_cleanup_cleaned: None,
            pending_open_url: None,
            window_custom_caption: false,
            pending_deep_link: None,
            resource_tag_facets: Vec::new(),
            resource_tag_merges: Vec::new(),
            collection_usage: HashMap::new(),
            collection_usage_checked: false,
            blend_tool_result: None,
            layout_preference_rules: Vec::new(),
            resolved_layout_pref: None,
            last_tone_sharing_result: None,
            last_tone3000_result: None,
            last_jam_backing_result: None,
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
            analyzers: HashMap::new(),
            spatial: SpatialState::default(),
            automation: AutomationState::default(),
            app_settings: BTreeMap::new(),
            app_info: AppInfoState::default(),
            t3k_oauth: Tone3000OAuthState::default(),
            resource_favorites: HashSet::new(),
            previewing_community_title: String::new(),
            community_items: Vec::new(),
            community_loading: false,
            community_request: String::new(),
            community_error: String::new(),
            community_account_name: String::new(),
            community_user: None,
            community_my_packs: Vec::new(),
            community_pack_detail: None,
            community_publish: ToneSharingPublishState::default(),
            community_publish_gen: 0,
            community_pack_save_busy: false,
            community_pack_saved_close: false,
            community_profile_save_busy: false,
            community_profile_saved_close: false,
            community_auth_just_verified: false,
            community_session_expired: false,
            community_auth_step: "email".to_string(),
            community_auth_busy: false,
            community_auth_error: String::new(),
            prior_preset_before_preview: String::new(),
            previewing_community_confirmed: None,
            preview_cancelled: None,
            preview_restore_now: None,
            t3k_preview_active: false,
            t3k_preview_loading: false,
            t3k_preview_node_id: String::new(),
            t3k_preview_name: String::new(),
            t3k_auth_expired: false,
            t3k_fav_refresh_attempted: false,
            t3k_fav_needs_refresh: false,
            t3k_fav_retry_after_refresh: false,
            t3k_audio_picked_path: None,
            t3k_health_status: String::new(),
            blends: Vec::new(),
            composites: Vec::new(),
            custom_effects: Vec::new(),
            layout_images: Vec::new(),
            layout_save_status: None,
            simple_cab_match: None,
            simple_cab_match_preset_id: String::new(),
            t3k_tones: Vec::new(),
            t3k_loading: false,
            t3k_request: String::new(),
            t3k_error: String::new(),
            t3k_selected_tone: None,
            t3k_tone_stack: Vec::new(),
            t3k_discover_tones: Vec::new(),
            t3k_discover_creators: Vec::new(),
            t3k_discover_loading: false,
            t3k_discover_error: String::new(),
            t3k_discover_fetched_at: None,
            t3k_creators_failed: false,
            t3k_models_loading_for: String::new(),
            t3k_models_pending: HashMap::new(),
            t3k_models_arrived_for: None,
            t3k_creator_more_tones: Vec::new(),
            t3k_creator_more_for: String::new(),
            t3k_similar_tones: Vec::new(),
            t3k_similar_for: String::new(),
            t3k_similar_label: String::new(),
            t3k_similar_query: String::new(),
            t3k_favorites_ids: HashSet::new(),
            t3k_favorites_pending: HashSet::new(),
            t3k_audio_results: Vec::new(),
            t3k_audio_loading: false,
            t3k_audio_req_seq: 0,
            t3k_audio_pending_wav: Vec::new(),
            t3k_audio_status: String::new(),
            t3k_audio_error: String::new(),
            t3k_audio_source_label: String::new(),
            t3k_audio_seed_model: None,
            t3k_audio_gear: "all".to_string(),
            t3k_audio_verified_only: false,
            incoming_remote_images: Vec::new(),
            missing_reported: HashSet::new(),
            missing_downloads: Vec::new(),
            missing_replies: HashMap::new(),
            missing_imports_ready: Vec::new(),
            missing_importing: HashSet::new(),
            missing_reload_pending: false,
            pending_resource_assign: None,
            completed_resource_assign: None,
            preview_play_demo_pending: None,
            preview_play_demo_now: None,
            practice_load_failed: false,
            backing_tracks: Vec::new(),
            backing_favorites: Vec::new(),
            backing_loading: false,
            backing_error: String::new(),
            active_backing_track: None,
            backing_search_cache_pending: None,
            signal_test_result: String::new(),
            signal_test_passed: false,
            audio_device_available: false,
            audio_device_error: String::new(),
            preset_level: PresetLevelMeasurement::default(),
            preset_archive_session: PresetArchiveSessionState::default(),
            output_status_smoothed: OutputStatusSmoothed::default(),
            pending_blend_import: None,
            community_is_admin: false,
            community_deep_link_filter: String::new(),
            resource_thumbnails: HashMap::new(),
        }
    }
}

impl ExtendedState {
    pub fn setting_bool(&self, key: &str, default: bool) -> bool {
        self.app_settings.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    pub fn setting_f64(&self, key: &str, default: f64) -> f64 {
        self.app_settings.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
    }

    pub fn setting_str(&self, key: &str, default: &str) -> String {
        self.app_settings
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or(default)
            .to_string()
    }

    /// Whether a feature (core/ui/data/features.json) is on: its setting, else the older Advanced
    /// Options switch for the features that followed it, else its default.
    pub fn feature_enabled(&self, id: &str) -> bool {
        let Some(feature) = app_config::FEATURES.iter().find(|f| f.id == id) else {
            return true;
        };

        if let Some(v) = self.app_settings.get(feature.key) {
            if let Some(b) = v.as_bool() {
                return b;
            }

            if let Some(s) = v.as_str() {
                return s == "true";
            }
        }

        if feature.legacy_advanced {
            if let Some(adv) = self
                .app_settings
                .get(app_config::UI_ADVANCED_OPTIONS_ENABLED)
                .and_then(|v| v.as_bool())
            {
                return adv;
            }
        }

        feature.core
    }

    pub fn are_advanced_library_features_enabled(&self) -> bool {
        self.feature_enabled("compositeEffects")
            || self.feature_enabled("blendTools")
            || self.feature_enabled("effectLayouts")
    }

    pub fn is_jam_experience_enabled(&self) -> bool {
        self.feature_enabled("jam") || self.feature_enabled("riffLibrary") || self.feature_enabled("practiceTool")
    }
}

/// The one thing most worth saying about the audio setup, and the request that fixes it
/// (button label, audioDevice action), as the WebView's audioDeviceAlert decides it.
pub fn audio_device_alert(
    ad: &AudioDeviceState,
    error: &str,
) -> Option<(String, Option<(&'static str, &'static str)>)> {
    if ad.input_permission == "denied" {
        return Some((
            tr("settings.microphoneAccessIsOffSo").into(),
            Some((tr("common.allowAccess"), "requestInputPermission")),
        ));
    }

    if !error.is_empty() {
        return Some((error.to_string(), Some((tr("common.resetDevice"), "resetDevice"))));
    }

    if ad.input_device.is_empty() && ad.output_device.is_empty() {
        return Some((tr("settings.noAudioDeviceIsSelected").into(), None));
    }

    if !ad.device_open {
        return Some((
            tr("settings.theAudioDeviceCouldntBe").into(),
            Some((tr("common.retry"), "resetDevice")),
        ));
    }

    if ad.output_device.is_empty() || !ad.output_channels.iter().any(|c| c.active) {
        return Some((tr("settings.noOutputIsSelectedSo").into(), None));
    }

    if ad.input_device.is_empty() || !ad.input_channels.iter().any(|c| c.active) {
        return Some((tr("settings.noInputIsSelectedSo").into(), None));
    }

    None
}

// ── Missing models (WebView presets/missingResources.ts) ──

/// A model or IR a preset names that the library has lost, with what its provider needs to find it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MissingResource {
    pub resource_type: String,
    pub id: String,
    pub name: String,
    pub provider: String,
    pub provider_key: String,
    pub tone_id: String,
    pub model_id: String,
    pub category: String,
    pub creator: String,
}

impl MissingResource {
    /// Whether it can be downloaded again: a TONE3000 model with its tone and model ids.
    pub fn fetchable(&self) -> bool {
        self.provider == "tone3000" && !self.tone_id.is_empty() && !self.model_id.is_empty()
    }
}

fn json_text(v: Option<&serde_json::Value>, key: &str) -> String {
    v.and_then(|o| o.get(key))
        .and_then(|x| {
            x.as_str()
                .map(|s| s.trim().to_string())
                .or_else(|| x.as_i64().map(|n| n.to_string()))
        })
        .unwrap_or_default()
}

/// A file name as the web UI's `sanitizeFilename` makes it: runs of anything but letters,
/// digits, `-`, `_` and `.` become one `-`.
pub fn sanitize_resource_file_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    let src = if trimmed.is_empty() { fallback } else { trimmed };
    let mut out = String::with_capacity(src.len());
    let mut in_run = false;

    for c in src.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push('-');
            in_run = true;
        }
    }

    out
}

/// A licence id in its usual spelling ("CC BY" → "cc-by", "cco" → "cc0"), or "".
pub fn normalise_licence_id(raw: &str) -> String {
    let mut value = String::new();
    let mut in_run = false;

    for c in raw.trim().to_lowercase().chars() {
        if c.is_whitespace() || c == '_' {
            if !in_run {
                value.push('-');
            }

            in_run = true;
        } else {
            value.push(c);
            in_run = false;
        }
    }

    if value == "cco" || value == "cc-0" {
        "cc0".into()
    } else {
        value
    }
}

fn creative_commons_url(licence: &str) -> Option<&'static str> {
    app_config::CREATIVE_COMMONS
        .iter()
        .find(|(id, _)| *id == licence)
        .map(|(_, url)| *url)
}

/// The `importRemoteResource` request for one TONE3000 model, shaped as the web UI's import
/// (`tone3000SingleFileEntry` + `tone3000ResourceMetadata`): named "Tone - Model", filed under
/// `gear/tone` in the library folder, with the tone's licence, creator, source page, image and
/// group recorded, so the library groups it with the tone's other models and can fetch it again.
/// The engine downloads `url` itself.
pub fn tone3000_import_request(
    tone: &Tone3000Tone,
    model: &Tone3000Model,
    resource_type: &str,
    request_id: &str,
) -> serde_json::Value {
    let model_name = if model.name.trim().is_empty() {
        model.id.as_str()
    } else {
        model.name.as_str()
    };
    let extension = if resource_type == "ir" { ".wav" } else { ".nam" };
    let file_name = {
        let base = sanitize_resource_file_name(model_name, "resource");

        if base.to_lowercase().ends_with(extension) {
            base
        } else {
            format!("{base}{extension}")
        }
    };
    let gear = tone.gear.trim();
    let category = if gear.is_empty() { tone.category.as_str() } else { gear };
    let subfolder = format!(
        "{}/{}",
        sanitize_resource_file_name(if gear.is_empty() { "other" } else { gear }, "resource"),
        sanitize_resource_file_name(&tone.title, "tone"),
    );
    let source_url = format!("{}{}", app_config::LINK_TONE3000_TONES, tone.id);
    let licence = normalise_licence_id(&tone.license);

    let capture_scope = match gear {
        "amp" => "amp",
        "amp-cab" | "full-rig" => "amp+cab",
        "pedal" => "pedal",
        "outboard" => "outboard",
        "cab" => "cab",
        "space" => "room",
        _ => "",
    };

    let mut metadata = serde_json::Map::new();
    let mut put = |k: &str, v: &str| {
        metadata.insert(k.to_string(), serde_json::Value::String(v.to_string()));
    };
    put("provider", "tone3000");
    put("providerKey", &model.id);

    if !licence.is_empty() {
        put("licence", &licence);

        if let Some(url) = creative_commons_url(&licence) {
            put("licenceUrl", url);
        }
    }

    if !tone.creator.trim().is_empty() {
        put("creatorName", &tone.creator);
    }

    put("sourceUrl", &source_url);

    if !capture_scope.is_empty() {
        put("captureScope", capture_scope);
    }

    put("tone3000Category", gear);
    put("toneId", &tone.id);
    put("toneTitle", &tone.title);
    put("groupId", &tone.id);
    put("groupName", &tone.title);
    put("gear", gear);
    put("modelId", &model.id);
    put("modelName", &model.name);

    if !model.download_url.is_empty() {
        put("modelUrl", &model.download_url);
    }

    put("imageUrl", &tone.thumbnail_url);
    put("architectureVersion", &model.architecture);
    let title = tone.title.trim();
    serde_json::json!({
        "requestId": request_id,
        "provider": "tone3000",
        "resourceType": resource_type,
        "resourceId": format!("tone3000:{}", model.id),
        "url": model.download_url,
        "name": if title.is_empty() { model_name.to_string() } else { format!("{title} - {model_name}") },
        "description": tone.description,
        "category": category,
        "subfolder": subfolder,
        "fileName": file_name,
        "source": "tone3000",
        "sourceId": model.id,
        "metadata": serde_json::Value::Object(metadata),
    })
}

/// Metadata-only import descriptor for `previewRemoteResource.keepAs` so closing the editor
/// while auditioning a TONE3000 capture promotes it cleanly into the library.
pub fn tone3000_preview_keep_as(tone: &Tone3000Tone, model: &Tone3000Model, resource_type: &str) -> serde_json::Value {
    let mut v = tone3000_import_request(tone, model, resource_type, "");

    if let Some(obj) = v.as_object_mut() {
        obj.remove("requestId");
        obj.remove("url");
    }

    v
}

/// The model and IR references anywhere in a preset's raw JSON (its graph and every scene's) whose
/// library entry, or its file, is gone and that no other library copy matches by source. Once each
/// by type and id. References by file path alone are left out: the UI cannot tell if the file is there.
pub fn find_missing_resources(
    raw: &serde_json::Value,
    resources: &HashMap<String, Vec<crate::model::LibraryResource>>,
) -> Vec<MissingResource> {
    fn walk(v: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
        match v {
            serde_json::Value::Object(o) => {
                if o.contains_key("resourceId") && (o.contains_key("resourceType") || o.contains_key("type")) {
                    out.push(v.clone());
                }

                for c in o.values() {
                    walk(c, out);
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    let mut refs = Vec::new();
    walk(raw, &mut refs);
    let mut out: Vec<MissingResource> = Vec::new();

    for r in &refs {
        let rtype = {
            let t = json_text(Some(r), "resourceType");

            if t.is_empty() { json_text(Some(r), "type") } else { t }
        };
        let id = json_text(Some(r), "resourceId");

        if (rtype != "nam" && rtype != "ir") || id.is_empty() || !json_text(Some(r), "filePath").is_empty() {
            continue;
        }

        let list = resources.get(&rtype).map(|v| v.as_slice()).unwrap_or(&[]);
        // As ClientState::find_library_resource: an exact id, else its "__" suffix alias.
        let existing = list.iter().find(|x| x.id == id).or_else(|| {
            id.rfind("__").and_then(|i| {
                let suffix = &id[i + 2..];
                let tail = format!("__{suffix}");
                list.iter().find(|x| x.id == suffix || x.id.ends_with(&tail))
            })
        });

        if existing.is_some_and(|x| !x.file_missing) {
            continue;
        }

        let source = r.get("source");
        let provider = json_text(source, "provider");
        let provider_key = json_text(source, "providerKey");
        let hash = {
            let h = json_text(source, "contentHash");

            if h.is_empty() { json_text(source, "hash") } else { h }
        };
        let matched = list.iter().filter(|x| !x.file_missing).any(|x| {
            (!provider.is_empty()
                && !provider_key.is_empty()
                && x.provider == provider
                && x.provider_key == provider_key)
                || (!hash.is_empty() && x.content_hash == hash)
        });

        if matched {
            continue;
        }

        let name = {
            let n = json_text(source, "name");

            if !n.is_empty() {
                n
            } else {
                existing.map(|x| x.name.clone()).unwrap_or_else(|| id.clone())
            }
        };
        let found = MissingResource {
            resource_type: rtype,
            name,
            provider,
            model_id: {
                let m = json_text(source, "modelId");

                if m.is_empty() { provider_key.clone() } else { m }
            },
            provider_key,
            tone_id: json_text(source, "toneId"),
            category: json_text(source, "category"),
            creator: json_text(source, "creatorName"),
            id,
        };

        // A scene may name the model without its source: take each detail from whichever copy has it.
        if let Some(prev) = out
            .iter_mut()
            .find(|m| m.resource_type == found.resource_type && m.id == found.id)
        {
            if prev.name == prev.id {
                prev.name = found.name;
            }

            for (dst, src) in [
                (&mut prev.provider, found.provider),
                (&mut prev.provider_key, found.provider_key),
                (&mut prev.tone_id, found.tone_id),
                (&mut prev.model_id, found.model_id),
                (&mut prev.category, found.category),
                (&mut prev.creator, found.creator),
            ] {
                if dst.is_empty() {
                    *dst = src;
                }
            }
        } else {
            out.push(found);
        }
    }

    out
}

// ── Resource slot categories (WebView resourceContext.ts + resourceBrowser/helpers.ts) ──

/// Whether an IR Cabinet sits up- or downstream of `node_id`: a NAM Amp then plays as an amp, not a full rig.
pub fn has_cab_ir_in_same_path(graph: &crate::model::SignalGraph, node_id: &str) -> bool {
    if graph.find_node(node_id).is_none() {
        return false;
    }

    let is_cab = |id: &str| {
        graph
            .find_node(id)
            .is_some_and(|n| n.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB))
    };

    for downstream in [true, false] {
        let mut seen: HashSet<&str> = HashSet::from([node_id]);
        let mut queue: Vec<&str> = vec![node_id];

        while let Some(cur) = queue.pop() {
            for e in &graph.edges {
                let (from, to) = if downstream { (&e.from, &e.to) } else { (&e.to, &e.from) };

                if from == cur && seen.insert(to.as_str()) {
                    if is_cab(to) {
                        return true;
                    }

                    queue.push(to.as_str());
                }
            }
        }
    }

    false
}

/// The library category a resource slot browses and steps through: "pedal", "amp" or "full-rig"
/// for NAM nodes, "cab" or "reverb" for IR slots; None where any resource fits.
pub fn resource_slot_category_hint(
    graph: &crate::model::SignalGraph,
    node: &crate::model::GraphNode,
    node_category: &str,
    resource_type: &str,
) -> Option<&'static str> {
    if resource_type == "nam" {
        if node.node_type.eq_ignore_ascii_case(crate::model::GUID_NAM_PEDAL) {
            return Some("pedal");
        }

        if node.node_type.eq_ignore_ascii_case(crate::model::GUID_NAM_AMP) {
            return Some(if has_cab_ir_in_same_path(graph, &node.id) {
                "amp"
            } else {
                "full-rig"
            });
        }

        return None;
    }

    if resource_type == "ir" {
        return match node_category.to_ascii_lowercase().as_str() {
            "reverb" => Some("reverb"),
            "cab" => Some("cab"),
            _ => None,
        };
    }

    None
}

/// Whether a resource's category answers a slot's hint, by the WebView's fuzzy rules.
pub fn category_matches_hint(category: &str, hint: &str) -> bool {
    let c = category.trim().to_ascii_lowercase();
    let h = if hint.eq_ignore_ascii_case("ir") {
        "cab".to_string()
    } else {
        hint.trim().to_ascii_lowercase()
    };

    if c.is_empty() || h.is_empty() {
        return false;
    }

    c == h
        || match h.as_str() {
            "pedal" => c.contains("pedal"),
            "full-rig" => c.contains("full-rig") || c.contains("full rig") || c.contains("fullrig"),
            "amp" => c.contains("amp") && !c.contains("full"),
            "cab" => c.contains("cab"),
            "reverb" => c.contains("reverb"),
            _ => false,
        }
}

/// The category a slot opens on: its hint, unless the loaded resource sits in another category,
/// which then wins so the loaded item stays in view. "all" when nothing matches.
pub fn resource_slot_category(list: &[crate::model::LibraryResource], hint: Option<&str>, current_id: &str) -> String {
    let Some(hint) = hint else { return "all".to_string() };
    let current_cat = list
        .iter()
        .find(|r| r.id == current_id)
        .map(|r| r.category.trim())
        .unwrap_or("");

    if !current_cat.is_empty() && !category_matches_hint(current_cat, hint) {
        return current_cat.to_string();
    }

    if list.iter().any(|r| category_matches_hint(&r.category, hint)) {
        hint.to_string()
    } else {
        "all".to_string()
    }
}

/// Whether `r` is in the picker category `cat` ("all", a hint, or an exact category name).
pub fn in_resource_category(r: &crate::model::LibraryResource, cat: &str) -> bool {
    cat.is_empty()
        || cat == "all"
        || r.category.trim().eq_ignore_ascii_case(cat)
        || category_matches_hint(&r.category, cat)
}

/// The resources prev/next step through on a slot: its category's, or every one if that is empty.
pub fn resource_slot_nav_list<'a>(
    list: &'a [crate::model::LibraryResource],
    hint: Option<&str>,
    current_id: &str,
) -> Vec<&'a crate::model::LibraryResource> {
    let cat = resource_slot_category(list, hint, current_id);
    let filtered: Vec<_> = list.iter().filter(|r| in_resource_category(r, &cat)).collect();

    if filtered.is_empty() {
        list.iter().collect()
    } else {
        filtered
    }
}

#[cfg(test)]
mod scale_guide_playback_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_press_just_after_play_counts_as_busy_until_the_engine_answers() {
        let mut sg = ScaleGuideState::default();
        assert!(!sg.play_busy());
        sg.play_requested_at = Some(Instant::now());
        assert!(sg.play_busy());
        sg.play_requested_at = Instant::now().checked_sub(Duration::from_millis(700));
        assert!(!sg.play_busy());
    }

    #[test]
    fn only_the_note_in_its_window_sounds() {
        let mut sg = ScaleGuideState::default();
        sg.playing = true;
        sg.play_notes = vec![
            ScaleGuideTimedNote {
                string: 0,
                fret: 3,
                start_ms: 0.0,
                length_ms: 600_000.0,
                step: 0,
                chord: -1,
            },
            ScaleGuideTimedNote {
                string: 1,
                fret: 5,
                start_ms: 600_000.0,
                length_ms: 1000.0,
                step: 1,
                chord: -1,
            },
        ];
        sg.play_notes_at = Some(Instant::now());
        assert!(sg.note_sounding(0, 3));
        assert!(sg.step_sounding(0));
        assert!(!sg.note_sounding(1, 5));
        assert!(!sg.step_sounding(1));
        assert!(!sg.note_sounding(0, 4));
        sg.clear_playback();
        assert!(!sg.note_sounding(0, 3));
        assert!(!sg.play_busy());
    }

    #[test]
    fn playback_chord_advances_ahead_of_each_bar_and_ignores_untagged_notes() {
        let mut sg = ScaleGuideState::default();
        sg.playing = true;
        sg.play_delay_ms = 200.0;
        sg.play_notes = vec![
            ScaleGuideTimedNote {
                string: 0,
                fret: 5,
                start_ms: 0.0,
                length_ms: 250.0,
                step: 0,
                chord: 0,
            },
            ScaleGuideTimedNote {
                string: 1,
                fret: 7,
                start_ms: 500.0,
                length_ms: 250.0,
                step: 1,
                chord: 1,
            },
            ScaleGuideTimedNote {
                string: 2,
                fret: 5,
                start_ms: 1000.0,
                length_ms: 250.0,
                step: 2,
                chord: 2,
            },
        ];

        assert_eq!(sg.playback_chord_at(0.0), None);
        assert_eq!(sg.playback_chord_at(119.0), None);
        assert_eq!(sg.playback_chord_at(120.0), Some(0));
        assert_eq!(sg.playback_chord_at(619.0), Some(0));
        assert_eq!(sg.playback_chord_at(620.0), Some(1));
        assert_eq!(sg.playback_chord_at(1120.0), Some(2));

        sg.play_last_chord = Some(2);
        sg.clear_playback();
        assert_eq!(sg.play_last_chord, None);
    }

    #[test]
    fn listen_defaults_and_pitch_class_parsing() {
        let sg = ScaleGuideState::default();
        assert!(sg.listen_enabled, "Scale Guide listen should be on by default");
        assert!(
            sg.listen_all_positions,
            "Listen should highlight all matching notes by default"
        );

        assert_eq!(parse_pitch_class("C"), Some(0));
        assert_eq!(parse_pitch_class("C#/Db"), Some(1));
        assert_eq!(parse_pitch_class("D#/Eb"), Some(3));
        assert_eq!(parse_pitch_class("E"), Some(4));
        assert_eq!(parse_pitch_class("F#/Gb"), Some(6));
        assert_eq!(parse_pitch_class("F♯"), Some(6));
        assert_eq!(parse_pitch_class("G#/Ab"), Some(8));
        assert_eq!(parse_pitch_class("A#/Bb"), Some(10));
        assert_eq!(parse_pitch_class("B♭"), Some(10));
        assert_eq!(parse_pitch_class(""), None);
    }
}

#[cfg(test)]
mod resource_category_tests {
    use super::*;
    use crate::model::{GUID_IR_CAB, GUID_NAM_AMP, GUID_NAM_PEDAL, GraphEdge, GraphNode, LibraryResource, SignalGraph};

    fn res(id: &str, cat: &str) -> LibraryResource {
        LibraryResource {
            id: id.into(),
            category: cat.into(),
            ..Default::default()
        }
    }
    fn node(id: &str, ty: &str) -> GraphNode {
        GraphNode {
            id: id.into(),
            node_type: ty.into(),
            ..Default::default()
        }
    }
    fn edge(a: &str, b: &str) -> GraphEdge {
        GraphEdge {
            from: a.into(),
            to: b.into(),
            from_port: 0,
            to_port: 0,
        }
    }

    #[test]
    fn a_nam_amp_is_a_full_rig_without_a_cab_in_its_path() {
        let mut g = SignalGraph {
            nodes: vec![
                node("amp", GUID_NAM_AMP),
                node("cab", GUID_IR_CAB),
                node("fx", GUID_NAM_PEDAL),
            ],
            edges: vec![],
        };
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[0].clone(), "amp", "nam"),
            Some("full-rig")
        );
        g.edges.push(edge("amp", "cab"));
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[0].clone(), "amp", "nam"),
            Some("amp")
        );
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[2].clone(), "drive", "nam"),
            Some("pedal")
        );
        assert_eq!(
            resource_slot_category_hint(&g, &g.nodes[1].clone(), "cab", "ir"),
            Some("cab")
        );
    }

    #[test]
    fn prev_next_steps_through_the_slots_category() {
        let list = vec![
            res("a", "amp"),
            res("p", "pedal"),
            res("f", "full-rig"),
            res("b", "Amp"),
        ];
        let ids = |v: Vec<&LibraryResource>| v.into_iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(resource_slot_nav_list(&list, Some("amp"), "a")), ["a", "b"]);
        // A loaded resource from another category keeps its own category in view.
        assert_eq!(ids(resource_slot_nav_list(&list, Some("amp"), "p")), ["p"]);
        assert_eq!(ids(resource_slot_nav_list(&list, None, "a")).len(), 4);
        // Nothing in the hinted category: every resource.
        assert_eq!(ids(resource_slot_nav_list(&list, Some("reverb"), "")).len(), 4);
    }
}

#[cfg(test)]
mod missing_resource_tests {
    use super::*;
    use crate::model::LibraryResource;
    use serde_json::json;

    #[test]
    fn names_lost_models_once_and_skips_ones_found_by_source() {
        let raw = json!({
            "signalGraph": { "nodes": [
                { "id": "amp", "resources": [{ "resourceType": "nam", "resourceId": "tone3000:9",
                    "source": { "provider": "tone3000", "providerKey": "9", "toneId": "4", "modelId": "9", "name": "Plexi" } }] },
                { "id": "cab", "resources": [{ "resourceType": "ir", "resourceId": "ir-1", "source": { "contentHash": "abc" } }] },
                { "id": "file", "resources": [{ "resourceType": "nam", "resourceId": "x", "filePath": "C:/x.nam" }] },
            ]},
            "scenes": [{ "signalGraph": { "nodes": [
                { "id": "amp", "resources": [{ "resourceType": "nam", "resourceId": "tone3000:9" }] },
            ]}}],
        });
        let mut lib: HashMap<String, Vec<LibraryResource>> = HashMap::new();
        lib.insert(
            "ir".into(),
            vec![LibraryResource {
                id: "other".into(),
                content_hash: "abc".into(),
                ..Default::default()
            }],
        );
        let missing = find_missing_resources(&raw, &lib);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].name, "Plexi");
        assert!(missing[0].fetchable());

        // In the library again: nothing missing.
        lib.insert(
            "nam".into(),
            vec![LibraryResource {
                id: "tone3000:9".into(),
                ..Default::default()
            }],
        );
        assert!(find_missing_resources(&raw, &lib).is_empty());
    }
}

#[cfg(test)]
mod tone3000_import_tests {
    use super::*;

    #[test]
    fn import_request_matches_the_web_ui_shape() {
        let tone = Tone3000Tone {
            id: "42".into(),
            title: "Plexi Crunch".into(),
            creator: "someone".into(),
            gear: "amp".into(),
            license: "CC BY".into(),
            thumbnail_url: "https://img/x.png".into(),
            ..Default::default()
        };
        let model = Tone3000Model {
            id: "7".into(),
            name: "Gain 5 / bright".into(),
            download_url: "https://dl/7".into(),
            architecture: "standard".into(),
            ..Default::default()
        };
        let req = tone3000_import_request(&tone, &model, "nam", "r1");
        assert_eq!(req["name"], "Plexi Crunch - Gain 5 / bright");
        assert_eq!(req["fileName"], "Gain-5-bright.nam");
        assert_eq!(req["subfolder"], "amp/Plexi-Crunch");
        assert_eq!(req["resourceId"], "tone3000:7");
        assert_eq!(req["metadata"]["licence"], "cc-by");
        assert_eq!(req["metadata"]["captureScope"], "amp");
        assert_eq!(req["metadata"]["groupId"], "42");
        assert_eq!(req["metadata"]["sourceUrl"], "https://www.tone3000.com/tones/42");
    }
}

/// Which community items and packs are installed, by the web UI's rules
/// (toneSharingPanel/presetLinks.ts `buildInstalledToneSharingLookup`): an install record's
/// `packId` names a pack and a `tone-sharing-api:item:<id>` record an item; a preset's
/// `toneSharingOrigin` names its item and the pack it came in.
#[derive(Clone, Debug, Default)]
pub struct InstalledToneSharing {
    pub item_ids: HashSet<String>,
    pub pack_ids: HashSet<String>,
}

const INSTALLED_ITEM_PREFIX: &str = "tone-sharing-api:item:";

impl InstalledToneSharing {
    pub fn build(installed_packs: Option<&serde_json::Value>, presets: &[crate::model::PresetSummary]) -> Self {
        let mut out = Self::default();

        for record in installed_packs.and_then(|v| v.as_array()).into_iter().flatten() {
            let pack_id = record
                .get("packId")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .unwrap_or("");

            if !pack_id.is_empty() {
                out.pack_ids.insert(pack_id.to_string());
            }

            let id = record.get("id").and_then(|x| x.as_str()).unwrap_or("");

            if record.get("source").and_then(|x| x.as_str()) == Some("toneSharingApi") {
                if let Some(item_id) = id
                    .strip_prefix(INSTALLED_ITEM_PREFIX)
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                {
                    out.item_ids.insert(item_id.to_string());
                }
            }
        }

        for preset in presets {
            if !preset.tone_sharing_item_id.is_empty() {
                out.item_ids.insert(preset.tone_sharing_item_id.clone());
            }

            if !preset.tone_sharing_pack_id.is_empty() {
                out.pack_ids.insert(preset.tone_sharing_pack_id.clone());
            }
        }

        out
    }

    /// Whether a feed entry (kind "pack", else an item) is installed.
    pub fn contains(&self, kind: &str, id: &str) -> bool {
        if kind.eq_ignore_ascii_case("pack") {
            self.pack_ids.contains(id)
        } else {
            self.item_ids.contains(id)
        }
    }
}

#[cfg(test)]
mod installed_tone_sharing_tests {
    use super::*;
    use crate::model::PresetSummary;

    #[test]
    fn matches_records_and_preset_origins_like_the_web_ui() {
        let records = serde_json::json!([
            { "id": "tone-sharing-api:item:abc", "source": "toneSharingApi" },
            { "id": "tone-sharing-api:pack:p1", "packId": "p1", "source": "toneSharingApi" },
            { "id": "tone-sharing-api:item:old", "source": "legacy" }
        ]);
        let presets = vec![PresetSummary {
            id: "u1".into(),
            tone_sharing_item_id: "fromPreset".into(),
            tone_sharing_pack_id: "p2".into(),
            ..Default::default()
        }];
        let lookup = InstalledToneSharing::build(Some(&records), &presets);
        assert!(lookup.contains("preset", "abc"));
        assert!(lookup.contains("item", "fromPreset"));
        assert!(lookup.contains("pack", "p1"));
        assert!(lookup.contains("Pack", "p2"));
        assert!(
            !lookup.contains("preset", "old"),
            "only a Tone Sharing API record names an item"
        );
        assert!(
            !lookup.contains("preset", "tone-sharing-api:item:abc"),
            "the record id is not the item id"
        );
        assert!(!lookup.contains("preset", "p1"), "a pack id is not an item id");
    }
}
