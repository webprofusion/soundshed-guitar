//! The parametric EQ's bands (the engine's `ParametricEQEffect.h`, the web UI's `eqBands.ts`): their
//! parameters, the filters each picks from, and the curve one draws.

use crate::i18n::{tr, tr_args};

/// The bands that always play. With more there is no room for every band's controls at once.
pub const STANDARD_BANDS: usize = 4;
pub const MAX_BANDS: usize = 8;
pub const BANDS_KEY: &str = "bands";
/// How many bands play, by the Bands parameter's value.
pub const BAND_COUNTS: [usize; 3] = [4, 6, 8];

/// The bands' colours on the curve and on their buttons (`eqBands.ts`).
pub const BAND_COLORS: [u32; MAX_BANDS] = [
    0xFFE8A838, 0xFF7ECF4A, 0xFF4AC8CF, 0xFFCF6AE8, 0xFFEC6A5E, 0xFF5E8CF0, 0xFFF082B4, 0xFFC8C85A,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    Bell,
    LowShelf,
    HighShelf,
    LowCut,
    HighCut,
    Notch,
}

impl BandKind {
    /// A cut and a notch have no gain to set.
    pub fn has_gain(self) -> bool {
        matches!(self, Self::Bell | Self::LowShelf | Self::HighShelf)
    }
}

pub struct EqBandSpec {
    pub short_label: &'static str,
    pub gain_key: &'static str,
    pub freq_key: &'static str,
    pub q_key: &'static str,
    /// The parameter that picks from `kinds`; none for a band that is always a bell.
    pub type_key: Option<&'static str>,
    pub kinds: &'static [BandKind],
    pub fmin: f64,
    pub fmax: f64,
    pub fdef: f64,
    pub qdef: f64,
}

const LOW_KINDS: &[BandKind] = &[BandKind::LowShelf, BandKind::Bell, BandKind::LowCut];
const MID_KINDS: &[BandKind] = &[BandKind::Bell];
const HIGH_KINDS: &[BandKind] = &[BandKind::HighShelf, BandKind::Bell, BandKind::HighCut];
const EXTRA_KINDS: &[BandKind] = &[
    BandKind::Bell,
    BandKind::LowShelf,
    BandKind::HighShelf,
    BandKind::LowCut,
    BandKind::HighCut,
    BandKind::Notch,
];

const fn band(
    short_label: &'static str,
    keys: [&'static str; 3],
    type_key: Option<&'static str>,
    kinds: &'static [BandKind],
    [fmin, fmax, fdef]: [f64; 3],
    qdef: f64,
) -> EqBandSpec {
    EqBandSpec {
        short_label,
        gain_key: keys[0],
        freq_key: keys[1],
        q_key: keys[2],
        type_key,
        kinds,
        fmin,
        fmax,
        fdef,
        qdef,
    }
}

pub const EQ_BANDS: [EqBandSpec; MAX_BANDS] = [
    band(
        "L",
        ["lowGain", "lowFreq", "lowQ"],
        Some("lowShape"),
        LOW_KINDS,
        [20.0, 500.0, 100.0],
        0.707,
    ),
    band(
        "LM",
        ["lowMidGain", "lowMidFreq", "lowMidQ"],
        None,
        MID_KINDS,
        [100.0, 2000.0, 400.0],
        1.0,
    ),
    band(
        "HM",
        ["highMidGain", "highMidFreq", "highMidQ"],
        None,
        MID_KINDS,
        [500.0, 8000.0, 2000.0],
        1.0,
    ),
    band(
        "H",
        ["highGain", "highFreq", "highQ"],
        Some("highShape"),
        HIGH_KINDS,
        [2000.0, 16_000.0, 8000.0],
        0.707,
    ),
    band(
        "5",
        ["band5Gain", "band5Freq", "band5Q"],
        Some("band5Type"),
        EXTRA_KINDS,
        [20.0, 20_000.0, 200.0],
        1.0,
    ),
    band(
        "6",
        ["band6Gain", "band6Freq", "band6Q"],
        Some("band6Type"),
        EXTRA_KINDS,
        [20.0, 20_000.0, 1000.0],
        1.0,
    ),
    band(
        "7",
        ["band7Gain", "band7Freq", "band7Q"],
        Some("band7Type"),
        EXTRA_KINDS,
        [20.0, 20_000.0, 4000.0],
        1.0,
    ),
    band(
        "8",
        ["band8Gain", "band8Freq", "band8Q"],
        Some("band8Type"),
        EXTRA_KINDS,
        [20.0, 20_000.0, 12_000.0],
        1.0,
    ),
];

/// The entry of `list` a choice's value lands on.
fn chosen<T: Copy>(list: &[T], value: f64) -> T {
    list[(value.round().max(0.0) as usize).min(list.len() - 1)]
}

pub fn band_count(value: f64) -> usize {
    chosen(&BAND_COUNTS, value)
}

pub fn band_kind(idx: usize, type_value: f64) -> BandKind {
    chosen(EQ_BANDS[idx].kinds, type_value)
}

pub fn band_label(idx: usize) -> String {
    match idx {
        0 => tr("common.low").to_string(),
        1 => tr("common.lowMid").to_string(),
        2 => tr("common.highMid").to_string(),
        3 => tr("common.high").to_string(),
        _ => tr_args("effects.bandNumber", &[("number", &(idx + 1).to_string())]),
    }
}

/// What a band's type is called: an outer band has one shelf, so its own is just "Shelf".
pub fn kind_label(idx: usize, kind: BandKind) -> &'static str {
    match kind {
        BandKind::Bell => tr("common.bell"),
        BandKind::LowShelf | BandKind::HighShelf if idx < STANDARD_BANDS => tr("common.shelf"),
        BandKind::LowShelf => tr("effects.lowShelf"),
        BandKind::HighShelf => tr("effects.highShelf"),
        BandKind::LowCut => tr("effects.lowCut"),
        BandKind::HighCut => tr("effects.highCut"),
        BandKind::Notch => tr("effects.notch"),
    }
}

/// The name of a type's curve picture, as the engine names it for its own pickers.
pub fn kind_icon(kind: BandKind) -> &'static str {
    match kind {
        BandKind::Bell => "eq-bell",
        BandKind::LowShelf => "eq-low-shelf",
        BandKind::HighShelf => "eq-high-shelf",
        BandKind::LowCut => "eq-low-cut",
        BandKind::HighCut => "eq-high-cut",
        BandKind::Notch => "eq-notch",
    }
}

/// The band a parameter belongs to, or none for one that is no band's.
pub fn band_of_param(key: &str) -> Option<usize> {
    EQ_BANDS
        .iter()
        .position(|b| b.gain_key == key || b.freq_key == key || b.q_key == key || b.type_key == Some(key))
}

/// What one band does at `freq_hz`, in dB: the engine's filters (`BiquadDesign.h`) at 48 kHz.
pub fn band_db(freq_hz: f64, fc: f64, gain_db: f64, q: f64, kind: BandKind) -> f64 {
    const SAMPLE_RATE: f64 = 48_000.0;

    if kind.has_gain() && gain_db.abs() < 0.01 {
        return 0.0;
    }

    let w0 = std::f64::consts::TAU * fc.clamp(10.0, SAMPLE_RATE * 0.49) / SAMPLE_RATE;
    let cos = w0.cos();
    let alpha = w0.sin() / (2.0 * q.max(0.05));
    let a = 10f64.powf(gain_db / 40.0);
    let shelf = 2.0 * a.sqrt() * alpha;

    let (b, d) = match kind {
        BandKind::Bell => (
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        ),
        BandKind::LowShelf => (
            [
                a * ((a + 1.0) - (a - 1.0) * cos + shelf),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - shelf),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + shelf,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - shelf,
            ],
        ),
        BandKind::HighShelf => (
            [
                a * ((a + 1.0) + (a - 1.0) * cos + shelf),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - shelf),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + shelf,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - shelf,
            ],
        ),
        BandKind::LowCut => (
            [(1.0 + cos) * 0.5, -(1.0 + cos), (1.0 + cos) * 0.5],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ),
        BandKind::HighCut => (
            [(1.0 - cos) * 0.5, 1.0 - cos, (1.0 - cos) * 0.5],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ),
        BandKind::Notch => ([1.0, -2.0 * cos, 1.0], [1.0 + alpha, -2.0 * cos, 1.0 - alpha]),
    };

    let w = std::f64::consts::TAU * freq_hz / SAMPLE_RATE;
    let power = |c: [f64; 3]| {
        let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
        let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
        re * re + im * im
    };
    10.0 * (power(b) / power(d)).max(1e-12).log10()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_1_SQRT_2;

    fn close(got: f64, want: f64, tolerance: f64) {
        assert!((got - want).abs() <= tolerance, "{got} dB, wanted {want}");
    }

    #[test]
    fn band_curves_are_the_engines_filters() {
        close(band_db(1000.0, 1000.0, 6.0, 1.0, BandKind::Bell), 6.0, 0.01);
        close(band_db(20.0, 400.0, 6.0, 0.707, BandKind::LowShelf), 6.0, 0.1);
        close(band_db(20_000.0, 2000.0, -6.0, 0.707, BandKind::HighShelf), -6.0, 0.1);
        // A cut is 3 dB down at its corner and falls 12 dB an octave; its Q lifts the corner.
        close(band_db(100.0, 100.0, 0.0, FRAC_1_SQRT_2, BandKind::LowCut), -3.01, 0.05);
        close(band_db(25.0, 100.0, 0.0, FRAC_1_SQRT_2, BandKind::LowCut), -24.1, 0.1);
        close(band_db(100.0, 100.0, 0.0, 2.0, BandKind::LowCut), 6.02, 0.05);
        close(
            band_db(2000.0, 500.0, 0.0, FRAC_1_SQRT_2, BandKind::HighCut),
            -24.3,
            0.3,
        );
        assert!(band_db(1000.0, 1000.0, 0.0, 1.0, BandKind::Notch) < -60.0);
        close(band_db(50.0, 1000.0, 0.0, 1.0, BandKind::Notch), 0.0, 0.1);
    }

    #[test]
    fn a_choice_past_its_list_is_the_last() {
        assert_eq!((band_count(0.0), band_count(1.0), band_count(9.0)), (4, 6, 8));
        assert_eq!(band_kind(0, 2.0), BandKind::LowCut);
        assert_eq!(band_kind(3, 0.0), BandKind::HighShelf);
        assert_eq!(band_kind(1, 2.0), BandKind::Bell);
        assert_eq!(band_kind(7, 5.0), BandKind::Notch);
    }

    #[test]
    fn a_parameter_knows_its_band() {
        assert_eq!(band_of_param("highMidQ"), Some(2));
        assert_eq!(band_of_param("band5Type"), Some(4));
        assert_eq!(band_of_param(BANDS_KEY), None);
    }
}
