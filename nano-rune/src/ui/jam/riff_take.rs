//! What a riff take saves: the engine requests New Riff and Edit Riff send, and the labels both show.

use super::*;
use crate::model_ext::{RiffCaptureState, RiffItem, RiffLibraryState, RiffTake};

const DEFAULT_CATEGORIES: [&str; 7] = ["Rhythm", "Lead", "Clean", "Metal", "Rock", "Blues", "Acoustic"];
const DEFAULT_TAGS: [&str; 10] = [
    "intro",
    "verse",
    "chorus",
    "bridge",
    "solo",
    "breakdown",
    "drop d",
    "drop c",
    "palm-muted",
    "arpeggio",
];

/// The fields of the form both windows show.
pub(super) struct RiffForm {
    pub title: String,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    pub notes: String,
    pub favorite: bool,
    pub used: bool,
    pub song: String,
    pub preset_id: String,
    pub preset_name: String,
}

/// `pills` and what is still being typed after them.
fn with_typed(pills: &[String], typed: &str) -> Vec<String> {
    let mut out = pills.to_vec();

    for word in typed.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        if !out.iter().any(|t| t.eq_ignore_ascii_case(word)) {
            out.push(word.to_string());
        }
    }

    out
}

pub(super) fn riff_form(s: &AppState) -> RiffForm {
    let preset_id = s.jam_riff_edit_preset_id.trim().to_string();
    RiffForm {
        title: s.jam_riff_save_title.text.trim().to_string(),
        categories: with_typed(&s.jam_ui.riff_categories, &s.jam_riff_edit_categories.text),
        tags: with_typed(&s.riff_save_tag_list, &s.riff_save_tags.text),
        notes: s.riff_save_notes.text.clone(),
        favorite: s.jam_riff_edit_favorite,
        used: s.jam_riff_edit_used,
        song: s.jam_riff_edit_song.text.trim().to_string(),
        preset_name: riff_preset_name(s, &preset_id),
        preset_id,
    }
}

/// A preset's name in the library, or the one saved with the take when it is no longer there.
pub(super) fn riff_preset_name(s: &AppState, preset_id: &str) -> String {
    if preset_id.is_empty() {
        return String::new();
    }

    if let Some(p) = s.client.preset_list.iter().find(|p| p.id == preset_id) {
        return p.name.trim().to_string();
    }

    let riffs = &s.client.ext.riffs;
    editing_take(riffs)
        .filter(|t| t.preset_id == preset_id)
        .map(|t| t.preset_name.clone())
        .unwrap_or_default()
}

fn editing_take(riffs: &RiffLibraryState) -> Option<&RiffTake> {
    let id = &riffs.capture.editing_take_id;
    riffs.riffs.iter().flat_map(|r| &r.takes).find(|t| &t.id == id)
}

/// `updateRiff`: the riff's own fields, and the take's only when one is open. The trim goes along
/// only once a marker has moved, so saving a new title leaves the take's bounds alone.
pub(super) fn update_payload(c: &RiffCaptureState, f: &RiffForm) -> serde_json::Value {
    let mut p = json!({
        "riffId": c.editing_riff_id,
        "title": f.title,
        "categories": f.categories,
        "tags": f.tags,
        "notes": f.notes,
        "favorite": f.favorite,
        "used": f.used,
        "usedSongTitle": if f.used { f.song.as_str() } else { "" },
    });

    if c.editing_take_id.is_empty() {
        return p;
    }

    p["takeId"] = json!(c.editing_take_id);
    p["tempoBpm"] = json!(c.tempo_bpm);
    p["timeSigNum"] = json!(c.time_sig_num);
    p["timeSigDen"] = json!(c.time_sig_den);
    p["metronomeClickEnabled"] = json!(c.click_enabled);

    if !c.beat_pattern.is_empty() {
        p["beatPattern"] = json!(c.beat_pattern);
    }

    add_preset(&mut p, f);

    if c.trim_dirty {
        p["trimStartRatio"] = json!(c.start_ratio);
        p["trimEndRatio"] = json!(c.end_ratio);
    }

    p
}

/// `saveRiffTake` for the take just recorded or imported.
pub(super) fn save_payload(c: &RiffCaptureState, f: &RiffForm) -> serde_json::Value {
    let mut p = json!({
        "title": f.title,
        "categories": f.categories,
        "tags": f.tags,
        "notes": f.notes,
        "favorite": f.favorite,
        "tempoBpm": c.tempo_bpm,
        "timeSigNum": c.time_sig_num,
        "timeSigDen": c.time_sig_den,
        "bars": c.trim_bars(),
        "metronomeClickEnabled": c.click_enabled,
        "patternType": "click",
    });
    add_preset(&mut p, f);

    if c.is_trimmed() {
        p["trimStartRatio"] = json!(c.start_ratio);
        p["trimEndRatio"] = json!(c.end_ratio);
    }

    p
}

/// What the open window would save, as text to compare. A new take's tempo is the metronome's, and
/// not a change.
pub fn riff_fields(s: &AppState) -> String {
    let form = riff_form(s);
    let c = &s.client.ext.riffs.capture;

    if c.editing_riff_id.is_empty() {
        let c = RiffCaptureState::default();
        return save_payload(&c, &form).to_string();
    }

    update_payload(c, &form).to_string()
}

fn add_preset(p: &mut serde_json::Value, f: &RiffForm) {
    p["presetId"] = json!(f.preset_id);

    if !f.preset_name.is_empty() {
        p["presetName"] = json!(f.preset_name);
    }
}

/// `exportRiffTake` for the bounds on screen. Only a rendered export has a rate of its own.
pub(super) fn export_payload(take_id: &str, mode: &str, bounds: Option<(f64, f64)>, rate: i32) -> serde_json::Value {
    let mut p = json!({ "takeId": take_id, "mode": mode });

    if let Some((start, end)) = bounds {
        p["startRatio"] = json!(start);
        p["endRatio"] = json!(end);
    }

    if mode == "rendered" && rate > 0 {
        p["renderSampleRate"] = json!(rate);
    }

    p
}

/// "14.2s", or "1:05" from a minute up.
pub(super) fn riff_duration(sec: f64) -> String {
    if !sec.is_finite() || sec <= 0.0 {
        "0.0s".to_string()
    } else if sec < 60.0 {
        format!("{sec:.1}s")
    } else {
        fmt_mm_ss(sec)
    }
}

pub(super) fn riff_bars_label(bars: i32) -> String {
    tr_args("looper.bars", &[("count", &bars)])
}

/// The library's own categories or tags, then the usual ones.
pub(super) fn riff_suggestions(riffs: &[RiffItem], categories: bool) -> Vec<String> {
    let defaults: &[&str] = if categories { &DEFAULT_CATEGORIES } else { &DEFAULT_TAGS };
    let own = riffs
        .iter()
        .flat_map(|r| if categories { &r.categories } else { &r.tags });
    let mut out: Vec<String> = Vec::new();

    for word in own.map(String::as_str).chain(defaults.iter().copied()) {
        let word = word.trim();

        if !word.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(word)) {
            out.push(word.to_string());
        }
    }

    out
}

/// The line beside New Riff's record button: what the recorder is doing and what it hears.
pub(super) fn capture_status(s: &AppState) -> String {
    let c = &s.client.ext.riffs.capture;
    let bpm = format!("{:.0}", c.tempo_bpm);

    if c.active {
        let rate = if c.sample_rate > 0.0 {
            c.sample_rate
        } else {
            s.client.telemetry.sample_rate
        };
        let bars = if c.captured_samples > 0.0 && rate > 0.0 {
            crate::model_ext::riff_bars(c.captured_samples / rate, c.tempo_bpm, c.time_sig_num, c.time_sig_den)
        } else {
            c.bars
        };
        return tr_args("riffs.recordingBars", &[("count", &bars), ("tempo", &bpm)]);
    }

    if c.armed {
        // With no input to hear, playing would never start it.
        return s.client.ext.audio_device_problem().unwrap_or_else(|| {
            tr_args(
                "riffs.playToStartListeningTo",
                &[("input", &s.client.ext.input_mode.heard())],
            )
        });
    }

    if c.take_id.is_empty() {
        tr("riffs.pressRecordAndPlay").to_string()
    } else if c.has_audio {
        tr_args(
            "riffs.capturedBars",
            &[("seconds", &format!("{:.1}", c.full_duration_sec)), ("count", &c.bars)],
        )
    } else {
        tr("riffs.nothingWasRecorded").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take() -> RiffTake {
        RiffTake {
            id: "take-1".into(),
            tempo_bpm: 92.0,
            time_sig_num: 6,
            time_sig_den: 8,
            duration_sec: 5.0,
            full_duration_sec: 10.0,
            trim_start_ratio: 0.25,
            trim_end_ratio: 0.75,
            preset_id: "gone".into(),
            preset_name: "Old Tone".into(),
            click_enabled: Some(false),
            beat_pattern: "HLLMLL".into(),
            bars: 3,
            ..Default::default()
        }
    }

    fn form() -> RiffForm {
        RiffForm {
            title: "New title".into(),
            categories: vec!["Rock".into()],
            tags: vec!["verse, slow".into()],
            notes: " spaced ".into(),
            favorite: true,
            used: false,
            song: "Song".into(),
            preset_id: "gone".into(),
            preset_name: "Old Tone".into(),
        }
    }

    #[test]
    fn the_recorder_names_what_it_hears_or_says_that_it_hears_nothing() {
        let mut s = AppState::for_tests();
        assert_eq!(capture_status(&s), "Press Record and play");

        s.client.ext.riffs.capture.armed = true;
        assert_eq!(capture_status(&s), "Play to start. Listening to Input 1.");

        s.client.ext.environment.audio_device_settings = true;
        s.client.ext.audio_device.known = true;
        assert_eq!(capture_status(&s), tr("settings.noAudioDeviceIsSelected"));

        s.client.ext.riffs.capture.armed = false;
        s.client.ext.riffs.capture.take_id = "take-1766669000123".into();
        assert_eq!(capture_status(&s), "Nothing was recorded");

        let c = &mut s.client.ext.riffs.capture;
        (c.has_audio, c.full_duration_sec, c.bars) = (true, 3.96, 2);
        assert_eq!(capture_status(&s), "Recorded · 4.0 s, 2 bars");
    }

    #[test]
    fn a_new_title_keeps_the_takes_meter_click_preset_and_trim() {
        let mut c = RiffCaptureState::default();
        c.edit_take("riff-1", Some(&take()));
        let p = update_payload(&c, &form());
        assert_eq!(p["takeId"], "take-1");
        assert_eq!(p["tempoBpm"], 92.0);
        assert_eq!((&p["timeSigNum"], &p["timeSigDen"]), (&json!(6), &json!(8)));
        assert_eq!(p["metronomeClickEnabled"], false);
        assert_eq!(p["beatPattern"], "HLLMLL");
        assert_eq!((&p["presetId"], &p["presetName"]), (&json!("gone"), &json!("Old Tone")));
        assert_eq!(p["tags"], json!(["verse, slow"]));
        assert!(p.get("trimStartRatio").is_none(), "an untouched trim is not sent");
        assert_eq!(p["usedSongTitle"], "", "no song on an unused riff");
    }

    #[test]
    fn a_moved_marker_sends_the_trim() {
        let mut c = RiffCaptureState::default();
        c.edit_take("riff-1", Some(&take()));
        c.set_trim(0.1, 0.75);
        let p = update_payload(&c, &form());
        assert_eq!((&p["trimStartRatio"], &p["trimEndRatio"]), (&json!(0.1), &json!(0.75)));
    }

    #[test]
    fn a_riff_without_takes_sends_no_take_fields() {
        let mut c = RiffCaptureState::default();
        c.edit_take("riff-1", None);
        let p = update_payload(&c, &form());

        for key in ["takeId", "tempoBpm", "timeSigNum", "presetId", "metronomeClickEnabled"] {
            assert!(p.get(key).is_none(), "{key}");
        }
    }

    #[test]
    fn a_new_take_saves_its_real_bars() {
        let c = RiffCaptureState {
            has_audio: true,
            tempo_bpm: 120.0,
            time_sig_num: 6,
            time_sig_den: 8,
            full_duration_sec: 6.0,
            ..Default::default()
        };
        // A 6/8 bar at 120 BPM is 1.5 s.
        let p = save_payload(&c, &form());
        assert_eq!(p["bars"], 4);
        assert!(p.get("trimStartRatio").is_none());
        assert!(p.get("used").is_none(), "a new take is not used yet");
    }

    #[test]
    fn exports_carry_the_bounds_and_only_a_render_its_rate() {
        let di = export_payload("t", "di", Some((0.2, 0.6)), 96000);
        assert_eq!((&di["startRatio"], &di["endRatio"]), (&json!(0.2), &json!(0.6)));
        assert!(di.get("renderSampleRate").is_none());
        assert_eq!(export_payload("t", "rendered", None, 96000)["renderSampleRate"], 96000);
    }

    #[test]
    fn suggestions_start_with_the_librarys_own() {
        let riffs = vec![RiffItem {
            tags: vec!["Verse".into(), "doom".into()],
            ..Default::default()
        }];
        let s = riff_suggestions(&riffs, false);
        assert_eq!(&s[..3], &["Verse".to_string(), "doom".into(), "intro".into()]);
        assert_eq!(s.iter().filter(|x| x.eq_ignore_ascii_case("verse")).count(), 1);
    }

    #[test]
    fn durations_read_as_the_library_shows_them() {
        assert_eq!(riff_duration(14.24), "14.2s");
        assert_eq!(riff_duration(65.9), "1:05");
        assert_eq!(riff_duration(f64::NAN), "0.0s");
    }
}
