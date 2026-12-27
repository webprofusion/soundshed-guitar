//! Hears a chord of the Scale Guide's progression being strummed and moves on to the next one
//! (`core/ui/ts/scaleGuide/listen.ts`).

use super::*;
use crate::model_ext::ScaleGuideToneInfo;

/// Readings in a row that must be clean before a chord counts (about 130 ms).
const HOLD: u32 = 3;
/// Readings after a chord in which no new strum is looked for.
const REARM: u32 = 8;
/// A jump in level that is a fresh strum, and the level below which nothing is.
const JUMP_DB: f32 = 3.0;
const QUIET_DB: f32 = -50.0;
/// Readings of sound without a chord landing before the ear asks for less.
const STRUGGLE: u32 = 90;

/// Follows the strums: a chord counts once per strum, and the more land the closer it listens.
pub struct ChordEar {
    levels: Vec<f32>,
    armed: bool,
    held: u32,
    rearm_wait: u32,
    tightness: f32,
    struggle: u32,
}

impl Default for ChordEar {
    fn default() -> Self {
        Self {
            levels: Vec::new(),
            armed: true,
            held: 0,
            rearm_wait: 0,
            tightness: 0.5,
            struggle: 0,
        }
    }
}

impl ChordEar {
    /// Whether the chroma is this chord: its tones hold most of it, and each one sounds. A plain
    /// fifth may be missing.
    fn rings(&self, chroma: &[f32; 12], tones: &[ScaleGuideToneInfo]) -> bool {
        let total: f32 = chroma.iter().sum();

        if total <= 0.0 || tones.is_empty() {
            return false;
        }

        let mut classes: Vec<usize> = tones.iter().map(|t| t.pitch_class.rem_euclid(12) as usize).collect();
        classes.sort_unstable();
        classes.dedup();
        let share: f32 = classes.iter().map(|pc| chroma[*pc] / total).sum();
        let each = 0.03 + 0.04 * self.tightness;
        let may_lack_fifth = classes.len() > 2;
        share >= 0.6 + 0.2 * self.tightness
            && tones.iter().all(|t| {
                chroma[t.pitch_class.rem_euclid(12) as usize] / total >= each || (may_lack_fifth && t.interval == "5")
            })
    }

    /// Takes one reading; true when it completes a clean strum of the chord.
    pub fn push(&mut self, level_db: f32, chroma: &[f32; 12], tones: &[ScaleGuideToneInfo]) -> bool {
        // The engine sends an all-zero chroma while the guitar is silent (ListenAnalysis.h ListenGate).
        let loud = chroma.iter().any(|v| *v > 0.0);
        let clean = loud && self.rings(chroma, tones);
        self.levels.push(level_db);

        if self.levels.len() > 10 {
            self.levels.remove(0);
        }

        self.rearm_wait = self.rearm_wait.saturating_sub(1);
        let lowest = self.levels.iter().copied().fold(f32::INFINITY, f32::min);

        if self.rearm_wait == 0 && level_db > QUIET_DB && level_db - lowest >= JUMP_DB {
            self.armed = true;
        }

        self.held = if clean && self.armed { self.held + 1 } else { 0 };

        if self.held >= HOLD {
            self.held = 0;
            self.armed = false;
            // The quiet before this strum must not read as a jump while it still rings.
            self.levels = vec![level_db];
            self.rearm_wait = REARM;
            self.tightness = (self.tightness + 0.1).min(1.0);
            self.struggle = 0;
            return true;
        }

        if loud && !clean {
            self.struggle += 1;

            if self.struggle >= STRUGGLE {
                self.struggle = 0;
                self.tightness = (self.tightness - 0.2).max(0.0);
            }
        }

        false
    }
}

impl AppState {
    /// The rounds of the progression begun since it was picked or restarted, from 1.
    pub fn scale_guide_round(&self) -> u32 {
        self.jam_ui.sg_rounds_done + 1
    }

    pub fn restart_scale_guide_round(&mut self) {
        self.jam_ui.sg_rounds_done = 0;
    }

    /// Runs with each poll. True when a strummed chord moved the progression on.
    pub(super) fn follow_strummed_chords(&mut self) -> bool {
        let readings = std::mem::take(&mut self.client.ext.scale_guide.chroma_readings);
        let sg = &self.client.ext.scale_guide;

        if self.jam_ui.sg_round_of != sg.progression {
            self.jam_ui.sg_round_of = sg.progression.clone();
            self.jam_ui.sg_rounds_done = 0;
        }

        let steps = sg.progression_chords.len() as i32;

        if self.scale_guide_listen_sent != Some((true, true)) || sg.mode != "chord" || steps == 0 {
            self.jam_ui.chord_ear = ChordEar::default();
            return false;
        }

        for (level_db, chroma) in readings {
            if !self.jam_ui.chord_ear.push(level_db, &chroma, &sg.tones) {
                continue;
            }

            let next = sg.progression_step + 1;

            if next >= steps {
                self.jam_ui.sg_rounds_done += 1;
            }

            // The rest were readings of the chord that has just been left.
            self.client.ext.scale_guide.progression_step = next.rem_euclid(steps);
            self.proto.scale_guide_view(&self.client.ext.scale_guide);
            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(pitch_class: i32, interval: &str) -> ScaleGuideToneInfo {
        ScaleGuideToneInfo {
            name: String::new(),
            interval: interval.into(),
            degree: 0,
            pitch_class,
            is_root: interval == "R",
        }
    }

    fn e_major() -> Vec<ScaleGuideToneInfo> {
        vec![tone(4, "R"), tone(8, "3"), tone(11, "5")]
    }

    fn chroma(classes: &[usize]) -> [f32; 12] {
        let mut c = [0.0; 12];

        for pc in classes {
            c[*pc] = 1.0;
        }

        c
    }

    #[test]
    fn a_chord_counts_once_for_each_strum() {
        let mut ear = ChordEar::default();
        let e = chroma(&[4, 8, 11]);
        let mut landed = |level: f32| ear.push(level, &e, &e_major());
        assert_eq!([landed(-20.0), landed(-20.0), landed(-20.0)], [false, false, true]);
        assert!((0..20).all(|_| !landed(-22.0)));
        // Strummed again.
        landed(-30.0);
        assert_eq!([landed(-18.0), landed(-18.0), landed(-18.0)], [false, false, true]);
    }

    #[test]
    fn another_chord_or_a_missing_third_does_not_ring() {
        let ear = ChordEar::default();
        assert!(ear.rings(&chroma(&[4, 8, 11]), &e_major()));
        assert!(ear.rings(&chroma(&[4, 8]), &e_major()));
        assert!(!ear.rings(&chroma(&[4, 11]), &e_major()));
        assert!(!ear.rings(&chroma(&[9, 0, 4]), &e_major()));
        assert!(!ear.rings(&chroma(&[]), &e_major()));
    }

    #[test]
    fn strums_walk_the_progression_and_count_its_rounds() {
        let mut s = AppState::for_tests();
        s.scale_guide_listen_sent = Some((true, true));
        let sg = &mut s.client.ext.scale_guide;
        sg.mode = "chord".into();
        sg.progression = "axis".into();
        sg.progression_chords = vec!["E".into(), "E".into()];
        sg.tones = e_major();
        let strum = |s: &mut AppState| {
            let e = chroma(&[4, 8, 11]);
            let quiet = std::iter::repeat_n((-60.0, [0.0; 12]), 10);
            s.client.ext.scale_guide.chroma_readings = quiet.chain([(-20.0, e); 3]).collect();
            s.follow_strummed_chords()
        };
        assert!(strum(&mut s));
        assert_eq!(
            (s.client.ext.scale_guide.progression_step, s.scale_guide_round()),
            (1, 1)
        );
        assert!(strum(&mut s));
        assert_eq!(
            (s.client.ext.scale_guide.progression_step, s.scale_guide_round()),
            (0, 2)
        );
        s.client.ext.scale_guide.progression = "blues".into();
        s.follow_strummed_chords();
        assert_eq!(s.scale_guide_round(), 1);
    }
}
