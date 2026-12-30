use super::*;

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
    /// Bars as the engine counted them; 0 when the take has none stored.
    pub bars: i32,
    /// Length of the whole recording; 0 when the take only stores its trimmed length.
    pub full_duration_sec: f64,
    /// Whether the click plays with the take; None for a take saved without it (it plays).
    pub click_enabled: Option<bool>,
    pub beat_pattern: String,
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

/// Seconds as "1:24".
pub fn clock(seconds: i32) -> String {
    format!("{}:{:02}", seconds.max(0) / 60, seconds.max(0) % 60)
}

/// Auto Record, as the engine reports it (`autoRecordState`): the last minutes of dry guitar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutoRecordState {
    /// The standalone app, with the Riff Library on.
    pub available: bool,
    pub enabled: bool,
    /// The length chosen.
    pub seconds: i32,
    /// How much is held, and how much of it is the last thing played.
    pub filled_seconds: i32,
    pub performance_seconds: i32,
    /// The whole bars Keep and Continue would save of that.
    pub performance_bars: i32,
}

impl AutoRecordState {
    pub fn on(&self) -> bool {
        self.available && self.enabled
    }

    pub fn can_keep(&self) -> bool {
        self.on() && self.filled_seconds >= 1
    }

    pub fn can_save_bars(&self) -> bool {
        self.on() && self.performance_bars >= 1
    }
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
    pub captured_samples: f64,
    pub sample_rate: f64,
    /// Samples from the take's start to its first bar line, as the engine reports when it starts.
    pub bar_align_offset: f64,
    /// The beat pattern saved with the take being edited.
    pub beat_pattern: String,
    /// The user moved a trim marker, so a save carries the trim.
    pub trim_dirty: bool,
    /// When this take's preview began, while it plays.
    pub preview_at: Option<std::time::Instant>,
    /// The start marker it plays from.
    pub preview_from: f64,
    /// A recording or import (true) just finished, for the app to offer saving it.
    pub new_take: Option<bool>,
    /// The new take is Auto Record's, for New Riff to open on.
    pub from_auto_record: bool,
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
            captured_samples: 0.0,
            sample_rate: 0.0,
            bar_align_offset: 0.0,
            beat_pattern: String::new(),
            trim_dirty: false,
            preview_at: None,
            preview_from: 0.0,
            new_take: None,
            from_auto_record: false,
        }
    }
}

/// The shortest window the trim markers may describe, as a share of the take.
pub const MIN_TRIM_SPAN_RATIO: f64 = 0.001;

impl RiffTake {
    /// Length of the whole recording behind the take, trimmed or not.
    pub fn recording_sec(&self) -> f64 {
        if self.full_duration_sec > 0.0 {
            self.full_duration_sec
        } else {
            self.duration_sec.max(0.0) / (self.trim_end_ratio - self.trim_start_ratio).max(MIN_TRIM_SPAN_RATIO)
        }
    }
}

impl RiffItem {
    /// The take the row shows and plays: the preferred one, or the first.
    pub fn preferred_take(&self) -> Option<&RiffTake> {
        self.takes
            .iter()
            .find(|t| !self.preferred_take_id.is_empty() && t.id == self.preferred_take_id)
            .or_else(|| self.takes.first())
    }
}

impl RiffCaptureState {
    /// Back to no take, with the player's count-in.
    pub fn forget_take(&mut self) {
        *self = Self {
            count_in_bars: self.count_in_bars,
            ..Default::default()
        };
    }

    /// Whether an engine preview id is this take's.
    pub fn is_preview_of(&self, id: &str) -> bool {
        !id.is_empty() && (id == self.take_id || id == self.editing_take_id || id == "captured-take")
    }

    /// Fills the editor from a library take, before its audio arrives.
    pub fn edit_take(&mut self, riff_id: &str, take: Option<&RiffTake>) {
        *self = Self {
            editing_riff_id: riff_id.to_string(),
            count_in_bars: self.count_in_bars,
            ..Self::default()
        };

        if let Some(t) = take {
            self.editing_take_id = t.id.clone();
            self.tempo_bpm = t.tempo_bpm;
            self.time_sig_num = t.time_sig_num.max(1);
            self.time_sig_den = t.time_sig_den.max(1);
            self.bars = t.bars.max(1);
            self.click_enabled = t.click_enabled.unwrap_or(true);
            self.beat_pattern = t.beat_pattern.clone();
            self.start_ratio = t.trim_start_ratio;
            self.end_ratio = t.trim_end_ratio;
            self.full_duration_sec = t.recording_sec();
        }
    }

    /// Moves the trim markers, keeping their order and the shortest span.
    pub fn set_trim(&mut self, start: f64, end: f64) {
        let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
        self.start_ratio = lo.clamp(0.0, 1.0 - MIN_TRIM_SPAN_RATIO);
        self.end_ratio = hi.clamp(self.start_ratio + MIN_TRIM_SPAN_RATIO, 1.0);
        self.trim_dirty = true;
    }

    pub fn is_trimmed(&self) -> bool {
        self.start_ratio > 1e-6 || self.end_ratio < 1.0 - 1e-6
    }

    pub fn trim_sec(&self) -> f64 {
        (self.full_duration_sec * (self.end_ratio - self.start_ratio)).max(0.0)
    }

    /// Bars in the trimmed window at the take's tempo and meter, as the engine counts them.
    pub fn trim_bars(&self) -> i32 {
        if self.trim_sec() <= 0.0 {
            return self.bars.max(1);
        }

        riff_bars(self.trim_sec(), self.tempo_bpm, self.time_sig_num, self.time_sig_den)
    }
}

/// Bars in `sec` at a tempo and meter, at least one.
pub fn riff_bars(sec: f64, bpm: f64, num: i32, den: i32) -> i32 {
    let bar_sec = (60.0 / bpm.max(1.0)) * (4.0 / den.max(1) as f64) * num.max(1) as f64;
    ((sec / bar_sec).round() as i32).max(1)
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

/// The pad counts to choose from.
pub const SETLIST_PAD_COUNTS: [usize; 3] = [4, 6, 8];

/// How many pads a setlist shows: the count chosen, else the fewest that show all its presets
/// (`setlistPads/model.ts` setlistPadCount).
pub fn setlist_pad_count(chosen: Option<usize>, slots: &[String]) -> usize {
    let used = last_filled_slot(slots);
    let [.., most] = SETLIST_PAD_COUNTS;
    let fits = SETLIST_PAD_COUNTS.into_iter().find(|count| *count >= used);
    chosen
        .filter(|count| SETLIST_PAD_COUNTS.contains(count))
        .or(fits)
        .unwrap_or(most)
}

/// The slots up to the last with a preset.
pub fn last_filled_slot(slots: &[String]) -> usize {
    slots
        .iter()
        .rposition(|id| !id.trim().is_empty())
        .map_or(0, |at| at + 1)
}

#[derive(Clone, Debug)]
pub struct SetlistsState {
    pub banks: Vec<SetlistBank>,
    pub active_setlist_id: String,
    pub cursor_index: i32,
    /// The pad count the player chose. `pads_shown` is how many there are.
    pub pad_count: Option<usize>,
    pub effects_mode: bool,
    pub effect_pad_nodes: Vec<String>,
    pub effect_assignments: HashMap<String, Vec<EffectPadAssignment>>, // keyed by presetId
}

impl SetlistsState {
    /// The setlist on show: the active one, else the first.
    pub fn current_bank(&self) -> Option<&SetlistBank> {
        let active = self.banks.iter().find(|b| b.id == self.active_setlist_id);
        active.or_else(|| self.banks.first())
    }

    pub fn pads_shown(&self) -> usize {
        let slots = self.current_bank().map(|b| b.slots.as_slice()).unwrap_or_default();
        setlist_pad_count(self.pad_count, slots)
    }
}

impl Default for SetlistsState {
    fn default() -> Self {
        Self {
            banks: Vec::new(),
            active_setlist_id: String::new(),
            cursor_index: -1,
            pad_count: None,
            effects_mode: false,
            effect_pad_nodes: vec![String::new(); 8],
            effect_assignments: HashMap::new(),
        }
    }
}
