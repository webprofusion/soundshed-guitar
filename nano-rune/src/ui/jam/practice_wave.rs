//! The Practice Tool's waveform: click to seek, sweep to mark a section, drag a loop's edges. The
//! track's name and Browse File lie over it.

use super::wave_draw::*;
use super::*;

const HEIGHT: f32 = 168.0;

/// What `Drag::data` keeps of a gesture: an edge held, or where on the waveform it began (0..1).
const HOLD_START: f32 = -1.0;
const HOLD_END: f32 = -2.0;
/// Pointer travel that makes a press a sweep.
const SWEEP: f32 = 4.0;

pub(super) fn practice_waveform(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let dur = pt.duration_sec;
    let loaded = dur > 0.01 && !pt.file_path.is_empty();
    let w = s.dynamic_widths.get("pt_wave").copied().unwrap_or(780.0).max(200.0);
    let colors = WaveColors::of(theme);
    let lanes: Vec<&[f32]> = if loaded {
        vec![&pt.waveform_peaks, &pt.waveform_peaks_r]
            .into_iter()
            .map(|v| v.as_slice())
            .filter(|v| !v.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    let x_of = |sec: f64| (sec / dur).clamp(0.0, 1.0) as f32 * w;
    let section = s.practice_section().filter(|_| loaded);
    let active = pt.active_loop().is_some();
    let peaks = trace(&colors, &lanes, w, HEIGHT, colors.trace);
    let mut over = Shape::new().view_box(w, HEIGHT);

    if let Some((a, b)) = section {
        let (ink, tint) = if active {
            (colors.range, colors.range_tint)
        } else {
            (colors.trace, colors.candidate_tint)
        };
        over = band(over, x_of(a), x_of(b), HEIGHT, tint);
        over = edges(over, x_of(a), x_of(b), w, HEIGHT, !active, ink);
    }

    if loaded {
        if let Some(sec) = s.practice_jump_marker() {
            let x = x_of(sec);
            over = upright(over, x, HEIGHT, 1.0, Some((2.0, 3.0)), colors.playhead);

            for (edge, tip) in [(0.0, 5.0), (HEIGHT, HEIGHT - 5.0)] {
                over = over.fill(vec![[x - 5.0, edge], [x + 5.0, edge], [x, tip]], colors.playhead);
            }
        }

        over = upright(over, x_of(pt.position_sec), HEIGHT, 2.0, None, colors.playhead);
    }

    let browse = || {
        overlay_pill(theme, "pt/browse", tr("common.browseFile"), false)
            .on_press(|s: &mut AppState| s.browse_practice_file())
    };
    let frame = |wave: El| {
        el().w_full()
            .radius(theme.corner(8.0))
            .border(1.0, theme.border_medium())
            .child(wave)
    };
    let mut wave = el()
        .key("pt/waveform")
        .w_full()
        .h(HEIGHT)
        .clip_rounded(theme.corner(8.0))
        .fill(theme.input())
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let w = r[2].max(200.0);

            if (s.dynamic_widths.get("pt_wave").copied().unwrap_or(0.0) - w).abs() > 0.5 {
                s.dynamic_widths.insert("pt_wave".to_string(), w);
            } else {
                tx.live_only();
            }
        })
        .children(loaded.then(|| canvas(peaks).size(w, HEIGHT)))
        .child(canvas(over).size(w, HEIGHT).absolute(0.0, 0.0));

    if loaded {
        wave = wave
            .cursor(Cursor::Pointer)
            .help(tr("jam.clickToSeekDragAcross"))
            .on_drag(on_wave_drag);
    } else {
        let empty = s.practice_empty();
        wave = wave.child(
            el().absolute(0.0, 0.0).w_full().h(HEIGHT).center().child(
                col()
                    .items_center()
                    .gap(14.0)
                    .child(
                        text(tr("practice.dropAWavAiffOr"))
                            .font(theme.ui_font(12.0, 400.0))
                            .color(colors.empty_text),
                    )
                    .children(empty.then(|| {
                        row().gap(12.0).child(browse()).child(
                            overlay_pill(theme, "pt/empty-tab", tr("common.openTab"), false)
                                .help(tr("jam.openAGuitarProMusicxml"))
                                .on_press(|s: &mut AppState| {
                                    s.jam_practice_tab = crate::app_state::PracticeTab::Tablature;
                                    s.proto.practice_cmd("browsePracticeToolTab", serde_json::json!({}));
                                }),
                        )
                    })),
            ),
        );

        if empty {
            return frame(wave);
        }
    }

    // They only show the resize cursor; the press goes to the waveform under them.
    if let Some((a, b)) = section {
        for x in [x_of(a), x_of(b)] {
            wave = wave.child(
                el().absolute((x - GRAB).clamp(0.0, w - 2.0 * GRAB), 0.0)
                    .size(2.0 * GRAB, HEIGHT)
                    .cursor(Cursor::ResizeEw),
            );
        }
    }

    wave = wave.child(file_label(s, theme, loaded, w)).child(
        el().absolute((w - 130.0).max(0.0), 8.0)
            .w(122.0)
            .child(row().w_full().justify_end().child(browse())),
    );

    if let Some((_, end)) = section.filter(|_| !active) {
        // Beside the section's end, and under Browse File where the two would meet.
        let x = (x_of(end) + 8.0).min(w - 96.0).max(0.0);
        let y = if x + 90.0 > w - 130.0 { 40.0 } else { 8.0 };
        wave = wave.child(
            overlay_pill(theme, "pt/add-loop", tr("common.addLoop"), true)
                .absolute(x, y)
                .on_press(|s: &mut AppState| s.add_practice_loop()),
        );
    }

    frame(wave)
}

fn on_wave_drag(s: &mut AppState, d: &mut Drag, _tx: &mut Tx) {
    let dur = s.client.ext.practice.duration_sec;
    let w = d.w.max(1.0);
    let at = (d.x / w).clamp(0.0, 1.0);
    let sec = |ratio: f32| ratio as f64 * dur;
    let held = d.data == HOLD_START || d.data == HOLD_END;

    match d.phase {
        Phase::Down => {
            s.jam_ui.sweeping = false;
            let x = |t: f64| (t / dur) as f32 * w;
            d.data = match s.practice_section().and_then(|(a, b)| held_edge(d.x, x(a), x(b))) {
                Some(false) => HOLD_START,
                Some(true) => HOLD_END,
                None => at,
            };
        }
        Phase::Move if held && d.dx != 0.0 => {
            s.jam_ui.sweeping = true;
            s.drag_practice_edge(d.data == HOLD_END, sec(at));
        }
        Phase::Move if !held && (s.jam_ui.sweeping || d.dx.abs() > SWEEP) => {
            s.jam_ui.sweeping = true;
            s.sweep_practice_section(sec(d.data), sec(at));
        }
        Phase::Move => {}
        Phase::Up if held && s.jam_ui.sweeping => s.commit_practice_edges(),
        Phase::Up if !held && !s.jam_ui.sweeping => s.click_practice_waveform(sec(d.data)),
        Phase::Up => {}
    }
}

fn file_label(s: &AppState, theme: &Theme, loaded: bool, w: f32) -> El {
    let name = if loaded {
        s.client.ext.practice.title.as_str()
    } else {
        tr("jam.noFileLoaded")
    };
    row()
        .absolute(10.0, 8.0)
        .px(8.0)
        .py(2.0)
        .max_w((w - 150.0).max(60.0))
        .radius(9.0)
        .fill(if theme.is_light() {
            argb(0xD9FFFFFF)
        } else {
            argb(0x8C0A0E18)
        })
        .child(
            text(name)
                .font(theme.ui_font(11.0, 400.0))
                .color(if theme.is_light() {
                    theme.text()
                } else {
                    argb(0xC7D2E1FF)
                })
                .truncate(),
        )
}

/// A round-ended button that lies on the waveform.
fn overlay_pill(theme: &Theme, key: &str, label: &str, primary: bool) -> El {
    let light = theme.is_light();
    let (fill, hover, edge, ink) = if primary {
        (
            theme.accent(),
            theme.accent_hover(),
            theme.accent_hover(),
            theme.on_accent(),
        )
    } else if light {
        (argb(0xE6FFFFFF), theme.bg(), theme.border_medium(), theme.text())
    } else {
        (
            argb(0xB8141822),
            argb(0xE6262D40),
            theme.border_medium(),
            argb(0xF0F0F6FF),
        )
    };
    text(label)
        .font(theme.ui_font(11.0, if primary { 700.0 } else { 600.0 }))
        .color(ink)
        .key(key)
        .role("button")
        .focusable(true)
        .px(10.0)
        .py(4.0)
        .radius(12.0)
        .fill(fill)
        .hover_fill(hover)
        .border(1.0, edge)
        .cursor(Cursor::Pointer)
}
