use super::*;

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
    if !open_frequency.is_finite() || open_frequency <= 0.0 || !frequency.is_finite() || frequency <= 0.0 {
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

    if !frequency.is_finite() || frequency <= 0.0 || !reference_hz.is_finite() || reference_hz <= 0.0 {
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
        if !detected || !frequency.is_finite() || frequency <= 0.0 {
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

        if let Some(idx) = self.current_index
            && let Some(open_hz) = self.strings.get(idx).map(|s| s.open_frequency)
        {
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

                    if fr.fret > 0
                        && let Some(st) = self.strings.get_mut(idx)
                    {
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

                    self.measurement = Some(m);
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
