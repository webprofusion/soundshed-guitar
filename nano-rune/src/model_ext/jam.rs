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
}

impl AutoRecordState {
    pub fn on(&self) -> bool {
        self.available && self.enabled
    }

    pub fn can_keep(&self) -> bool {
        self.on() && self.filled_seconds >= 1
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
    /// Effective string count resolved by the engine in the latest `scaleGuideView` (`view.arpeggio.strings`),
    /// kept separate from persisted `arpeggio_strings` so `appSettings` syncing `0` never clears the highlight.
    pub arpeggio_view_strings: i32,
    pub arpeggio_slides: bool,
    pub arpeggio_string_choices: Vec<i32>,
    pub keys: Vec<String>,
    pub scales: Vec<(String, String)>,                         // (id, name)
    pub chords: Vec<(String, String)>,                         // (id, name)
    pub progressions: Vec<(String, String, Vec<String>)>,      // (id, name, numerals)
    pub user_progressions: Vec<(String, String, Vec<String>)>, // (id, name, chords)
    pub tunings: Vec<(String, String, String)>,                // (id, name, instrument)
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
    /// The input level (dB) and chroma of each reading since the last poll.
    pub chroma_readings: Vec<(f32, [f32; 12])>,
    pub heard_chord: String,
    /// The heard chord's root pitch class and the engine's chord id ("m", "maj7"), for opening it.
    pub heard_chord_root: Option<i32>,
    pub heard_chord_id: String,
    pub heard_chord_ringing: bool,
    /// The names of the chords before `heard_chord`, newest first.
    pub heard_recent_chords: Vec<String>,
    pub heard_key: String,
    pub heard_key_tonic: Option<i32>,
    pub heard_key_minor: bool,
    pub heard_key_scale: String,
    pub heard_key_scale_name: String,
    pub heard_key_alt: String,
    /// Last heard single note (pitch class 0..11, midi, note label, timestamp) for stable neck highlighting.
    pub last_heard_note: Option<(usize, i32, String, std::time::Instant)>,
    /// The last reading's note (MIDI), None when it had none: a note counts once it reads the same twice.
    pub last_note_reading: Option<i32>,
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
            arpeggio_view_strings: 0,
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
            // The engine's catalog brings them.
            progressions: Vec::new(),
            user_progressions: Vec::new(),
            tunings: vec![
                ("standard".into(), tr("app.eStandard").into(), "guitar".into()),
                ("drop_d".into(), tr("app.dropD").into(), "guitar".into()),
                ("eb_standard".into(), tr("app.ebStandard").into(), "guitar".into()),
                ("d_standard".into(), tr("app.dStandard").into(), "guitar".into()),
                ("drop_c".into(), tr("app.dropC").into(), "guitar".into()),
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
            chroma_readings: Vec::new(),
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
            last_note_reading: None,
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
