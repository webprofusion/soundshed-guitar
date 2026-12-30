//! Searching TONE3000 by the sound of a guitar recording, or by a model that has it already
//! (`tone3000AudioSearchPanel.ts`).

use crate::ui::scroll_bar::ScrollBar;
use std::path::Path;

use rune::{Drag, Phase, Shape, canvas_with};
use serde_json::json;

use super::cards::{Matched, build_result_card};
use super::search::{card_columns, grid};
use super::*;
use crate::model_ext::{Tone3000Model, Tone3000SimilarModel};
use crate::protocol_ext::wav_clip::{MAX_SECS, MIN_SECS, read_peaks};
use crate::ui::library::popovers::check_box;

/// The bars of the waveform.
const BARS: usize = 240;
const WAVE_H: f32 = 76.0;
/// How near a handle a press takes hold of it, in points.
const GRAB: f32 = 9.0;

/// Whether the app can browse to a recording: not on Android or iOS.
const OPENS_FILES: bool = !cfg!(any(target_os = "android", target_os = "ios"));

/// Whether By Audio has a button. Without files it only shows while Find similar, which needs none,
/// has it open.
pub(crate) fn offered(open: bool) -> bool {
    offered_with(OPENS_FILES, open)
}

fn offered_with(opens_files: bool, open: bool) -> bool {
    opens_files || open
}

/// The recording that is open, as far as it is drawn.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    path: String,
    secs: f64,
    peaks: std::rc::Rc<Vec<f32>>,
}

/// "1:02.5".
fn time_text(secs: f64) -> String {
    let tenths = (secs.max(0.0) * 10.0).floor() as i64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// The snippet with one handle moved, never longer than a search takes: the other one follows.
fn with_handle(start: f64, end: f64, secs: f64, moves_end: bool, to: f64) -> (f64, f64) {
    let to = to.clamp(0.0, secs);

    if moves_end {
        let end = to.max((start + MIN_SECS).min(secs));
        (start.max(end - MAX_SECS), end)
    } else {
        let start = to.min((end - MIN_SECS).max(0.0));
        (start, end.min(start + MAX_SECS))
    }
}

fn is_audio(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, kind)| {
        ["wav", "mp3", "m4a", "flac", "ogg", "aif", "aiff"].contains(&kind.to_lowercase().as_str())
    })
}

/// Opens a recording to pick a snippet of.
pub(crate) fn load_file(s: &mut AppState, path: &str) {
    let ext = &mut s.client.ext;
    ext.t3k_audio_seed_model = None;
    ext.t3k_audio_status.clear();
    ext.t3k_audio_error.clear();
    let opened = std::fs::read(path)
        .map_err(|_| tr("tone3000.couldNotReadAudioFile").to_string())
        .and_then(|raw| read_peaks(&raw, BARS));

    match opened {
        Ok((secs, peaks)) => {
            if secs < MIN_SECS {
                s.client.ext.t3k_audio_error = tr("tone3000.audioClipMinDuration").to_string();
            }

            s.t3k_audio_start_sec = 0.0;
            s.t3k_audio_end_sec = secs.min(MAX_SECS);
            s.lib_ui.t3k_clip = Clip {
                path: path.to_string(),
                secs,
                peaks: std::rc::Rc::new(peaks),
            };
        }
        Err(message) => s.client.ext.t3k_audio_error = message,
    }
}

/// Takes a recording dropped on the window while By Audio is up.
pub(crate) fn take_dropped(s: &mut AppState, path: &str) -> bool {
    let on_page = s.page == crate::model::Page::Tones
        && s.tones_tab == crate::app_state::TonesTab::Tone3000
        && s.tones_t3k_mode == T3kMode::Audio
        && s.client.ext.t3k_selected_tone.is_none();
    let in_picker = s.resource_picker.is_some()
        && s.resource_picker_tab == crate::app_state::ResourcePickerTab::Tone3000
        && s.rp_t3k_mode == crate::app_state::RpT3kMode::ByAudio;

    if !(on_page || in_picker) || !is_audio(path) {
        return false;
    }

    load_file(s, path);
    true
}

fn browse(s: &mut AppState) {
    s.proto
        .send("browseTone3000AudioFile", json!({ "requestId": "t3k-audio" }));
}

/// Whether the open recording has a snippet that can be searched for.
fn snippet_ready(s: &AppState) -> bool {
    let span = s.t3k_audio_end_sec - s.t3k_audio_start_sec;
    !s.lib_ui.t3k_clip.path.is_empty() && (MIN_SECS - 0.01..=MAX_SECS + 0.01).contains(&span)
}

fn run(s: &mut AppState) {
    if let Some((tone, model)) = s.client.ext.t3k_audio_seed_model.clone() {
        s.proto.fetch_tone3000_similar_model(&mut s.client, &tone, &model);
    } else if snippet_ready(s) {
        let path = s.lib_ui.t3k_clip.path.clone();
        s.proto
            .fetch_tone3000_similar_audio_clip(&mut s.client, &path, s.t3k_audio_start_sec, s.t3k_audio_end_sec);
    }
}

/// A filter that changes searches again, when something was searched for.
fn rerun(s: &mut AppState) {
    let ext = &s.client.ext;

    if ext.t3k_audio_seed_model.is_some() || !ext.t3k_audio_results.is_empty() || !ext.t3k_audio_status.is_empty() {
        run(s);
    }
}

fn clear_model(s: &mut AppState) {
    let ext = &mut s.client.ext;
    ext.t3k_audio_req_seq = ext.t3k_audio_req_seq.wrapping_add(1);
    ext.t3k_audio_loading = false;
    ext.t3k_audio_pending_wav.clear();
    ext.t3k_audio_seed_model = None;
    ext.t3k_audio_results.clear();
    ext.t3k_audio_status.clear();
    ext.t3k_audio_error.clear();
}

fn edged(
    s: &AppState,
    theme: &Theme,
    key: &str,
    label: &str,
    look: ButtonLook,
    off: bool,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        look,
        None,
        Some(label),
        None,
        29.0,
        11.5,
        off,
        act,
    )
}

fn model_banner(s: &AppState, theme: &Theme, tone: &Tone3000Tone, model: &Tone3000Model) -> El {
    row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .radius(6.0)
        .border(1.0, theme.border())
        .child(
            text(tr("tone3000.similarToA2Model").to_uppercase())
                .font(theme.ui_font(11.0, 600.0).tracking(0.4))
                .color(theme.accent()),
        )
        .child(
            text(tone.title.as_str())
                .font(theme.ui_font(12.0, 700.0))
                .color(theme.text()),
        )
        .child(
            text(model.name.as_str())
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.text_muted())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .children(OPENS_FILES.then(|| {
            edged(
                s,
                theme,
                "t3k/audio-clear-seed",
                tr("tone3000.searchByAudioFileInstead"),
                ButtonLook::Edged,
                false,
                clear_model,
            )
        }))
}

fn drop_zone(s: &AppState, theme: &Theme) -> El {
    // The formats read here, with the rest of the WebView's line.
    let hint = tr("tone3000.wavMp3M4aFlacOgg");
    let hint = hint
        .split_once(" · ")
        .map_or_else(|| hint.to_string(), |(_, rest)| format!("WAV · {rest}"));
    col()
        .key("t3k/aud-drop")
        .role("button")
        .label(tr("tone3000.chooseOrDropAnAudio"))
        .focusable(true)
        .w_full()
        .px(12.0)
        .py(14.0)
        .gap(6.0)
        .items_center()
        .radius(8.0)
        .border(1.0, theme.border_medium())
        .hover_border(theme.accent())
        .hover_fill(set_alpha(theme.text(), 0.04))
        .cursor(Cursor::Pointer)
        .on_press(browse)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(tr("tone3000.dropAGuitarAudioFile"))
                        .font(theme.ui_font(13.0, 700.0))
                        .color(theme.text()),
                )
                .child(
                    text(tr("tone3000.or"))
                        .font(theme.ui_font(13.0, 400.0))
                        .color(theme.text()),
                )
                .child(edged(
                    s,
                    theme,
                    "t3k/aud-browse",
                    tr("tone3000.chooseAudioFile"),
                    ButtonLook::Edged,
                    false,
                    browse,
                )),
        )
        .child(text(hint).font(theme.ui_font(11.0, 400.0)).color(theme.text_muted()))
}

/// The recording's waveform, with the snippet between two handles.
fn waveform(s: &AppState, theme: &Theme) -> El {
    let clip = &s.lib_ui.t3k_clip;
    let secs = clip.secs.max(0.001);
    let (from, to) = (
        (s.t3k_audio_start_sec / secs) as f32,
        (s.t3k_audio_end_sec / secs) as f32,
    );
    let peaks = clip.peaks.clone();
    let (accent, rest) = (theme.accent(), set_alpha(theme.text(), 0.28));
    let picture = canvas_with(move |[w, h], _| {
        let step = w / peaks.len().max(1) as f32;
        let mut shape = Shape::new().rect([from * w, 0.0, (to - from) * w, h], set_alpha(accent, 0.14));

        for (i, peak) in peaks.iter().enumerate() {
            let at = (i as f32 + 0.5) / peaks.len() as f32;
            let tall = (peak * (h - 8.0)).max(1.0);
            let ink = if (from..=to).contains(&at) { accent } else { rest };
            shape = shape.rect([i as f32 * step, (h - tall) / 2.0, (step - 0.6).max(0.6), tall], ink);
        }

        for x in [from * w, to * w] {
            shape = shape.rect([(x - 1.5).clamp(0.0, w - 3.0), 0.0, 3.0, h], accent);
        }

        shape
    });
    el().key("t3k/aud-wave")
        .role("slider")
        .label(tr("tone3000.audioSnippetWaveformSelection"))
        .w_full()
        .h(WAVE_H)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::Pointer)
        .child(picture.w_full().h(WAVE_H))
        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx| {
            let secs = s.lib_ui.t3k_clip.secs;
            let at = f64::from((d.x / d.w.max(1.0)).clamp(0.0, 1.0)) * secs;
            let (start, end) = (s.t3k_audio_start_sec, s.t3k_audio_end_sec);

            match d.phase {
                // 1 takes the start, 2 the end, 0 draws a new snippet from the press on.
                Phase::Down => {
                    let near = |t: f64| ((t - at) / secs.max(0.001)).abs() as f32 * d.w <= GRAB;
                    d.data = if near(end) {
                        2.0
                    } else if near(start) {
                        1.0
                    } else {
                        0.0
                    };
                }
                Phase::Move => {
                    let (start, end) = if d.data == 0.0 {
                        let pressed = f64::from((d.start_x / d.w.max(1.0)).clamp(0.0, 1.0)) * secs;
                        let ahead = at >= pressed;
                        let (from, to) = (pressed.min(at), pressed.max(at));
                        let base = if ahead { (from, from) } else { (to, to) };
                        with_handle(base.0, base.1, secs, ahead, at)
                    } else {
                        with_handle(start, end, secs, d.data == 2.0, at)
                    };
                    s.t3k_audio_start_sec = start;
                    s.t3k_audio_end_sec = end;
                }
                Phase::Up => {}
            }
        })
}

fn editor(s: &AppState, theme: &Theme) -> El {
    let clip = &s.lib_ui.t3k_clip;
    let name = Path::new(&clip.path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (start, end) = (s.t3k_audio_start_sec, s.t3k_audio_end_sec);
    let small = |label: String, color: Color| text(label).font(theme.ui_font(12.0, 400.0)).color(color);
    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!("{name} · {}", time_text(clip.secs)))
                        .key("t3k/aud-file")
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.text())
                        .grow(1.0)
                        .w(0.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(edged(
                    s,
                    theme,
                    "t3k/aud-browse",
                    tr("tone3000.changeFile"),
                    ButtonLook::Edged,
                    false,
                    browse,
                )),
        )
        .child(waveform(s, theme))
        .child(
            small(
                tr_args(
                    "tone3000.snippetS",
                    &[
                        ("startSec", &time_text(start)),
                        ("endSec", &time_text(end)),
                        ("span", &format!("{:.1}", (end - start).max(0.0))),
                    ],
                ),
                if snippet_ready(s) { theme.text() } else { theme.error() },
            )
            .key("t3k/aud-range"),
        )
        .child(
            text(tr("tone3000.dragHandlesToPick2"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
}

fn filters(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let gears = [
        ("all", tr("tone3000.allNamGear")),
        ("amp", tr("common.amps")),
        ("amp-cab", tr("tone3000.fullRigsAmpCab")),
        ("pedal", tr("common.pedalsFx")),
        ("outboard", tr("tone3000.preampsOutboard")),
    ];
    let shown = gears
        .iter()
        .find(|(id, _)| *id == ext.t3k_audio_gear)
        .unwrap_or(&gears[0])
        .1;
    let gear = dropdown(
        "t3k/audio-gear",
        s,
        theme,
        shown,
        Some(170.0),
        29.0,
        gears
            .iter()
            .map(|(id, label)| DropdownItem::new(*label, *id == ext.t3k_audio_gear))
            .collect(),
        move |s, i| {
            s.client.ext.t3k_audio_gear = gears.get(i).map_or("all", |g| g.0).to_string();
            rerun(s);
        },
    )
    .help(tr("common.gear"));
    let verified = row()
        .key("t3k/audio-verified")
        .role("checkbox")
        .focusable(true)
        .gap(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .help(tr("tone3000.limitResultsToVerifiedTone3000"))
        .on_press(|s: &mut AppState| {
            s.client.ext.t3k_audio_verified_only = !s.client.ext.t3k_audio_verified_only;
            rerun(s);
        })
        .child(check_box(s, theme, ext.t3k_audio_verified_only, theme.border()))
        .child(
            text(tr("tone3000.verifiedCreatorsOnly"))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.text()),
        );
    let by_model = ext.t3k_audio_seed_model.is_some();

    let go = match (by_model, ext.t3k_audio_loading) {
        (true, true) => tr("common.searching"),
        (true, false) => tr("tone3000.refreshSimilar"),
        (false, true) => tr("common.matching"),
        (false, false) => tr("tone3000.findMatchingTones"),
    };

    let off = ext.t3k_audio_loading || !(by_model || snippet_ready(s));
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(
            text(tr("common.gear"))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.text_muted()),
        )
        .child(gear)
        .child(verified)
        .child(spacer())
        .child(edged(s, theme, "t3k/audio-run", go, ButtonLook::Primary, off, run))
}

/// What is searched for and how; the matches are drawn by the page or the dialog it is on.
pub(crate) fn build_audio_panel(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;

    let source = match &ext.t3k_audio_seed_model {
        Some((tone, model)) => model_banner(s, theme, tone, model),
        None if s.lib_ui.t3k_clip.path.is_empty() => drop_zone(s, theme),
        None => editor(s, theme),
    };

    let status = if !ext.t3k_audio_error.is_empty() {
        Some((&ext.t3k_audio_error, theme.error()))
    } else {
        (!ext.t3k_audio_status.is_empty()).then(|| (&ext.t3k_audio_status, theme.text_muted()))
    };
    col()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(8.0)
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(source)
        .child(filters(s, theme))
        .children(status.map(|(message, ink)| {
            text(message.as_str())
                .key("t3k/aud-status")
                .font(theme.ui_font(12.0, 400.0))
                .color(ink)
                .w_full()
                .wrap()
        }))
}

/// The capture of a match, as a model of its tone.
pub(crate) fn matched_model(found: &Tone3000SimilarModel) -> Tone3000Model {
    Tone3000Model {
        id: found.model_id.clone(),
        name: found.model_name.clone(),
        download_url: found.download_url.clone(),
        size_label: found.size_label.clone(),
        architecture: found.architecture.clone(),
    }
}

/// What stands where the matches will be, while there are none.
/// The line for a list without matches: `choose_file`, where there is a file to choose.
pub(crate) fn empty_text(s: &AppState, choose_file: &'static str) -> &'static str {
    let ext = &s.client.ext;

    if ext.t3k_audio_loading {
        tr("tone3000.searchingTone2vecIndex")
    } else if OPENS_FILES {
        choose_file
    } else if ext.t3k_audio_error.is_empty() {
        tr("tone3000.noMatchingCapturesFoundFor")
    } else {
        // The panel above says what went wrong.
        ""
    }
}

pub(super) fn build_audio_search_view(s: &AppState, theme: &Theme) -> El {
    let found = &s.client.ext.t3k_audio_results;
    let results = if found.is_empty() || s.client.ext.t3k_audio_loading {
        el().w_full().py(28.0).center().child(
            text(empty_text(s, tr("tone3000.chooseAnAudioFileAboveAnd")))
                .key("t3k/aud-empty")
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.text_secondary()),
        )
    } else {
        let owned = T3kOwnedIndex::from_state(s);
        let cards = found
            .iter()
            .map(|m| {
                let matched = Matched {
                    model: matched_model(m),
                    score: m.score,
                    name: &m.model_name,
                };
                build_result_card(s, theme, &m.tone, &owned, Some(matched))
            })
            .collect();
        grid(cards, card_columns(s, 40.0))
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("t3k/audio-scroll")
        .scroll_with_bar(theme)
        .padding(16.0)
        .gap(12.0)
        .child(build_audio_panel(s, theme))
        .child(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_keeps_the_snippet_between_the_limits() {
        // The end can't come nearer than 2 seconds, nor the start.
        assert_eq!(with_handle(5.0, 20.0, 100.0, true, 5.5), (5.0, 7.0));
        assert_eq!(with_handle(5.0, 20.0, 100.0, false, 19.5), (18.0, 20.0));
        // Longer than a minute, the other handle follows.
        assert_eq!(with_handle(5.0, 20.0, 100.0, true, 90.0), (30.0, 90.0));
        assert_eq!(with_handle(30.0, 90.0, 100.0, false, 0.0), (0.0, 60.0));
        // A file shorter than two seconds has no snippet to move.
        assert_eq!(with_handle(0.0, 1.0, 1.0, true, 0.2), (0.0, 1.0));
    }

    #[test]
    fn without_files_by_audio_is_offered_only_while_open() {
        assert!(offered_with(true, false) && offered_with(true, true));
        assert!(!offered_with(false, false) && offered_with(false, true));
    }

    #[test]
    fn times_are_written_in_minutes() {
        assert_eq!(time_text(62.55), "1:02.5");
        assert_eq!(time_text(0.0), "0:00.0");
    }

    #[test]
    fn recordings_are_told_by_their_ending() {
        assert!(is_audio("C:/x/Riff.WAV") && is_audio("a.flac"));
        assert!(!is_audio("amp.nam") && !is_audio("wav"));
    }
}
