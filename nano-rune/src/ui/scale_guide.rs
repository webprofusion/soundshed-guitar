//! Scale Guide parity views for Nano Rune:
//! - Live Heard / Match bar across Scales, Chords, and Arpeggios (`listenView.ts` + `heardView.ts`)
//! - Run Tablature for Scale positions and single-chord Arpeggios (`runTab.ts`)
//! - Multi-bar Progression Arpeggio Tablature (`progressionTab.ts`)
//! - Clickable Chord Box Grid & Progression Chord Box Strip (`chordView.ts`, `progressionView.ts`)
//! - Chord Tablature (Strum + Picked, `chordTab.ts`)

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model_ext::{ScaleGuideShape, parse_pitch_class};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, fill_circle, icon_el, skinned_button};
use rune::{Align, Cursor, El, LineCap, Shape, canvas, col, el, row, spacer, text};

const CHROMATIC_SHARP: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

fn sg_commit(s: &mut AppState) {
    s.proto.scale_guide_view(&s.client.ext.scale_guide);
    s.proto.save_scale_guide_settings(&mut s.client);
}

fn stroke_glyph(stroke: &str) -> &'static str {
    match stroke {
        "down" => "∏",
        "up" => "∨",
        "hammer" => "h",
        "pull" => "p",
        "slide" => "/",
        _ => "",
    }
}

/// Returns the active heard pitch class (0..11) and MIDI note (if detected now or within 1.8s hold).
pub fn active_heard_note(s: &AppState) -> Option<(usize, i32, String)> {
    let sg = &s.client.ext.scale_guide;

    if !sg.listen_enabled {
        return None;
    }

    let heard = &s.client.ext.tuner;

    if heard.detected
        && let Some(pc) = parse_pitch_class(&heard.note_name)
    {
        let midi = (heard.octave + 1) * 12 + pc as i32;
        let short = heard.note_name.split('/').next().unwrap_or(&heard.note_name);
        return Some((pc, midi, format!("{short}{}", heard.octave)));
    }

    if let Some((pc, midi, ref lbl, at)) = sg.last_heard_note
        && at.elapsed().as_millis() <= 1800
    {
        return Some((pc, midi, lbl.clone()));
    }

    None
}

/// Live Heard / Detected Match bar shown across Scales, Chords, and Arpeggios.
/// Hidden at rest when no guitar note/chord is heard so the fretboard and Summary Card
/// stay compact inside 1280×820 (matching WebView's `heardView.ts`).
pub fn build_heard_match_bar(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;

    if !sg.listen_enabled {
        return el();
    }

    let heard_now = active_heard_note(s);

    if heard_now.is_none() && sg.heard_key.is_empty() && sg.heard_chord.is_empty() && sg.heard_recent_chords.is_empty()
    {
        return el();
    }

    let mode_word = match sg.mode.as_str() {
        "chord" => tr("common.chord"),
        "arpeggio" => tr("common.arpeggio"),
        _ => tr("common.scale"),
    };

    // 1. Live single-note match against current scale/chord/arpeggio tones.
    let live_note_pill = if let Some((pc, _midi, lbl)) = active_heard_note(s) {
        let matched = sg.tones.iter().find(|t| t.pitch_class.rem_euclid(12) as usize == pc);

        if let Some(tone) = matched {
            let role = tr_args(
                "scaleGuide.ofThe",
                &[("interval", &tone.interval), ("what", &mode_word)],
            );
            row()
                .px(10.0)
                .h(26.0)
                .gap(6.0)
                .center_y()
                .radius(13.0)
                .fill(set_alpha(theme.success(), 0.16))
                .border(1.0, set_alpha(theme.success(), 0.65))
                .child(text(lbl).font(theme.ui_font(11.0, 800.0)).color(theme.success()))
                .child(
                    text(format!("· {role}"))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.text()),
                )
        } else {
            let outside = tr_args("scaleGuide.outsideThe", &[("what", &mode_word)]);
            row()
                .px(10.0)
                .h(26.0)
                .gap(6.0)
                .center_y()
                .radius(13.0)
                .fill(set_alpha(theme.warning(), 0.14))
                .border(1.0, set_alpha(theme.warning(), 0.55))
                .child(text(lbl).font(theme.ui_font(11.0, 800.0)).color(theme.warning()))
                .child(
                    text(format!("· {outside}"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_secondary()),
                )
        }
    } else {
        row()
            .px(10.0)
            .h(26.0)
            .gap(6.0)
            .center_y()
            .radius(13.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(icon_el(&s.assets, "ui-tuner", 12.0, theme.text_muted()))
            .child(
                text(tr("jam.playGuitarToDetect"))
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_muted()),
            )
    };

    // 2. Chord mode live chroma check (Clean vs Missing tones)
    let chord_check_pill = if sg.mode == "chord" && !sg.tones.is_empty() {
        let total_e: f32 = sg.live_chroma.iter().sum();

        if total_e > 0.05 {
            let mut missing: Vec<String> = Vec::new();

            for t in &sg.tones {
                let pc = t.pitch_class.rem_euclid(12) as usize;
                let share = sg.live_chroma[pc] / total_e.max(0.001);

                if share < 0.075 {
                    missing.push(t.name.clone());
                }
            }

            if missing.is_empty() {
                row()
                    .px(10.0)
                    .h(26.0)
                    .center_y()
                    .radius(13.0)
                    .fill(set_alpha(theme.success(), 0.18))
                    .border(1.0, theme.success())
                    .child(
                        text(tr("scaleGuide.clean"))
                            .font(theme.ui_font(10.5, 700.0))
                            .color(theme.success()),
                    )
            } else {
                let miss_str = missing.join(", ");
                row()
                    .px(10.0)
                    .h(26.0)
                    .center_y()
                    .radius(13.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text(format!("{} {miss_str}", tr("scaleGuide.missing")))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.text_secondary()),
                    )
            }
        } else {
            el()
        }
    } else {
        el()
    };

    // 3. Detected Key & Matching Scale (clickable to switch!)
    let key_pill = if !sg.heard_key.is_empty() {
        let key_tonic = sg.heard_key_tonic;
        let key_scale = sg.heard_key_scale.clone();
        let key_minor = sg.heard_key_minor;
        let key_txt = tr_args("scaleGuide.key", &[("key", &sg.heard_key)]);
        let fit_txt = if !sg.heard_key_scale_name.is_empty() {
            tr_args("scaleGuide.fits2", &[("scaleName", &sg.heard_key_scale_name)])
        } else if !sg.heard_key_alt.is_empty() {
            tr_args("scaleGuide.or2", &[("alternative", &sg.heard_key_alt)])
        } else {
            String::new()
        };
        let clickable = key_tonic.is_some();
        let mut pill = row()
            .key("sg/heard-key")
            .px(10.0)
            .h(26.0)
            .gap(4.0)
            .center_y()
            .radius(13.0)
            .fill(theme.accent_tint())
            .border(1.0, set_alpha(theme.accent(), 0.55))
            .child(
                text(format!("{key_txt}{fit_txt}"))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent()),
            );

        if clickable {
            pill = pill
                .role("button")
                .focusable(true)
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if let Some(tonic) = key_tonic {
                        let g = &mut s.client.ext.scale_guide;
                        g.set_key_pitch_class(tonic);

                        if !key_scale.is_empty() {
                            g.scale = key_scale.clone();
                        } else {
                            g.scale = if key_minor { "aeolian" } else { "major" }.to_string();
                        }

                        if g.mode != "scale" {
                            g.mode = "scale".to_string();
                        }

                        sg_commit(s);
                    }
                });
        }

        pill
    } else {
        el()
    };

    // 4. Detected Chord (clickable to open in Chords) + recent chord trail
    let mut chord_pills = row().gap(6.0).center_y().flex_wrap();

    if !sg.heard_chord.is_empty() {
        let (hc_root, hc_id) = (sg.heard_chord_root, sg.heard_chord_id.clone());
        let chord_lbl = tr_args("jam.chord", &[("heardChord", &sg.heard_chord)]);
        let ringing = sg.heard_chord_ringing;
        chord_pills = chord_pills.child(
            row()
                .key("sg/heard-chord")
                .role("button")
                .focusable(true)
                .px(10.0)
                .h(26.0)
                .center_y()
                .radius(13.0)
                .fill(if ringing {
                    set_alpha(theme.success(), 0.16)
                } else {
                    theme.accent_tint()
                })
                .border(
                    1.0,
                    if ringing {
                        theme.success()
                    } else {
                        set_alpha(theme.accent(), 0.55)
                    },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .help(tr("jam.clickToInspectThisDetected"))
                .on_press(move |s: &mut AppState| {
                    if let Some(root) = hc_root.filter(|_| !hc_id.is_empty()) {
                        let g = &mut s.client.ext.scale_guide;
                        g.mode = "chord".to_string();
                        g.set_key_pitch_class(root);
                        g.chord = hc_id.clone();
                        g.progression.clear();
                        g.progression_step = 0;
                        g.progression_anchor_step = 0;
                        g.position = 1;
                        g.view_position = 1;
                        sg_commit(s);
                    }
                })
                .child(text(chord_lbl).font(theme.ui_font(10.5, 700.0)).color(if ringing {
                    theme.success()
                } else {
                    theme.accent()
                })),
        );
    }

    for (idx, (cname, croot, cid)) in sg.heard_recent_chords.iter().take(4).enumerate() {
        if cname == &sg.heard_chord {
            continue;
        }

        let r = *croot;
        let id = cid.clone();
        chord_pills = chord_pills.child(
            row()
                .key(format!("sg/heard-rec/{idx}"))
                .role("button")
                .focusable(true)
                .px(8.0)
                .h(22.0)
                .center_y()
                .radius(11.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if !id.is_empty() {
                        let g = &mut s.client.ext.scale_guide;
                        g.mode = "chord".to_string();
                        g.set_key_pitch_class(r);
                        g.chord = id.clone();
                        g.progression.clear();
                        g.progression_step = 0;
                        g.progression_anchor_step = 0;
                        g.position = 1;
                        g.view_position = 1;
                        sg_commit(s);
                    }
                })
                .child(
                    text(cname.as_str())
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.text_secondary()),
                ),
        );
    }

    // 5. All-positions highlight toggle (so user can see/toggle whole-neck vs in-position highlight)
    let all_pos = sg.listen_all_positions;
    let scope_btn = row()
        .key("sg/listen-scope")
        .role("button")
        .focusable(true)
        .px(9.0)
        .h(24.0)
        .center_y()
        .radius(12.0)
        .fill(if all_pos { theme.accent_tint() } else { theme.input() })
        .border(
            1.0,
            if all_pos {
                set_alpha(theme.accent(), 0.5)
            } else {
                theme.border()
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.client.ext.scale_guide.listen_all_positions = !s.client.ext.scale_guide.listen_all_positions;
            s.proto.save_scale_guide_settings(&mut s.client);
        })
        .child(
            text(if all_pos {
                tr("common.all")
            } else {
                tr("common.position")
            })
            .font(theme.ui_font(9.5, 600.0))
            .color(if all_pos {
                theme.accent()
            } else {
                theme.text_secondary()
            }),
        );

    row()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(live_note_pill)
        .child(chord_check_pill)
        .child(key_pill)
        .child(chord_pills)
        .child(spacer())
        .child(scope_btn)
}

/// One chord box, as the web UI's `chordBox.ts` draws it: the root in the accent, × for a muted
/// string, o for an open one, and the box's lowest fret at the left when that is not the nut's.
pub fn render_chord_box_canvas(s: &AppState, theme: &Theme, shape: &ScaleGuideShape, root_pc: i32) -> El {
    const STRING_GAP: f32 = 16.0;
    const FRET_GAP: f32 = 17.0;
    const PAD_X: f32 = 22.0;
    const TOP: f32 = 22.0;
    const MIN_ROWS: i32 = 5;

    let sg = &s.client.ext.scale_guide;
    let nstr = shape.frets.len().max(2);
    let capo = sg.capo.max(0);
    let fretted = || shape.frets.iter().copied().filter(|f| *f > capo);
    let highest = fretted().max().unwrap_or(capo + 1);
    let base = if highest - capo <= MIN_ROWS {
        capo + 1
    } else {
        fretted().min().unwrap_or(capo + 1)
    };
    let rows = (highest - base + 1).max(MIN_ROWS);
    let at_nut = base == capo + 1;
    let box_w = PAD_X * 2.0 + (nstr - 1) as f32 * STRING_GAP;
    let bottom = TOP + rows as f32 * FRET_GAP;
    let box_h = bottom + 4.0;
    let string_x = |st: usize| PAD_X + (if sg.left_handed { nstr - 1 - st } else { st }) as f32 * STRING_GAP;
    let row_y = |fret: i32| TOP + ((fret - base) as f32 + 0.5) * FRET_GAP;
    let is_root = |st: usize, fret: i32| {
        let open = s.client.ext.scale_open_midis.get(st).copied();
        open.is_some_and(|midi| (midi + fret).rem_euclid(12) == root_pc.rem_euclid(12))
    };
    let (line, dot, ink) = if theme.is_light() {
        (argb(0x99282C38), argb(0xFF22252C), argb(0xFFFFFFFF))
    } else {
        (argb(0x8CDCE0EC), argb(0xFFE6E6EE), argb(0xFF15151A))
    };
    let red = argb(0xFFE0675F);
    let mut sh = Shape::new().view_box(box_w, box_h);

    for st in 0..nstr {
        let x = string_x(st);
        sh = sh.line([x, TOP], [x, bottom], 1.0, LineCap::Butt, line);
    }

    for r in 0..=rows {
        let y = TOP + r as f32 * FRET_GAP;
        let width = if r == 0 && at_nut { 4.0 } else { 1.0 };
        sh = sh.line([PAD_X, y], [box_w - PAD_X, y], width, LineCap::Butt, line);
    }

    for b in shape.barres.iter().filter(|b| (base..base + rows).contains(&b.fret)) {
        let x = |st: i32| string_x((st.max(0) as usize).min(nstr - 1));
        let y = row_y(b.fret);
        sh = sh.line([x(b.from_string), y], [x(b.to_string), y], 11.0, LineCap::Round, dot);
    }

    let mut numbers: Vec<El> = Vec::new();

    for (st, &fret) in shape.frets.iter().enumerate() {
        let x = string_x(st);
        let color = if is_root(st, fret) { theme.accent() } else { dot };

        if fret < 0 {
            let cy = TOP - 10.0;
            sh = sh.line([x - 3.5, cy - 3.5], [x + 3.5, cy + 3.5], 2.0, LineCap::Round, red);
            sh = sh.line([x - 3.5, cy + 3.5], [x + 3.5, cy - 3.5], 2.0, LineCap::Round, red);
        } else if fret <= capo {
            let ring = (0..=20).map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                [x + 4.2 * a.cos(), TOP - 10.0 + 4.2 * a.sin()]
            });
            sh = sh.stroke(ring.collect::<Vec<_>>(), 1.4, color);
        } else {
            sh = fill_circle(sh, [x, row_y(fret)], 6.5, color);
            let finger = shape.fingers.get(st).copied().unwrap_or(0);

            if finger > 0 {
                numbers.push(
                    text(finger.to_string())
                        .font(theme.ui_font(9.0, 700.0))
                        .color(ink)
                        .absolute(x - 6.0, row_y(fret) - 6.0)
                        .size(12.0, 12.0)
                        .align(Align::Center)
                        .align_y(Align::Center),
                );
            }
        }
    }

    if !at_nut {
        numbers.push(
            text(base.to_string())
                .font(theme.ui_font(10.0, 500.0))
                .color(theme.text_muted())
                .absolute(if sg.left_handed { box_w - 18.0 } else { 0.0 }, row_y(base) - 7.0)
                .size(18.0, 14.0)
                .align(Align::Center)
                .align_y(Align::Center),
        );
    }

    el().size(box_w, box_h)
        .child(canvas(sh).size(box_w, box_h))
        .children(numbers)
}

/// Clickable Chord Shapes Grid (single chord) OR Progression Chord Box Strip (progression mode).
pub fn build_chord_boxes_section(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;

    if sg.mode != "chord" {
        return el();
    }

    // Progression chord box strip
    if !sg.progression_chord_items.is_empty() {
        let mut strip = row().w_full().gap(10.0).flex_wrap();

        for (idx, item) in sg.progression_chord_items.iter().enumerate() {
            let active = sg.progression_step as usize == idx;
            let frets_for_play = item.shape.as_ref().map(|sh| sh.frets.clone());
            let box_visual = if let Some(sh) = &item.shape {
                render_chord_box_canvas(s, theme, sh, item.root_pc)
            } else {
                el().size(124.0, 111.0).center().child(
                    text(tr("scaleGuide.noShape"))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted()),
                )
            };

            strip = strip.child(
                col()
                    .key(format!("sg/prog-box/{idx}"))
                    .role("button")
                    .focusable(true)
                    .padding(8.0)
                    .gap(4.0)
                    .items_center()
                    .radius(8.0)
                    .fill(if active { theme.accent_tint() } else { theme.card() })
                    .border(
                        if active { 1.5 } else { 1.0 },
                        if active { theme.accent() } else { theme.border() },
                    )
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .help(tr("scaleGuide.goToThisChordAnd"))
                    .on_press(move |s: &mut AppState| {
                        s.client.ext.scale_guide.progression_step = idx as i32;
                        sg_commit(s);

                        if let Some(frets) = &frets_for_play {
                            s.proto.scale_guide_play_chord_frets(&s.client.ext.scale_guide, frets);
                        }
                    })
                    .child(text(item.name.as_str()).font(theme.title_font(12.5)).color(if active {
                        theme.accent()
                    } else {
                        theme.text()
                    }))
                    .child(box_visual)
                    .child(
                        text(item.numeral.as_str())
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text_muted()),
                    ),
            );
        }

        return strip;
    }

    // Single-chord shapes grid
    if sg.shapes.is_empty() {
        return el();
    }

    let root_pc = sg.tones.first().map_or(-1, |t| t.pitch_class);
    let mut grid = row().w_full().gap(10.0).flex_wrap();

    for (idx, sh) in sg.shapes.iter().enumerate() {
        let active = sg.position as usize == idx + 1;
        let title = if !sh.caged.is_empty() {
            tr_args("common.shape3", &[("caged", &sh.caged)])
        } else {
            tr_args("common.shape2", &[("value", &(idx + 1))])
        };
        let frets_play = sh.frets.clone();
        grid = grid.child(
            col()
                .key(format!("sg/chord-box/{idx}"))
                .role("button")
                .focusable(true)
                .padding(8.0)
                .gap(4.0)
                .items_center()
                .radius(8.0)
                .fill(if active { theme.accent_tint() } else { theme.card() })
                .border(
                    if active { 1.5 } else { 1.0 },
                    if active { theme.accent() } else { theme.border() },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.scale_guide.position = (idx + 1) as i32;
                    s.client.ext.scale_guide.view_position = (idx + 1) as i32;
                    sg_commit(s);
                    s.proto
                        .scale_guide_play_chord_frets(&s.client.ext.scale_guide, &frets_play);
                })
                .help(tr("scaleGuide.showThisShapeAndHear"))
                .child(render_chord_box_canvas(s, theme, sh, root_pc))
                .child(text(title).font(theme.ui_font(10.0, 500.0)).color(if active {
                    theme.accent()
                } else {
                    theme.text_muted()
                })),
        );
    }

    grid
}

/// Chord Tablature card (Strum + Picked, matching WebView's `chordTab.ts`).
pub fn build_chord_tab_card(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;

    if sg.mode != "chord" {
        return el();
    }

    let shape = if !sg.progression_chord_items.is_empty() {
        sg.progression_chord_items
            .get(sg.progression_step.max(0) as usize)
            .and_then(|c| c.shape.as_ref())
    } else if sg.position > 0 {
        sg.shapes.get((sg.position - 1) as usize)
    } else {
        None
    };

    let Some(shape) = shape else {
        let hint = if !sg.progression_chord_items.is_empty() {
            tr("scaleGuide.noShapeForThisChord")
        } else if !sg.shapes.is_empty() {
            tr("scaleGuide.pickAShapeToSee")
        } else {
            return el();
        };
        return col()
            .w_full()
            .padding(12.0)
            .gap(6.0)
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(
                text(sg.summary_name.split(" · ").next().unwrap_or_default())
                    .font(theme.title_font(15.0))
                    .color(theme.text()),
            )
            .child(
                text(hint)
                    .font(theme.ui_font(12.0, 400.0))
                    .color(theme.text_muted())
                    .w_full()
                    .wrap(),
            );
    };

    if shape.frets.is_empty() {
        return el();
    }

    let nstr = sg.string_labels.len().clamp(4, 8).min(shape.frets.len());
    // Played strings ordered low-to-high then back down (excluding muted strings)
    let played: Vec<(usize, i32)> = shape
        .frets
        .iter()
        .take(nstr)
        .enumerate()
        .filter(|&(_, &f)| f >= 0)
        .map(|(i, &f)| (i, f))
        .collect();

    if played.is_empty() {
        return el();
    }

    let mut picked: Vec<(usize, i32)> = played.clone();

    if played.len() > 2 {
        for &item in played[1..played.len() - 1].iter().rev() {
            picked.push(item);
        }
    }

    let pad_l = 44.0_f32;
    let strum_x = pad_l + 32.0;
    let divider_x = strum_x + 42.0;
    let step_w = 28.0_f32;
    let picked_start_x = divider_x + 26.0;
    let tab_w = (picked_start_x + picked.len() as f32 * step_w + 24.0).max(420.0);
    let top_y = 26.0_f32;
    let str_gap = 16.0_f32;
    let tab_h = top_y + (nstr - 1) as f32 * str_gap + 22.0;

    let mut sh = Shape::new().view_box(tab_w, tab_h);
    let line_col = set_alpha(theme.text(), 0.25);
    let bar_col = set_alpha(theme.text(), 0.45);
    let bottom_y = top_y + (nstr - 1) as f32 * str_gap;

    // String lines
    for row_i in 0..nstr {
        let y = top_y + row_i as f32 * str_gap;
        sh = sh.line([pad_l, y], [tab_w - 14.0, y], 1.0, LineCap::Butt, line_col);
    }

    // Start, middle (Strum|Picked), and end barlines
    sh = sh.line([pad_l, top_y], [pad_l, bottom_y], 1.5, LineCap::Butt, bar_col);
    sh = sh.line([divider_x, top_y], [divider_x, bottom_y], 1.2, LineCap::Butt, bar_col);
    sh = sh.line(
        [tab_w - 14.0, top_y],
        [tab_w - 14.0, bottom_y],
        2.0,
        LineCap::Butt,
        bar_col,
    );

    let mut tab_el = el().size(tab_w, tab_h).child(canvas(sh).size(tab_w, tab_h));

    // String labels (high string at top -> vis_row = nstr - 1 - st)
    for (st, lbl) in sg.string_labels.iter().take(nstr).enumerate() {
        let vis_row = (nstr - 1).saturating_sub(st);
        let y = top_y + vis_row as f32 * str_gap - 6.0;
        tab_el = tab_el.child(
            text(lbl.as_str())
                .font(theme.ui_font(9.5, 700.0))
                .color(theme.text_muted())
                .absolute(10.0, y),
        );
    }

    // Section captions: Strum & Picked
    tab_el = tab_el
        .child(
            text(tr("scaleGuide.strum"))
                .font(theme.ui_font(9.0, 700.0))
                .color(theme.text_muted())
                .absolute(strum_x - 16.0, 4.0),
        )
        .child(
            text(tr("scaleGuide.picked"))
                .font(theme.ui_font(9.0, 700.0))
                .color(theme.text_muted())
                .absolute(picked_start_x - 8.0, 4.0),
        );

    // Strum column frets
    for (st, &fr) in shape.frets.iter().take(nstr).enumerate() {
        let vis_row = (nstr - 1).saturating_sub(st);
        let y = top_y + vis_row as f32 * str_gap - 7.0;
        let lbl = if fr < 0 { "×".to_string() } else { format!("{fr}") };
        tab_el = tab_el.child(
            text(lbl)
                .font(theme.ui_font(10.5, 700.0))
                .color(if fr < 0 { theme.text_muted() } else { theme.text() })
                .absolute(strum_x - 9.0, y)
                .size(18.0, 14.0)
                .align(Align::Center)
                .align_y(Align::Center)
                .fill(theme.card()),
        );
    }

    // Picked steps
    for (i, &(st, fr)) in picked.iter().enumerate() {
        let vis_row = (nstr - 1).saturating_sub(st);
        let x = picked_start_x + i as f32 * step_w;
        let y = top_y + vis_row as f32 * str_gap - 7.0;
        tab_el = tab_el.child(
            text(format!("{fr}"))
                .font(theme.ui_font(10.5, 700.0))
                .color(theme.text())
                .absolute(x - 9.0, y)
                .size(18.0, 14.0)
                .align(Align::Center)
                .align_y(Align::Center)
                .fill(theme.card()),
        );
    }

    let frets_play = shape.frets.clone();
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.tab"))
                        .font(theme.ui_font(10.0, 800.0).tracking(1.0))
                        .color(theme.accent()),
                )
                .child(
                    text(if !shape.caged.is_empty() {
                        tr_args("common.shape3", &[("caged", &shape.caged)])
                    } else {
                        sg.summary_name.clone()
                    })
                    .font(theme.title_font(12.5))
                    .color(theme.text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "sg/chord-tab-play",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-play"),
                    Some(tr("common.play")),
                    None,
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto
                            .scale_guide_play_chord_frets(&s.client.ext.scale_guide, &frets_play);
                    },
                )),
        )
        .child(
            row()
                .key("sg/chord-tab/scroll")
                .w_full()
                .min_w(0.0)
                .scroll_x()
                .scroll_x_wheel(true)
                .scroll_edge_fade(16.0)
                .child(tab_el),
        )
}

/// Run Tablature card for Scale positions (`position > 0`) and single-chord Arpeggios (`runTab.ts`).
pub fn build_run_tab_card(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;

    if sg.mode == "chord" || sg.progression_run.is_some() {
        return el();
    }

    let Some(run) = &sg.run else {
        return el();
    };

    if run.steps.is_empty() || run.notes.is_empty() {
        return el();
    }

    let nstr = sg.string_labels.len().clamp(4, 8);
    let pad_l = 44.0_f32;
    let step_w = 26.0_f32;
    let top_y = 28.0_f32;
    let str_gap = 16.0_f32;
    let bottom_y = top_y + (nstr - 1) as f32 * str_gap;
    let tab_w = (pad_l + 18.0 + run.steps.len() as f32 * step_w + 18.0).max(460.0);
    let tab_h = bottom_y + 26.0;

    let mut sh = Shape::new().view_box(tab_w, tab_h);
    let line_col = set_alpha(theme.text(), 0.25);
    let bar_col = set_alpha(theme.text(), 0.45);

    for row_i in 0..nstr {
        let y = top_y + row_i as f32 * str_gap;
        sh = sh.line([pad_l, y], [tab_w - 12.0, y], 1.0, LineCap::Butt, line_col);
    }

    sh = sh.line([pad_l, top_y], [pad_l, bottom_y], 1.5, LineCap::Butt, bar_col);
    sh = sh.line(
        [tab_w - 12.0, top_y],
        [tab_w - 12.0, bottom_y],
        2.0,
        LineCap::Butt,
        bar_col,
    );

    let mut tab_el = el().size(tab_w, tab_h).child(canvas(sh).size(tab_w, tab_h));

    // String names on the left
    for (st, lbl) in sg.string_labels.iter().take(nstr).enumerate() {
        let vis_row = (nstr - 1).saturating_sub(st);
        let y = top_y + vis_row as f32 * str_gap - 6.0;
        tab_el = tab_el.child(
            text(lbl.as_str())
                .font(theme.ui_font(9.5, 700.0))
                .color(theme.text_muted())
                .absolute(10.0, y),
        );
    }

    // Steps along the tab
    for (step_idx, step) in run.steps.iter().enumerate() {
        let Some(note) = run.notes.get(step.note) else {
            continue;
        };

        if note.string < 0 || note.string as usize >= nstr {
            continue;
        }

        let vis_row = (nstr - 1).saturating_sub(note.string as usize);
        let x = pad_l + 22.0 + step_idx as f32 * step_w;
        let y = top_y + vis_row as f32 * str_gap - 7.5;
        let playing_now = sg.step_sounding(step_idx);

        // Pick stroke above
        let g = stroke_glyph(&step.stroke);

        if !g.is_empty() {
            tab_el = tab_el.child(
                text(g)
                    .font(theme.ui_font(9.0, 700.0))
                    .color(if playing_now {
                        theme.accent()
                    } else {
                        theme.text_muted()
                    })
                    .absolute(x - 7.0, 4.0)
                    .size(14.0, 14.0)
                    .align(Align::Center),
            );
        }

        // Fret number on string line
        let (bg, fg) = if playing_now {
            (theme.accent(), theme.on_accent())
        } else if note.is_root {
            (theme.accent_tint(), theme.accent())
        } else {
            (theme.card(), theme.text())
        };
        tab_el = tab_el.child(
            text(format!("{}", note.fret))
                .font(theme.ui_font(10.5, 800.0))
                .color(fg)
                .absolute(x - 9.5, y)
                .size(19.0, 15.0)
                .radius(4.0)
                .align(Align::Center)
                .align_y(Align::Center)
                .fill(bg),
        );

        // Interval tag underneath
        if !note.interval.is_empty() {
            tab_el = tab_el.child(
                text(note.interval.as_str())
                    .font(theme.ui_font(8.0, 600.0))
                    .color(if note.is_root {
                        theme.accent()
                    } else {
                        theme.text_muted()
                    })
                    .absolute(x - 10.0, bottom_y + 8.0)
                    .size(20.0, 12.0)
                    .align(Align::Center),
            );
        }
    }

    let range_txt = tr_args(
        "scaleGuide.frets",
        &[("fretFrom", &run.fret_from), ("fretTo", &run.fret_to)],
    );
    let busy = sg.play_busy();
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.tab"))
                        .font(theme.ui_font(10.0, 800.0).tracking(1.0))
                        .color(theme.accent()),
                )
                .child(text(run.name.as_str()).font(theme.title_font(12.5)).color(theme.text()))
                .child(
                    text(format!("· {range_txt}"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "sg/run-tab-play",
                    theme,
                    &s.assets,
                    if busy { ButtonLook::Active } else { ButtonLook::Edged },
                    Some(if busy { "ui-stop" } else { "ui-play" }),
                    Some(if busy { tr("common.stop") } else { tr("common.play") }),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        if s.client.ext.scale_guide.play_busy() {
                            s.client.ext.scale_guide.play_requested_at = None;
                            s.proto.stop_scale_guide();
                        } else {
                            s.client.ext.scale_guide.play_requested_at = Some(std::time::Instant::now());
                            s.proto.scale_guide_play(&s.client.ext.scale_guide);
                        }
                    },
                )),
        )
        .child(
            row()
                .key("sg/run-tab/scroll")
                .w_full()
                .min_w(0.0)
                .scroll_x()
                .scroll_x_wheel(true)
                .scroll_edge_fade(16.0)
                .child(tab_el),
        )
}

/// Flowed multi-bar Progression Arpeggio Tablature (`progressionTab.ts`).
pub fn build_progression_tab_card(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let Some(pr) = &sg.progression_run else {
        return el();
    };

    if pr.bars.is_empty() {
        return el();
    }

    let nstr = sg.string_labels.len().clamp(4, 8);
    let str_gap = 15.0_f32;
    let top_y = 22.0_f32;
    let bottom_y = top_y + (nstr - 1) as f32 * str_gap;
    let bar_h = bottom_y + 16.0;
    let step_w = 24.0_f32;

    let mut bars_wrap = row().w_full().gap(10.0).flex_wrap();

    for bar in &pr.bars {
        let active_bar = sg.progression_step as usize == bar.chord;
        let pad_l = 32.0_f32;
        let bar_w = (pad_l + 14.0 + (bar.count.max(4) as f32) * step_w + 14.0).max(160.0);

        let mut sh = Shape::new().view_box(bar_w, bar_h);
        let line_col = set_alpha(theme.text(), 0.24);
        let bar_col = set_alpha(theme.text(), 0.45);

        for row_i in 0..nstr {
            let y = top_y + row_i as f32 * str_gap;
            sh = sh.line([pad_l, y], [bar_w - 8.0, y], 1.0, LineCap::Butt, line_col);
        }

        sh = sh.line([pad_l, top_y], [pad_l, bottom_y], 1.4, LineCap::Butt, bar_col);
        sh = sh.line(
            [bar_w - 8.0, top_y],
            [bar_w - 8.0, bottom_y],
            1.4,
            LineCap::Butt,
            bar_col,
        );

        let mut measure = el().size(bar_w, bar_h).child(canvas(sh).size(bar_w, bar_h));

        for (st, lbl) in sg.string_labels.iter().take(nstr).enumerate() {
            let vis_row = (nstr - 1).saturating_sub(st);
            let y = top_y + vis_row as f32 * str_gap - 5.5;
            measure = measure.child(
                text(lbl.as_str())
                    .font(theme.ui_font(8.5, 700.0))
                    .color(theme.text_muted())
                    .absolute(6.0, y),
            );
        }

        if bar.count == 0 {
            measure = measure.child(
                text(tr("scaleGuide.noRun"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted())
                    .absolute(pad_l + 14.0, (top_y + bottom_y) * 0.5 - 6.0),
            );
        } else {
            for rel in 0..bar.count {
                let global_step = bar.from + rel;
                let Some(step) = pr.steps.get(global_step) else {
                    continue;
                };
                let Some(note) = pr.notes.get(step.note) else {
                    continue;
                };

                if note.string < 0 || note.string as usize >= nstr {
                    continue;
                }

                let vis_row = (nstr - 1).saturating_sub(note.string as usize);
                let x = pad_l + 16.0 + rel as f32 * step_w;
                let y = top_y + vis_row as f32 * str_gap - 7.0;
                let playing_now = sg.step_sounding(global_step);

                let g = stroke_glyph(&step.stroke);

                if !g.is_empty() {
                    measure = measure.child(
                        text(g)
                            .font(theme.ui_font(8.5, 700.0))
                            .color(if playing_now {
                                theme.accent()
                            } else {
                                theme.text_muted()
                            })
                            .absolute(x - 6.0, 2.0)
                            .size(12.0, 12.0)
                            .align(Align::Center),
                    );
                }

                let (bg, fg) = if playing_now {
                    (theme.accent(), theme.on_accent())
                } else if note.is_root {
                    (theme.accent_tint(), theme.accent())
                } else {
                    (theme.input(), theme.text())
                };
                measure = measure.child(
                    text(format!("{}", note.fret))
                        .font(theme.ui_font(10.0, 800.0))
                        .color(fg)
                        .absolute(x - 8.5, y)
                        .size(17.0, 14.0)
                        .radius(4.0)
                        .align(Align::Center)
                        .align_y(Align::Center)
                        .fill(bg),
                );
            }
        }

        let bar_idx = bar.chord;
        let sub = if !bar.run.is_empty() && bar.fret_to > 0 {
            format!("{} ({}–{})", bar.run, bar.fret_from, bar.fret_to)
        } else {
            bar.run.clone()
        };
        bars_wrap = bars_wrap.child(
            col()
                .key(format!("sg/ptab/bar/{bar_idx}"))
                .role("button")
                .focusable(true)
                .padding(8.0)
                .gap(4.0)
                .radius(8.0)
                .fill(if active_bar { theme.accent_tint() } else { theme.input() })
                .border(
                    if active_bar { 1.5 } else { 1.0 },
                    if active_bar { theme.accent() } else { theme.border() },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.scale_guide.progression_step = bar_idx as i32;
                    sg_commit(s);
                    s.client.ext.scale_guide.play_requested_at = Some(std::time::Instant::now());
                    s.proto.scale_guide_play_bar(&s.client.ext.scale_guide, bar_idx);
                })
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(bar.numeral.as_str())
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.text_muted()),
                        )
                        .child(
                            text(bar.name.as_str())
                                .font(theme.title_font(12.0))
                                .color(if active_bar { theme.accent() } else { theme.text() }),
                        )
                        .child(if !sub.is_empty() {
                            text(sub).font(theme.ui_font(9.0, 500.0)).color(theme.text_muted())
                        } else {
                            el()
                        }),
                )
                .child(measure),
        );
    }

    let range_txt = tr_args(
        "scaleGuide.frets",
        &[("fretFrom", &pr.fret_from), ("fretTo", &pr.fret_to)],
    );
    let busy = sg.play_busy();
    col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.tab"))
                        .font(theme.ui_font(10.0, 800.0).tracking(1.0))
                        .color(theme.accent()),
                )
                .child(text(pr.name.as_str()).font(theme.title_font(12.5)).color(theme.text()))
                .child(
                    text(format!("· {range_txt}"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "sg/ptab-play",
                    theme,
                    &s.assets,
                    if busy { ButtonLook::Active } else { ButtonLook::Edged },
                    Some(if busy { "ui-stop" } else { "ui-play" }),
                    Some(if busy { tr("common.stop") } else { tr("common.play") }),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        if s.client.ext.scale_guide.play_busy() {
                            s.client.ext.scale_guide.play_requested_at = None;
                            s.proto.stop_scale_guide();
                        } else {
                            s.client.ext.scale_guide.play_requested_at = Some(std::time::Instant::now());
                            s.proto.scale_guide_play(&s.client.ext.scale_guide);
                        }
                    },
                )),
        )
        .child(bars_wrap)
}

#[allow(dead_code)]
pub fn chromatic_name(pc: usize) -> &'static str {
    CHROMATIC_SHARP[pc % 12]
}
