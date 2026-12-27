//! The Practice Tool's Stems & Beat tab: the smart metronome, splitting the track and the stem
//! mixer (`core/ui/ts/practiceTool/stems.ts`).

use super::wave_draw::*;
use super::*;
use crate::model_ext::{PracticeStem, PracticeToolState};

const STEM_ORDER: [&str; 6] = ["guitar", "drums", "bass", "vocals", "piano", "other"];
const TIME_SIGNATURES: [(i32, i32); 5] = [(4, 4), (3, 4), (6, 8), (5, 4), (7, 8)];
const WAVE_H: f32 = 48.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum QuickMix {
    NoGuitar,
    GuitarOnly,
    Rhythm,
    Full,
}

impl QuickMix {
    /// What the mixer is set to now, if it is one of these.
    fn of(stems: &[PracticeStem]) -> Option<Self> {
        let is = |st: &PracticeStem, name: &str| st.name.eq_ignore_ascii_case(name);
        let rhythm = |st: &PracticeStem| is(st, "drums") || is(st, "bass");
        let any_solo = stems.iter().any(|st| st.solo);

        if !any_solo && stems.iter().all(|st| !st.muted && (st.gain - 1.0).abs() < 0.02) {
            Some(Self::Full)
        } else if any_solo && stems.iter().all(|st| st.solo == is(st, "guitar")) {
            Some(Self::GuitarOnly)
        } else if !any_solo && stems.iter().all(|st| st.muted == is(st, "guitar")) {
            Some(Self::NoGuitar)
        } else if !any_solo && stems.iter().all(|st| st.muted != rhythm(st)) {
            Some(Self::Rhythm)
        } else {
            None
        }
    }

    /// Mutes and solos only: the levels stay, except for Full Mix, which resets everything.
    fn apply(self, s: &mut AppState) {
        if self == Self::Full {
            s.proto.practice_cmd("resetPracticeToolStems", json!({}));
            return;
        }

        for id in STEM_ORDER {
            let (muted, solo) = match self {
                Self::NoGuitar => (id == "guitar", false),
                Self::GuitarOnly => (false, id == "guitar"),
                _ => (id != "drums" && id != "bass", false),
            };

            s.proto.practice_cmd(
                "setPracticeToolStem",
                json!({ "stem": id, "muted": muted, "solo": solo }),
            );
        }
    }
}

fn heading(theme: &Theme, label: &str) -> El {
    text(label).font(theme.ui_font(13.0, 600.0)).color(theme.text())
}

fn tab_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    look: ButtonLook,
    label: &str,
    off: bool,
    on_click: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        look,
        None,
        Some(label),
        None,
        26.0,
        11.0,
        off,
        on_click,
    )
}

pub(super) fn build_practice_stems_tab(s: &AppState, theme: &Theme, pt: &PracticeToolState) -> El {
    col()
        .w_full()
        .gap(12.0)
        .child(smart_metronome(s, theme, pt))
        .child(el().w_full().h(1.0).fill(theme.border_medium()))
        .child(stem_mixer(s, theme, pt))
}

fn smart_metronome(s: &AppState, theme: &Theme, pt: &PracticeToolState) -> El {
    let sm = &pt.smart_metro;
    let has_track = !pt.file_path.is_empty();
    let has_grid = has_track && sm.valid;
    let readout = if !has_track {
        tr("practice.loadABackingTrackTo").to_string()
    } else if !sm.valid {
        tr("practice.couldNotDetectASteady").to_string()
    } else {
        let bpm = if (pt.speed - 1.0).abs() > 0.005 {
            tr_args(
                "common.bpmBpm",
                &[
                    ("bpm", &format!("{:.0}", sm.bpm.round())),
                    ("effectiveBpm", &format!("{:.0}", sm.effective_bpm.round())),
                ],
            )
        } else {
            tr_args("common.bpm", &[("tempo", &format!("{:.0}", sm.bpm.round()))])
        };
        let source = if sm.from_drums { tr("common.drumsStem") } else { "" };
        format!("{bpm} · {}/{}{source}", sm.time_sig_num, sm.time_sig_den)
    };
    let enabled = sm.enabled;
    let mut controls = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .child(text(readout).font(theme.ui_font(12.0, 600.0)).color(theme.text()));

    if has_grid {
        let send = |key: &str, label: &str, tip: &str, msg: serde_json::Value| {
            tab_button(s, theme, key, ButtonLook::Edged, label, false, move |s| {
                s.proto.practice_cmd("setPracticeToolSmartMetronome", msg.clone());
            })
            .help(tip)
        };
        let current = (sm.time_sig_num, sm.time_sig_den);
        let meters = TIME_SIGNATURES
            .iter()
            .map(|sig| DropdownItem::new(format!("{}/{}", sig.0, sig.1), *sig == current))
            .collect();
        controls = controls
            .child(spacer())
            .child(send(
                "pt/sm-half",
                "½×",
                tr("jam.halveDetectedTempo"),
                json!({ "halfTime": true }),
            ))
            .child(send(
                "pt/sm-dbl",
                "2×",
                tr("jam.doubleDetectedTempo"),
                json!({ "doubleTime": true }),
            ))
            .child(
                dropdown(
                    "pt/sm-ts",
                    s,
                    theme,
                    &format!("{}/{}", current.0, current.1),
                    Some(62.0),
                    26.0,
                    meters,
                    |s, i| {
                        if let Some((num, den)) = TIME_SIGNATURES.get(i) {
                            s.proto.practice_cmd(
                                "setPracticeToolSmartMetronome",
                                json!({ "timeSigNum": num, "timeSigDen": den }),
                            );
                        }
                    },
                )
                .help(tr("common.timeSignature2")),
            )
            .child(send(
                "pt/sm-n-",
                tr("jam.1Beat"),
                tr("jam.shiftBeat1EarlierBy"),
                json!({ "nudgeBeats": -1 }),
            ))
            .child(send(
                "pt/sm-n+",
                tr("common.1Beat"),
                tr("jam.shiftBeat1LaterBy"),
                json!({ "nudgeBeats": 1 }),
            ))
            .child(send(
                "pt/sm-re",
                tr("common.reDetect"),
                tr("jam.reAnalyzeBpmAndDownbeat"),
                json!({ "reanalyze": true }),
            ));
    }

    col()
        .key("pt/metro-bar")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(heading(theme, tr("common.smartMetronome")))
                .child(spacer())
                .child(tab_button(
                    s,
                    theme,
                    "pt/sm-on",
                    if enabled {
                        ButtonLook::Primary
                    } else {
                        ButtonLook::Edged
                    },
                    if enabled {
                        tr("practice.syncedToTrack")
                    } else {
                        tr("practice.syncMetronomeFx")
                    },
                    !has_grid,
                    move |s| {
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "enabled": !enabled }));
                    },
                )),
        )
        .child(controls)
}

fn stem_mixer(s: &AppState, theme: &Theme, pt: &PracticeToolState) -> El {
    let ready = pt.stems_status == "ready";
    let busy = matches!(pt.stems_status.as_str(), "separating" | "downloading" | "running");
    let action = if busy {
        tab_button(
            s,
            theme,
            "pt/cancel-stems",
            ButtonLook::Edged,
            tr("common.cancel"),
            false,
            |s| s.proto.practice_cmd("cancelPracticeToolStems", json!({})),
        )
    } else if ready {
        tab_button(
            s,
            theme,
            "pt/reset-stems",
            ButtonLook::Edged,
            tr("common.resetMix"),
            false,
            |s| s.proto.practice_cmd("resetPracticeToolStems", json!({})),
        )
    } else {
        let label = if pt.stems_cached_available {
            tr("practice.loadCachedStems")
        } else if pt.stems_model_downloaded {
            tr("jam.splitInto6Stems")
        } else {
            tr("practice.downloadModelSplit55Mb")
        };
        tab_button(
            s,
            theme,
            "pt/split-stems",
            ButtonLook::Edged,
            label,
            pt.file_path.is_empty() || !pt.stems_available,
            |s| s.proto.practice_cmd("separatePracticeToolStems", json!({})),
        )
    };
    let mut block = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .center_y()
            .child(heading(theme, tr("jam.stemSeparationMixer")))
            .child(spacer())
            .child(action),
    );

    if busy {
        block = block.child(progress(s, theme, pt));
    } else if ready {
        block = block.child(quick_mix_row(s, theme, pt));
        let any_solo = pt.stems.iter().any(|st| st.solo);

        for (i, stem) in pt.stems.iter().enumerate() {
            block = block.child(stem_row(s, theme, pt, stem, any_solo, i == 0));
        }
    } else {
        let failed = !pt.stems_error.is_empty();
        let hint = if failed {
            pt.stems_error.as_str()
        } else if !pt.stems_available {
            tr("practice.localStemSeparationEngineIs")
        } else if pt.stems_cached_available {
            tr("practice.separatedStemsAreCachedOn")
        } else {
            tr("practice.splitsTheLoadedBackingTrack")
        };
        block = block.child(
            text(hint)
                .font(theme.ui_font(11.5, 400.0))
                .color(if failed { theme.error() } else { theme.text_muted() })
                .w_full()
                .wrap(),
        );
    }

    block
}

fn progress(s: &AppState, theme: &Theme, pt: &PracticeToolState) -> El {
    let done = pt.stems_progress.clamp(0.0, 1.0) as f32;
    let w = s.dynamic_widths.get("pt_stems_bar").copied().unwrap_or(280.0).max(80.0);
    let stage = if !pt.stems_stage.is_empty() {
        pt.stems_stage.as_str()
    } else if pt.stems_status == "downloading" {
        tr("practice.downloadingModel")
    } else {
        tr("practice.separatingStems")
    };
    col()
        .w_full()
        .gap(4.0)
        .child(
            el().w_full()
                .h(6.0)
                .radius(3.0)
                .fill(theme.border_medium())
                .on_layout_tx(|s: &mut AppState, r, tx| {
                    let w = r[2].max(80.0);

                    if (s.dynamic_widths.get("pt_stems_bar").copied().unwrap_or(0.0) - w).abs() > 1.0 {
                        s.dynamic_widths.insert("pt_stems_bar".to_string(), w);
                    } else {
                        tx.live_only();
                    }
                })
                .child(el().w(done * w).h(6.0).radius(3.0).fill(theme.accent())),
        )
        .child(
            text(stage)
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_muted())
                .truncate(),
        )
}

fn quick_mix_row(s: &AppState, theme: &Theme, pt: &PracticeToolState) -> El {
    let current = QuickMix::of(&pt.stems);
    let mut line = row().w_full().gap(6.0).center_y().flex_wrap().child(
        text(tr("common.quickMix"))
            .font(theme.ui_font(11.0, 600.0))
            .color(theme.text_secondary()),
    );

    for (key, mix, label, tip) in [
        (
            "pt/qm-nogtr",
            QuickMix::NoGuitar,
            tr("jam.playAlongNoGuitar"),
            tr("jam.muteGuitarStemSoYou"),
        ),
        (
            "pt/qm-gtr",
            QuickMix::GuitarOnly,
            tr("common.isolateGuitar"),
            tr("jam.soloGuitarStemToHear"),
        ),
        (
            "pt/qm-rhy",
            QuickMix::Rhythm,
            tr("common.drumsBass"),
            tr("jam.drumsBassBackingTrackOnly"),
        ),
        (
            "pt/qm-full",
            QuickMix::Full,
            tr("common.fullMix"),
            tr("jam.restoreAll6StemsTo"),
        ),
    ] {
        let look = if current == Some(mix) {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        };
        line = line.child(tab_button(s, theme, key, look, label, false, move |s| mix.apply(s)).help(tip));
    }

    line
}

fn stem_row(
    s: &AppState,
    theme: &Theme,
    pt: &PracticeToolState,
    stem: &PracticeStem,
    any_solo: bool,
    first: bool,
) -> El {
    let id = stem.name.to_lowercase();
    let silenced = if any_solo { !stem.solo } else { stem.muted };

    let mark = match id.as_str() {
        "guitar" => argb(0xFFF0AD4E),
        "drums" => argb(0xFFE06C75),
        "bass" => argb(0xFF4F8EF7),
        "vocals" => argb(0xFFB87AFF),
        "piano" => argb(0xFF3DC9B0),
        _ => argb(0xFF8A94A6),
    };

    let toggle = |key: String, letter: &str, tip: String, on: bool, ink: Color, field: &'static str| {
        let id = id.clone();
        el().key(key)
            .role("button")
            .focusable(true)
            .label(tip.as_str())
            .size(24.0, 24.0)
            .center()
            .radius(4.0)
            .fill(if on { ink } else { theme.input() })
            .border(1.0, if on { ink } else { theme.border_medium() })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .help(tip)
            .on_press(move |s: &mut AppState| {
                s.proto
                    .practice_cmd("setPracticeToolStem", json!({ "stem": id, field: !on }));
            })
            .child(
                text(letter)
                    .font(theme.ui_font(10.0, 700.0))
                    .color(if on { theme.bg() } else { theme.text() }),
            )
    };
    let gain_id = id.clone();
    let controls = col()
        .w(200.0)
        .h(WAVE_H)
        .gap(5.0)
        .justify_center()
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    text(stem.name.as_str())
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.text())
                        .w(0.0)
                        .grow(1.0)
                        .truncate(),
                )
                .child(toggle(
                    format!("pt/sm/{id}"),
                    "M",
                    tr_args("common.mute2", &[("label", &stem.name)]),
                    stem.muted,
                    theme.error(),
                    "muted",
                ))
                .child(toggle(
                    format!("pt/ss/{id}"),
                    "S",
                    tr_args("practice.solo", &[("label", &stem.name)]),
                    stem.solo,
                    theme.warning(),
                    "solo",
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    h_slider(
                        &format!("pt/sg/{id}"),
                        theme,
                        158.0,
                        (stem.gain / 2.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        move |s, norm| {
                            let gain = (norm as f64 * 200.0).round() / 100.0;

                            if let Some(st) = s
                                .client
                                .ext
                                .practice
                                .stems
                                .iter_mut()
                                .find(|st| st.name.eq_ignore_ascii_case(&gain_id))
                            {
                                st.gain = gain;
                            }

                            s.proto
                                .practice_cmd("setPracticeToolStem", json!({ "stem": gain_id, "gain": gain }));
                        },
                    )
                    .help(tr("common.level"))
                    .label(tr_args("practice.volume", &[("label", &stem.name)])),
                )
                .child(
                    row().w(36.0).justify_end().child(
                        text(format!("{:.0}%", stem.gain * 100.0))
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.text_secondary()),
                    ),
                ),
        );

    row()
        .key(format!("pt/stem/{id}"))
        .w_full()
        .pr(8.0)
        .gap(8.0)
        .center_y()
        .clip_rounded(theme.corner(6.0))
        .fill(set_alpha(theme.text(), 0.04))
        .border(1.0, theme.border())
        .opacity(if silenced { 0.5 } else { 1.0 })
        .child(el().w(3.0).h(WAVE_H + 12.0).fill(mark))
        .child(controls)
        .child(stem_wave(s, theme, pt, stem, &id, first))
}

fn stem_wave(s: &AppState, theme: &Theme, pt: &PracticeToolState, stem: &PracticeStem, id: &str, first: bool) -> El {
    let w = s
        .dynamic_widths
        .get("pt_stem_wave")
        .copied()
        .unwrap_or(560.0)
        .max(100.0);
    let dur = pt.duration_sec;
    let colors = WaveColors::of(theme);
    let peaks = if stem.waveform_peaks.is_empty() {
        &pt.waveform_peaks
    } else {
        &stem.waveform_peaks
    };
    let mut sh = trace(&colors, &[peaks], w, WAVE_H, colors.trace);

    if dur > 0.01 {
        let x_of = |sec: f64| (sec / dur).clamp(0.0, 1.0) as f32 * w;

        if let Some(l) = pt.active_loop() {
            let (a, b) = (x_of(l.start_sec), x_of(l.end_sec));
            sh = band(sh, a, b, WAVE_H, colors.range_tint);
            sh = edges(sh, a, b, w, WAVE_H, false, colors.range);
        }

        sh = upright(sh, x_of(pt.position_sec), WAVE_H, 2.0, None, colors.playhead);
    }

    let mut wave = el()
        .key(format!("pt/sw/{id}"))
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(WAVE_H)
        .clip_rounded(theme.corner(6.0))
        .fill(theme.input())
        .cursor(Cursor::Pointer)
        .help(tr_args("practice.clickToSeek", &[("label", &stem.name)]))
        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
            if dur > 0.01 && matches!(d.phase, Phase::Down | Phase::Move) {
                s.seek_practice_track((d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64 * dur);
            }
        })
        .child(canvas(sh).size(w, WAVE_H));

    if first {
        wave = wave.on_layout_tx(|s: &mut AppState, r, tx| {
            let w = r[2].max(100.0);

            if (s.dynamic_widths.get("pt_stem_wave").copied().unwrap_or(0.0) - w).abs() > 1.0 {
                s.dynamic_widths.insert("pt_stem_wave".to_string(), w);
            } else {
                tx.live_only();
            }
        });
    }

    wave
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mixer_is_recognised_as_a_quick_mix() {
        let mut stems = PracticeToolState::default().stems;
        assert_eq!(QuickMix::of(&stems), Some(QuickMix::Full));
        let guitar = stems
            .iter()
            .position(|st| st.name.eq_ignore_ascii_case("guitar"))
            .unwrap();
        stems[guitar].muted = true;
        assert_eq!(QuickMix::of(&stems), Some(QuickMix::NoGuitar));
        stems[guitar].muted = false;
        stems[guitar].solo = true;
        assert_eq!(QuickMix::of(&stems), Some(QuickMix::GuitarOnly));
        stems[guitar].solo = false;

        for st in &mut stems {
            st.muted = !matches!(st.name.to_lowercase().as_str(), "drums" | "bass");
        }

        assert_eq!(QuickMix::of(&stems), Some(QuickMix::Rhythm));
        stems[guitar].muted = false;
        assert_eq!(QuickMix::of(&stems), None);
    }
}
