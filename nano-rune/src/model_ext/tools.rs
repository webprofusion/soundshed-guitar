use super::*;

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

        if let Some(last) = self.tap_times.last()
            && now.duration_since(*last).as_secs_f64() > 2.5
        {
            self.tap_times.clear();
        }

        self.tap_times.push(now);

        if self.tap_times.len() > 8 {
            self.tap_times.remove(0);
        }

        // Require 3 taps for stability (matches WebView metronome.ts)
        if self.tap_times.len() >= 3
            && let (Some(first), Some(last)) = (self.tap_times.first(), self.tap_times.last())
        {
            let total = last.duration_since(*first).as_secs_f64();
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
    /// How far into the metronome's bar the loop starts, in bars (0..1).
    pub click_bar: f64,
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
            click_bar: 0.0,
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
            pitch_semitones: p.pitch_st,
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
    /// Counts the tracks opened, so the same file opened again is told apart.
    pub file_generation: u64,
    pub title: String,
    pub duration_sec: f64,
    pub position_sec: f64,
    pub transport: String, // "stopped"|"playing"|"paused"
    pub waveform_peaks: Vec<f32>,
    pub waveform_peaks_r: Vec<f32>,
    pub speed: f64,
    /// Semitones, in tenths.
    pub pitch_st: f64,
    pub gain: f64,
    pub balance: f64,
    pub eq_enabled: bool,
    pub eq_bands_db: [f64; 4],
    pub eq_freqs: [f64; 4],
    pub eq_qs: [f64; 4],
    pub eq_low_shape: i32,  // 0 = Shelf, 1 = Bell
    pub eq_high_shape: i32, // 0 = Shelf, 1 = Bell
    /// The loop that plays; the others are only listed.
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
    pub smart_metro: SmartMetronomeState,
    pub tab_id: String,
    pub tab_file_name: String,
    pub tab_staves: String, // "tab" | "scoretab" | "score"
    pub tab_data_len: usize,
    pub tab_data_base64: String,
    pub tab_generation: u64,
    pub tab_tracks: Vec<String>,
    pub tab_track_idx: usize,
    /// The track a project's tablature was saved with, until the score it asked for arrives.
    pub tab_wanted_track: Option<usize>,
    /// The user opened a score, which the picked project does not have yet.
    pub tab_opened: bool,
    pub tab_webview_unavailable: bool,
    pub pending_tab_seek_sec: Option<f64>,
    pub pending_tab_play_pause: bool,                  // Space pressed on the page
    pub pending_tab_points: Option<serde_json::Value>, // the sync points as edited on the page
    pub tab_error: String,
    pub links: Vec<(String, String)>, // (title, url)
}

impl PracticeToolState {
    pub fn active_loop(&self) -> Option<&PracticeLoopItem> {
        self.saved_loops.get(self.active_loop_idx?)
    }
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
            file_generation: 0,
            title: String::new(),
            duration_sec: 0.0,
            position_sec: 0.0,
            transport: "stopped".to_string(),
            waveform_peaks: Vec::new(),
            waveform_peaks_r: Vec::new(),
            speed: 1.0,
            pitch_st: 0.0,
            gain: 1.0,
            balance: 0.0,
            eq_enabled: false,
            eq_bands_db: [0.0; 4],
            eq_freqs: [100.0, 400.0, 2000.0, 8000.0],
            eq_qs: [0.707, 1.0, 1.0, 0.707],
            eq_low_shape: 0,
            eq_high_shape: 0,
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
            smart_metro: SmartMetronomeState::default(),
            tab_id: String::new(),
            tab_file_name: String::new(),
            tab_staves: "tab".to_string(),
            tab_data_len: 0,
            tab_data_base64: String::new(),
            tab_generation: 0,
            tab_tracks: Vec::new(),
            tab_track_idx: 0,
            tab_wanted_track: None,
            tab_opened: false,
            tab_webview_unavailable: false,
            pending_tab_seek_sec: None,
            pending_tab_play_pause: false,
            pending_tab_points: None,
            tab_error: String::new(),
            links: Vec::new(),
        }
    }
}
