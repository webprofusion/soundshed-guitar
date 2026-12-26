//! What the Practice Tool's controls do: the four faders, the loops and Jump Back.

use super::jam_ui::DeletedLoop;
use super::*;
use crate::model_ext::{PracticeLoopItem, PracticeLoopSettings, PracticeToolState, new_practice_loop_id};
use crate::ui_shared::{Fader, PRACTICE_BALANCE, PRACTICE_PITCH, PRACTICE_SPEED, PRACTICE_VOLUME};
use serde_json::json;

/// No loop is shorter.
pub const MIN_LOOP_SEC: f64 = 0.25;
/// A loop made without marking a section first.
const NEW_LOOP_SEC: f64 = 4.0;
/// Speed and pitch empty the engine's render-ahead, so a dragged slider sends once it rests.
const FADER_REST: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PracticeFader {
    Volume,
    Balance,
    Speed,
    Pitch,
}

impl PracticeFader {
    pub fn spec(self) -> &'static Fader {
        match self {
            Self::Volume => &PRACTICE_VOLUME,
            Self::Balance => &PRACTICE_BALANCE,
            Self::Speed => &PRACTICE_SPEED,
            Self::Pitch => &PRACTICE_PITCH,
        }
    }

    pub fn value(self, pt: &PracticeToolState) -> f64 {
        match self {
            Self::Volume => pt.gain,
            Self::Balance => pt.balance,
            Self::Speed => pt.speed,
            Self::Pitch => pt.pitch_st,
        }
    }

    /// The slider's place for a value: the default is always in the middle.
    pub fn position(self, value: f64) -> f32 {
        let f = self.spec();
        let at = if value <= f.default {
            (value - f.min) / (f.default - f.min) * 0.5
        } else {
            0.5 + (value - f.default) / (f.max - f.default) * 0.5
        };
        at.clamp(0.0, 1.0) as f32
    }

    pub fn value_at(self, position: f32) -> f64 {
        let f = self.spec();
        let at = (position as f64).clamp(0.0, 1.0);

        if at <= 0.5 {
            f.min + at * 2.0 * (f.default - f.min)
        } else {
            f.default + (at * 2.0 - 1.0) * (f.max - f.default)
        }
    }

    pub fn show(self, value: f64) -> String {
        match self {
            Self::Volume | Self::Speed => format!("{:.0}%", value * 100.0),
            Self::Balance => match (value * 100.0).round() as i32 {
                0 => "C".to_string(),
                pct if pct < 0 => format!("L{}", -pct),
                pct => format!("R{pct}"),
            },
            Self::Pitch if value > 0.0 => format!("+{value:.1} st"),
            Self::Pitch => format!("{value:.1} st"),
        }
    }

    /// Reads a typed value: "85", "85%", "-2.5 st", "L35", "C".
    pub fn parse(self, typed: &str) -> Option<f64> {
        let t = typed.trim().to_ascii_lowercase();

        if self == Self::Balance {
            if matches!(t.as_str(), "c" | "center" | "centre") {
                return Some(0.0);
            }

            for (side, sign) in [('l', -1.0), ('r', 1.0)] {
                if let Some(rest) = t.strip_prefix(side) {
                    return leading_number(rest.trim())
                        .filter(|n| *n >= 0.0)
                        .map(|n| sign * n / 100.0);
                }
            }

            return leading_number(&t).map(|n| if n.abs() > 1.0 { n / 100.0 } else { n });
        }

        let n = leading_number(&t)?;
        Some(if self == Self::Pitch { n } else { n / 100.0 })
    }

    /// The faders' own steps: a hundredth, or a tenth of a semitone.
    fn round(self, value: f64) -> f64 {
        let steps = if self == Self::Pitch { 10.0 } else { 100.0 };
        // Adding 0.0 turns -0.0 into 0.0.
        (self.spec().clamp(value) * steps).round() / steps + 0.0
    }
}

fn leading_number(text: &str) -> Option<f64> {
    let end = text
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && matches!(c, '+' | '-'))))
        .map_or(text.len(), |(i, _)| i);
    text[..end].parse::<f64>().ok().filter(|n| n.is_finite())
}

/// "Verse" as "Verse 1", or the first number no other loop has.
pub fn numbered_loop_name(base: &str, others: &[&str]) -> String {
    (1..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !others.iter().any(|o| o.trim() == name))
        .unwrap_or_default()
}

/// Keeps a section inside the track and at least `MIN_LOOP_SEC` long.
fn fit_section(a: f64, b: f64, duration: f64) -> (f64, f64) {
    let end = a.max(b).clamp(MIN_LOOP_SEC.min(duration), duration);
    let start = a.min(b).clamp(0.0, (end - MIN_LOOP_SEC).max(0.0));
    (start, end)
}

/// Where Jump Back goes: the last click, unless it lies outside the active loop; else the loop's
/// start, or the top of the track.
pub fn jump_back_target(clicked: Option<f64>, active: Option<(f64, f64)>) -> f64 {
    let fallback = active.map_or(0.0, |(start, _)| start);

    match (clicked, active) {
        (Some(at), Some((start, end))) if at < start || at >= end => fallback,
        (Some(at), _) => at,
        (None, _) => fallback,
    }
}

impl AppState {
    /// Moves a fader. `now` for a value that was typed or picked, false while a slider is dragged.
    pub fn set_practice_fader(&mut self, fader: PracticeFader, value: f64, now: bool) {
        let value = fader.round(value);
        let pt = &mut self.client.ext.practice;

        if fader.value(pt) == value && !now {
            return;
        }

        match fader {
            PracticeFader::Volume => {
                pt.gain = value;
                self.proto.set_practice_tool_gain(value);
            }
            PracticeFader::Balance => {
                pt.balance = value;
                self.proto.set_practice_tool_balance(value);
            }
            PracticeFader::Speed => {
                pt.speed = value;
                self.jam_ui.speed_moved_at = Some(Instant::now());
            }
            PracticeFader::Pitch => {
                pt.pitch_st = value;
                self.jam_ui.pitch_moved_at = Some(Instant::now());
            }
        }

        self.send_rested_practice_faders(now);
    }

    /// Sends a speed or pitch whose slider has rested, or at once.
    pub(super) fn send_rested_practice_faders(&mut self, now: bool) {
        let due = |at: &Option<Instant>| at.is_some_and(|t| now || t.elapsed() >= FADER_REST);

        if due(&self.jam_ui.speed_moved_at) {
            self.jam_ui.speed_moved_at = None;
            let ratio = self.client.ext.practice.speed;
            self.proto
                .practice_cmd("setPracticeToolSpeed", json!({ "ratio": ratio }));
        }

        if due(&self.jam_ui.pitch_moved_at) {
            self.jam_ui.pitch_moved_at = None;
            let semitones = self.client.ext.practice.pitch_st;
            self.proto
                .practice_cmd("setPracticeToolPitch", json!({ "semitones": semitones }));
        }
    }

    pub fn apply_practice_faders(&mut self, st: &PracticeLoopSettings) {
        self.set_practice_fader(PracticeFader::Volume, st.gain, true);
        self.set_practice_fader(PracticeFader::Balance, st.balance, true);
        self.set_practice_fader(PracticeFader::Speed, st.speed, true);
        self.set_practice_fader(PracticeFader::Pitch, st.pitch_semitones, true);
    }

    /// A newly opened track starts from the defaults, with nothing left of the last one's session.
    pub fn reset_practice_session(&mut self) {
        self.let_go_of_practice_loop();
        self.apply_practice_faders(&PracticeLoopSettings {
            gain: PRACTICE_VOLUME.default,
            balance: PRACTICE_BALANCE.default,
            speed: PRACTICE_SPEED.default,
            pitch_semitones: PRACTICE_PITCH.default,
        });
        let pt = &mut self.client.ext.practice;
        let flat = PracticeToolState::default();
        pt.eq_enabled = flat.eq_enabled;
        pt.eq_bands_db = flat.eq_bands_db;
        pt.eq_freqs = flat.eq_freqs;
        pt.eq_qs = flat.eq_qs;
        pt.eq_low_shape = flat.eq_low_shape;
        pt.eq_high_shape = flat.eq_high_shape;
        self.proto.send_practice_eq(&self.client.ext.practice);
        self.clear_practice_marks();
    }

    /// Forgets what was marked, clicked, deleted or being edited on the last track.
    pub(crate) fn clear_practice_marks(&mut self) {
        self.jam_ui.loop_candidate = None;
        self.jam_ui.jump_back_point = None;
        self.jam_ui.deleted_loop = None;
        self.pt_editing_loop_idx = None;
    }

    /// No song, tab or saved project open: the page shows only where to drop one.
    pub fn practice_empty(&self) -> bool {
        let pt = &self.client.ext.practice;
        pt.file_path.is_empty() && pt.tab_data_base64.is_empty() && self.pt_project_sel.is_empty()
    }

    /// Volume or Balance is off its default: the dot on the Mix button.
    pub fn practice_mix_altered(&self) -> bool {
        let pt = &self.client.ext.practice;
        (pt.gain - PRACTICE_VOLUME.default).abs() > 0.005 || (pt.balance - PRACTICE_BALANCE.default).abs() > 0.005
    }

    pub fn toggle_practice_playback(&mut self) {
        let pt = &self.client.ext.practice;

        if pt.file_path.is_empty() {
            return;
        }

        let action = if pt.transport == "playing" { "pause" } else { "play" };
        self.proto
            .practice_cmd("setPracticeToolTransport", json!({ "action": action }));
    }

    pub fn seek_practice_track(&mut self, sec: f64) {
        self.client.ext.practice.position_sec = sec;
        self.proto
            .practice_cmd("seekPracticeToolFile", json!({ "seconds": sec }));
    }

    fn active_practice_bounds(&self) -> Option<(f64, f64)> {
        self.client.ext.practice.active_loop().map(|l| (l.start_sec, l.end_sec))
    }

    pub fn practice_jump_back(&mut self) {
        let to = jump_back_target(self.jam_ui.jump_back_point, self.active_practice_bounds());
        self.seek_practice_track(to);
    }

    /// The clicked point, while Jump Back would use it.
    pub fn practice_jump_marker(&self) -> Option<f64> {
        let active = self.active_practice_bounds();
        let to = jump_back_target(self.jam_ui.jump_back_point, active);
        (to != jump_back_target(None, active)).then_some(to)
    }

    /// No loop is active any more. True when one was.
    pub fn let_go_of_practice_loop(&mut self) -> bool {
        let had = self.client.ext.practice.active_loop_idx.take().is_some();
        self.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
        self.proto
            .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
        had
    }

    fn send_practice_region(&self, restart: bool) {
        if let Some((start, end)) = self.active_practice_bounds() {
            self.proto.practice_cmd(
                "setPracticeToolLoopRegion",
                json!({ "startSec": start, "endSec": end, "restart": restart }),
            );
        }
    }

    /// Makes a loop the active one and moves playback to its start.
    pub fn activate_practice_loop(&mut self, i: usize) -> bool {
        let Some(item) = self.client.ext.practice.saved_loops.get(i) else {
            return false;
        };
        let (start, settings) = (item.start_sec, item.settings);
        // First, so the loop being left does not take on this one's settings.
        self.client.ext.practice.active_loop_idx = None;

        match settings {
            // Before the region: the engine works out the restart at the speed it has then.
            Some(st) => self.apply_practice_faders(&st),
            None => {
                let pt = &mut self.client.ext.practice;
                let now = PracticeLoopSettings::of(pt);
                pt.saved_loops[i].settings = Some(now);
                self.proto.save_practice_loops(&mut self.client);
            }
        }

        let pt = &mut self.client.ext.practice;
        pt.active_loop_idx = Some(i);
        pt.position_sec = start;
        self.jam_ui.loop_candidate = None;
        self.jam_ui.jump_back_point = None;
        self.send_practice_region(true);
        true
    }

    /// A click on a loop: the active one is let go, another becomes active.
    pub fn select_practice_loop(&mut self, i: usize) {
        if self.client.ext.practice.active_loop_idx == Some(i) {
            self.let_go_of_practice_loop();
        } else {
            self.finish_practice_loop_edit();
            self.activate_practice_loop(i);
        }
    }

    pub fn play_practice_loop_from_start(&mut self, i: usize) {
        if self.client.ext.practice.duration_sec <= 0.0 {
            return;
        }

        self.finish_practice_loop_edit();

        if self.activate_practice_loop(i) {
            self.proto
                .practice_cmd("setPracticeToolTransport", json!({ "action": "play" }));
        }
    }

    /// New Loop: the marked section, or four seconds from the playhead. It becomes the active loop
    /// and its row opens for naming.
    pub fn add_practice_loop(&mut self) {
        self.finish_practice_loop_edit();
        let pt = &self.client.ext.practice;
        let dur = pt.duration_sec;

        if pt.file_path.is_empty() || dur <= 0.0 {
            self.client.set_toast(tr("practice.loadAnAudioFileFirst"));
            return;
        }

        let (start, end) = self
            .jam_ui
            .loop_candidate
            .unwrap_or((pt.position_sec, pt.position_sec + NEW_LOOP_SEC));
        let (start_sec, end_sec) = fit_section(start, end.min(dur), dur);
        let name = (pt.saved_loops.len() + 1..)
            .map(|n| tr_args("practice.newLoop", &[("value", &n)]))
            .find(|name| !pt.saved_loops.iter().any(|l| l.name == *name))
            .unwrap_or_default();
        let item = PracticeLoopItem {
            id: new_practice_loop_id(&pt.saved_loops),
            name,
            start_sec,
            end_sec,
            settings: Some(PracticeLoopSettings::of(pt)),
        };
        let pt = &mut self.client.ext.practice;
        let i = pt.saved_loops.len();
        pt.saved_loops.push(item);
        self.activate_practice_loop(i);
        self.edit_practice_loop(i);
        self.proto.save_practice_loops(&mut self.client);
    }

    /// Opens a loop's row for its name and times.
    pub fn edit_practice_loop(&mut self, i: usize) {
        if let Some(l) = self.client.ext.practice.saved_loops.get(i) {
            self.pt_editing_loop_name = TextEdit::new(&l.name);
            self.pt_editing_loop_start = TextEdit::new(format!("{:.2}", l.start_sec));
            self.pt_editing_loop_end = TextEdit::new(format!("{:.2}", l.end_sec));
            self.pt_editing_loop_idx = Some(i);
        }
    }

    /// Takes on what was typed in the open row and closes it. A field that was not changed keeps
    /// the loop's own value, which can be finer than the two decimals shown.
    pub fn finish_practice_loop_edit(&mut self) {
        let Some(i) = self.pt_editing_loop_idx.take() else {
            return;
        };
        let pt = &mut self.client.ext.practice;
        let dur = pt.duration_sec;
        let Some(l) = pt.saved_loops.get_mut(i) else {
            return;
        };
        let before = l.clone();
        let name = self.pt_editing_loop_name.text.trim();

        if !name.is_empty() {
            l.name = name.to_string();
        }

        let typed = |edit: &TextEdit, shown: f64| {
            let text = edit.text.trim();
            let sec = text.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
            sec.filter(|_| text != format!("{shown:.2}"))
        };

        if let Some(v) = typed(&self.pt_editing_loop_start, l.start_sec) {
            l.start_sec = v.clamp(0.0, (l.end_sec - MIN_LOOP_SEC).max(0.0));
        }

        if let Some(v) = typed(&self.pt_editing_loop_end, l.end_sec) {
            l.end_sec = v.clamp(0.0, dur).max((l.start_sec + MIN_LOOP_SEC).min(dur));
        }

        let moved = (l.start_sec, l.end_sec) != (before.start_sec, before.end_sec);

        if moved || l.name != before.name {
            self.proto.save_practice_loops(&mut self.client);
        }

        if moved && self.client.ext.practice.active_loop_idx == Some(i) {
            self.send_practice_region(false);
        }
    }

    /// Deletes a loop at once; it can be put back for a while.
    pub fn delete_practice_loop(&mut self, i: usize) {
        if i >= self.client.ext.practice.saved_loops.len() {
            return;
        }

        if self.pt_editing_loop_idx == Some(i) {
            self.pt_editing_loop_idx = None;
        }

        self.finish_practice_loop_edit();
        let active = self.client.ext.practice.active_loop_idx;

        if active == Some(i) {
            self.let_go_of_practice_loop();
        } else if let Some(a) = active.filter(|a| *a > i) {
            self.client.ext.practice.active_loop_idx = Some(a - 1);
        }

        let item = self.client.ext.practice.saved_loops.remove(i);
        self.jam_ui.deleted_loop = Some(DeletedLoop {
            item,
            index: i,
            at: Instant::now(),
        });
        self.proto.save_practice_loops(&mut self.client);
    }

    pub fn undo_practice_loop_delete(&mut self) {
        let Some(d) = self.jam_ui.deleted_loop.take() else {
            return;
        };
        let pt = &mut self.client.ext.practice;
        let at = d.index.min(pt.saved_loops.len());
        pt.saved_loops.insert(at, d.item);

        if let Some(a) = pt.active_loop_idx.as_mut().filter(|a| **a >= at) {
            *a += 1;
        }

        // The row's number may be another loop's now.
        self.pt_editing_loop_idx = None;
        self.proto.save_practice_loops(&mut self.client);
    }

    /// Set A and Set B: moves an edge of the shown section to the playhead, or begins one there.
    pub fn mark_practice_edge(&mut self, end_edge: bool) {
        let pt = &self.client.ext.practice;
        let (at, dur) = (pt.position_sec, pt.duration_sec);

        match self.practice_section() {
            Some((start, _)) if end_edge && at < start + MIN_LOOP_SEC => {}
            Some((_, end)) if end_edge || at <= end - MIN_LOOP_SEC => {
                self.drag_practice_edge(end_edge, at);
                self.commit_practice_edges();
            }
            _ if end_edge => self.jam_ui.loop_candidate = Some(fit_section(at - NEW_LOOP_SEC, at, dur)),
            // The start moves past the old end: a new section, which an active loop is not.
            _ => {
                if pt.active_loop_idx.is_some() {
                    self.let_go_of_practice_loop();
                }

                self.jam_ui.loop_candidate = Some(fit_section(at, (at + NEW_LOOP_SEC).min(dur), dur));
            }
        }
    }

    /// The section whose edges the waveform shows: the active loop's, or the one marked.
    pub fn practice_section(&self) -> Option<(f64, f64)> {
        self.active_practice_bounds().or(self.jam_ui.loop_candidate)
    }

    fn outside_active_loop(&self, sec: f64) -> bool {
        self.active_practice_bounds()
            .is_some_and(|(start, end)| sec < start || sec > end)
    }

    /// An edge of the shown section is dragged to `sec`.
    pub fn drag_practice_edge(&mut self, end_edge: bool, sec: f64) {
        let Some((start, end)) = self.practice_section() else {
            return;
        };
        let dur = self.client.ext.practice.duration_sec;
        let bounds = if end_edge {
            (start, sec.clamp((start + MIN_LOOP_SEC).min(dur), dur))
        } else {
            (sec.clamp(0.0, (end - MIN_LOOP_SEC).max(0.0)), end)
        };
        let pt = &mut self.client.ext.practice;

        match pt.active_loop_idx.and_then(|i| pt.saved_loops.get_mut(i)) {
            Some(l) => (l.start_sec, l.end_sec) = bounds,
            None => self.jam_ui.loop_candidate = Some(bounds),
        }
    }

    /// A sweep over the waveform. One begun outside the active loop lets go of it and marks a new
    /// section; one begun inside leaves it alone.
    pub fn sweep_practice_section(&mut self, from: f64, to: f64) {
        self.finish_practice_loop_edit();

        if self.outside_active_loop(from) {
            self.let_go_of_practice_loop();
        }

        if self.client.ext.practice.active_loop_idx.is_none() {
            let dur = self.client.ext.practice.duration_sec;
            self.jam_ui.loop_candidate = Some(fit_section(from, to, dur));
        }
    }

    /// The end of a drag of the active loop's edges: the engine and the saved list get them.
    pub fn commit_practice_edges(&mut self) {
        if self.client.ext.practice.active_loop_idx.is_some() {
            self.send_practice_region(false);
            self.proto.save_practice_loops(&mut self.client);
        }
    }

    /// A click on the waveform seeks there. Outside the active loop it also lets go of the loop and
    /// marks a section there, ready to be added.
    pub fn click_practice_waveform(&mut self, sec: f64) {
        self.finish_practice_loop_edit();

        if self.outside_active_loop(sec) {
            self.let_go_of_practice_loop();
            let dur = self.client.ext.practice.duration_sec;
            self.jam_ui.loop_candidate = Some(fit_section(sec, (sec + NEW_LOOP_SEC).min(dur), dur));
        }

        self.jam_ui.jump_back_point = Some(sec.max(0.0));
        self.seek_practice_track(sec);
    }

    /// Browse File: asks first when a track is open, as its settings go back to the defaults.
    pub fn browse_practice_file(&mut self) {
        if self.client.ext.practice.file_path.is_empty() {
            self.proto.practice_cmd("browsePracticeToolFile", json!({}));
        } else {
            self.ask_practice_reset(ConfirmAction::BrowsePracticeFile);
        }
    }

    /// Opens an audio file dropped on the Practice Tool, with the same question as Browse File.
    pub fn open_practice_file(&mut self, path: &str) {
        if self.client.ext.practice.file_path.is_empty() {
            self.load_practice_file(path);
        } else {
            self.ask_practice_reset(ConfirmAction::LoadPracticeFile(path.to_string()));
        }
    }

    pub(super) fn load_practice_file(&mut self, path: &str) {
        self.proto.send("loadPracticeToolFile", json!({ "path": path }));
        self.client.set_toast(tr("app.loadingAudioIntoPracticeTool"));
    }

    fn ask_practice_reset(&mut self, action: ConfirmAction) {
        self.ask_confirm(
            tr("practice.loadNewFile"),
            tr("practice.loadingANewFileWill"),
            tr("common.load"),
            action,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn with_loops(bounds: &[(f64, f64)]) -> AppState {
        let mut s = AppState::for_tests();
        let pt = &mut s.client.ext.practice;
        pt.file_path = "C:/Music/song.wav".into();
        pt.duration_sec = 100.0;

        for (i, (start_sec, end_sec)) in bounds.iter().enumerate() {
            pt.saved_loops.push(PracticeLoopItem {
                id: format!("loop-{i}"),
                name: format!("Loop {i}"),
                start_sec: *start_sec,
                end_sec: *end_sec,
                settings: None,
            });
        }

        s
    }

    fn stored_loops(s: &AppState) -> Value {
        s.client.ext.app_settings["practiceTool.loops"]["c:/music/song.wav|100.00"].clone()
    }

    #[test]
    fn dragging_the_active_loops_edges_saves_the_loop() {
        let mut s = with_loops(&[(10.0, 20.0), (30.0, 40.0)]);
        s.activate_practice_loop(1);
        s.drag_practice_edge(false, 32.5);
        s.drag_practice_edge(true, 55.0);
        s.commit_practice_edges();
        assert_eq!(s.practice_section(), Some((32.5, 55.0)));
        let saved = stored_loops(&s);
        assert_eq!(saved[1]["startSec"], json!(32.5));
        assert_eq!(saved[1]["endSec"], json!(55.0));
        assert_eq!(saved[0]["startSec"], json!(10.0));

        // An edge cannot pass the other one.
        s.drag_practice_edge(false, 90.0);
        assert_eq!(s.practice_section(), Some((54.75, 55.0)));
    }

    #[test]
    fn a_sweep_outside_the_active_loop_lets_go_of_it() {
        let mut s = with_loops(&[(10.0, 20.0)]);
        s.activate_practice_loop(0);
        s.sweep_practice_section(12.0, 15.0);
        assert_eq!(s.client.ext.practice.active_loop_idx, Some(0), "begun inside: kept");
        assert!(s.jam_ui.loop_candidate.is_none());

        s.sweep_practice_section(50.0, 42.0);
        assert!(s.client.ext.practice.active_loop_idx.is_none());
        assert_eq!(s.practice_section(), Some((42.0, 50.0)));
        let l = &s.client.ext.practice.saved_loops[0];
        assert_eq!((l.start_sec, l.end_sec), (10.0, 20.0), "the saved loop is untouched");
    }

    #[test]
    fn a_click_outside_the_active_loop_marks_a_new_section_there() {
        let mut s = with_loops(&[(10.0, 20.0)]);
        s.activate_practice_loop(0);
        s.click_practice_waveform(15.0);
        assert!(s.client.ext.practice.active_loop_idx.is_some());
        assert_eq!(s.practice_jump_marker(), Some(15.0));
        s.click_practice_waveform(98.0);
        assert!(s.client.ext.practice.active_loop_idx.is_none());
        assert_eq!(s.jam_ui.loop_candidate, Some((98.0, 100.0)));
        assert_eq!(s.client.ext.practice.position_sec, 98.0);
    }

    #[test]
    fn a_new_loop_is_active_named_and_saved() {
        let mut s = with_loops(&[(10.0, 20.0)]);
        s.client.ext.practice.saved_loops[0].name = "New Loop 2".into();
        s.client.ext.practice.position_sec = 40.0;
        s.client.ext.practice.pitch_st = 0.5;
        s.add_practice_loop();
        let l = s.client.ext.practice.active_loop().cloned().unwrap();
        assert_eq!((l.name.as_str(), l.start_sec, l.end_sec), ("New Loop 3", 40.0, 44.0));
        assert_eq!(l.settings.unwrap().pitch_semitones, 0.5);
        assert_eq!(s.pt_editing_loop_idx, Some(1));
        assert_eq!(stored_loops(&s).as_array().unwrap().len(), 2);

        // At the very end of the track it still has a length.
        s.client.ext.practice.position_sec = 100.0;
        s.add_practice_loop();
        let l = s.client.ext.practice.active_loop().unwrap();
        assert_eq!((l.start_sec, l.end_sec), (99.75, 100.0));
    }

    #[test]
    fn a_loop_keeps_tenths_of_a_semitone() {
        let mut s = with_loops(&[(10.0, 20.0)]);
        s.client.ext.practice.saved_loops[0].settings = Some(PracticeLoopSettings {
            gain: 1.0,
            balance: 0.0,
            speed: 0.85,
            pitch_semitones: -1.3,
        });
        s.activate_practice_loop(0);
        assert_eq!(s.client.ext.practice.pitch_st, -1.3);
        s.sync_active_practice_loop();
        let kept = s.client.ext.practice.saved_loops[0].settings.unwrap();
        assert_eq!((kept.speed, kept.pitch_semitones), (0.85, -1.3));
    }

    #[test]
    fn a_deleted_loop_can_be_put_back() {
        let mut s = with_loops(&[(10.0, 20.0), (30.0, 40.0), (50.0, 60.0)]);
        s.activate_practice_loop(2);
        s.delete_practice_loop(1);
        assert_eq!(s.client.ext.practice.active_loop().unwrap().id, "loop-2");
        assert_eq!(stored_loops(&s).as_array().unwrap().len(), 2);
        s.undo_practice_loop_delete();
        let ids: Vec<_> = s
            .client
            .ext
            .practice
            .saved_loops
            .iter()
            .map(|l| l.id.as_str())
            .collect();
        assert_eq!(ids, ["loop-0", "loop-1", "loop-2"]);
        assert_eq!(s.client.ext.practice.active_loop().unwrap().id, "loop-2");
        assert_eq!(stored_loops(&s).as_array().unwrap().len(), 3);
    }

    #[test]
    fn an_edit_changes_only_the_field_that_was_typed_in() {
        let mut s = with_loops(&[(10.123456, 20.654321)]);
        s.edit_practice_loop(0);
        s.pt_editing_loop_name = TextEdit::new("Solo");
        s.finish_practice_loop_edit();
        let l = &s.client.ext.practice.saved_loops[0];
        assert_eq!(
            (l.name.as_str(), l.start_sec, l.end_sec),
            ("Solo", 10.123456, 20.654321)
        );
        s.edit_practice_loop(0);
        s.pt_editing_loop_end = TextEdit::new("500");
        s.finish_practice_loop_edit();
        let l = &s.client.ext.practice.saved_loops[0];
        assert_eq!((l.start_sec, l.end_sec), (10.123456, 100.0));
    }

    #[test]
    fn jump_back_goes_to_the_clicked_point_or_the_loops_start() {
        assert_eq!(jump_back_target(None, None), 0.0);
        assert_eq!(jump_back_target(Some(12.0), None), 12.0);
        assert_eq!(jump_back_target(None, Some((4.0, 8.0))), 4.0);
        assert_eq!(jump_back_target(Some(6.0), Some((4.0, 8.0))), 6.0);
        assert_eq!(jump_back_target(Some(12.0), Some((4.0, 8.0))), 4.0);
    }

    #[test]
    fn typed_fader_values_are_read_as_they_are_shown() {
        use PracticeFader::*;
        assert_eq!(Speed.parse("85%"), Some(0.85));
        assert_eq!(Volume.parse("120"), Some(1.2));
        assert_eq!(Pitch.parse("-2.5 st"), Some(-2.5));
        assert_eq!(Balance.parse("C"), Some(0.0));
        assert_eq!(Balance.parse("l35"), Some(-0.35));
        assert_eq!(Balance.parse("35"), Some(0.35));
        assert_eq!(Speed.parse("fast"), None);
        assert_eq!(Balance.show(-0.35), "L35");
        assert_eq!(Pitch.show(0.5), "+0.5 st");
        assert_eq!(Pitch.show(0.0), "0.0 st");

        for f in [Volume, Balance, Speed, Pitch] {
            assert_eq!(f.position(f.spec().default), 0.5);
            assert!((f.value_at(f.position(f.spec().max)) - f.spec().max).abs() < 1e-6);
            assert!((f.value_at(f.position(f.spec().min)) - f.spec().min).abs() < 1e-6);
        }
    }

    #[test]
    fn a_track_over_an_open_one_is_asked_about() {
        let mut s = with_loops(&[]);
        s.open_practice_file("C:/Music/other.wav");
        assert!(s.confirm_modal.is_some());
    }
}
