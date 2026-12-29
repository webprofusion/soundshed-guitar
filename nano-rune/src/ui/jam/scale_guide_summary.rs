use super::*;
use crate::ui::scroll_bar::ScrollBar;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_scale_guide_page(
    s: &AppState,
    theme: &Theme,
    sg: &crate::model_ext::ScaleGuideState,
    scale_mode: bool,
    chord_mode: bool,
    arp_mode: bool,
    avail: f32,
    // The lines of controls; the last stands on the neck.
    mut over: Vec<El>,
    steps_row: El,
    fretboard: El,
) -> El {
    let label = |t: &str| {
        text(t)
            .font(theme.ui_font(10.0, 700.0).tracking(0.6))
            .color(theme.text_muted())
    };
    let heard = &s.client.ext.tuner;
    // 12-spoke Chromatic Live Chord Wheel (`chordWheel.ts`)
    let wheel_sz = 92.0_f32;
    let wcx = wheel_sz * 0.5;
    let wcy = wheel_sz * 0.5;
    let root_pc = sg.key_pitch_class() as usize;
    let mut wsh = Shape::new().view_box(wheel_sz, wheel_sz);
    wsh = fill_circle(wsh, [wcx, wcy], 18.0, set_alpha(theme.text(), 0.06));
    let total_e: f32 = sg.live_chroma.iter().sum::<f32>().max(0.001);

    for i in 0..12usize {
        let pc = (root_pc + i) % 12;
        let ang = (i as f32 / 12.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let share = (sg.live_chroma[pc] / total_e).clamp(0.0, 1.0);
        let len = 18.0 + (share / 0.30).clamp(0.0, 1.0) * 22.0;
        let col = if i == 0 {
            theme.accent()
        } else if share > 0.10 {
            theme.warning()
        } else {
            set_alpha(theme.text_muted(), 0.35)
        };
        wsh = wsh.line(
            [wcx + ang.cos() * 18.0, wcy + ang.sin() * 18.0],
            [wcx + ang.cos() * len, wcy + ang.sin() * len],
            if share > 0.08 { 2.8 } else { 1.4 },
            LineCap::Round,
            col,
        );
    }

    let chord_wheel = el()
        .size(wheel_sz, wheel_sz)
        .center()
        .child(canvas(wsh).size(wheel_sz, wheel_sz))
        .child(
            text(sg.key.as_str())
                .font(theme.ui_font(11.0, 800.0))
                .color(theme.accent()),
        );

    // Summary card, as the WebView's `sg-summary`: the root in a large badge, what is shown and
    // its tones, then its steps / chords / formula, then a quick reference.
    let root_name = sg.scale_notes.first().cloned().unwrap_or_else(|| sg.key.clone());
    let kind_lbl = if arp_mode {
        tr("common.arpeggio")
    } else if chord_mode {
        tr("common.chord")
    } else {
        tr("common.scale")
    };
    let shown_name = if !sg.summary_name.is_empty() {
        sg.summary_name.clone()
    } else {
        let (catalog, raw) = if scale_mode {
            (&sg.scales, &sg.scale)
        } else {
            (&sg.chords, &sg.chord)
        };
        catalog
            .iter()
            .find(|(id, _)| id == raw)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| raw.clone())
    };
    // A scale reads up to its octave; a chord is just its tones.
    let mut tone_names = sg.scale_notes.clone();

    if scale_mode && !tone_names.is_empty() {
        tone_names.push(root_name.clone());
    }

    let info_lbl = if !scale_mode {
        tr("common.formula")
    } else if !sg.diatonic_details.is_empty() {
        tr("common.chords")
    } else {
        tr("common.steps")
    };
    let mut info = row().w_full().gap(6.0).flex_wrap();
    // A chord's pills stay on one line: the card gives the column their width.
    let mut info_w = 180.0_f32;

    if !scale_mode {
        info = row().gap(6.0);
        info_w = info_w.max(sg.scale_notes.len() as f32 * 62.0);

        for (i, n) in sg.scale_notes.iter().enumerate() {
            let iv = sg.tone_intervals.get(i).cloned().unwrap_or_default();
            info = info.child(
                row()
                    .px(8.0)
                    .h(24.0)
                    .gap(5.0)
                    .center_y()
                    .radius(12.0)
                    .fill(if i == 0 { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if i == 0 { theme.accent() } else { theme.border() })
                    .child(text(iv).font(theme.ui_font(10.0, 800.0)).color(theme.text()))
                    .child(
                        text(n.as_str())
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }
    } else if !sg.diatonic_details.is_empty() {
        // Each of the scale's chords opens in Chords.
        for (idx, (cname, numeral, quality, root_pc)) in sg.diatonic_details.iter().enumerate() {
            let q_c = quality.clone();
            let pc = *root_pc;
            info = info.child(
                row()
                    .key(format!("sg/dia/{idx}"))
                    .role("button")
                    .focusable(true)
                    .px(10.0)
                    .h(26.0)
                    .center_y()
                    .radius(13.0)
                    .fill(if idx == 0 { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if idx == 0 { theme.accent() } else { theme.border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .help(tr_args("scaleGuide.openInChords", &[("numeral", &numeral)]))
                    .on_press(move |s: &mut AppState| {
                        let g = &mut s.client.ext.scale_guide;
                        g.mode = "chord".to_string();
                        g.set_key_pitch_class(pc);
                        g.chord = q_c.clone();
                        g.progression.clear();
                        sg_commit(s);
                    })
                    .child(
                        text(cname.as_str())
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text()),
                    ),
            );
        }
    } else {
        info = info.child(
            text(sg.steps.as_str())
                .font(theme.ui_font(15.0, 600.0).tracking(2.0))
                .color(theme.text()),
        );
    }

    let reference = if arp_mode {
        if !sg.arpeggio_advice.is_empty() {
            sg.arpeggio_advice.clone()
        } else {
            sg.summary_text.clone()
        }
    } else if chord_mode {
        if !sg.progression.is_empty() {
            tr_args(
                "jam.nextStepThroughEachChord",
                &[("progressionNext", &sg.progression_next)],
            )
        } else if sg.view_position > 0 {
            tr("jam.numbersAreFingersIsA").to_string()
        } else {
            tr("scaleGuide.pickAShapeToSeeOne").to_string()
        }
    } else if sg.steps.is_empty() {
        tr("jam.pickAPositionForOne").to_string()
    } else {
        tr_args("scaleGuide.stepsPickAPositionFor", &[("steps", &sg.steps)])
    };
    // With no room for its parts side by side, the card puts them on lines of their own.
    let roomy = avail >= if sg.listen_enabled { 870.0 } else { 590.0 } + info_w;
    let reference_w = 250.0_f32.min((avail - 24.0).max(0.0));
    let divider = || roomy.then(|| el().w(1.0).h_full().min_h(56.0).fill(theme.border()));

    let mut summary_card = row()
        .w_full()
        .padding(12.0)
        .gap(16.0)
        .center_y()
        .flex_wrap()
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            el().key("sg/audition-root")
                .size(56.0, 56.0)
                .radius(28.0)
                .center()
                .fill(theme.accent())
                .cursor(Cursor::Pointer)
                .help(tr("jam.clickToAuditionCurrentScale"))
                .on_press(|s: &mut AppState| {
                    let g = &s.client.ext.scale_guide;

                    if g.play_busy() {
                        s.proto.stop_scale_guide();
                    } else {
                        s.proto.scale_guide_play(g);
                    }
                })
                .child(
                    text(root_name.as_str())
                        .font(theme.ui_font(26.0, 700.0))
                        .color(theme.on_accent()),
                ),
        )
        .child(
            col()
                .w(200.0)
                .gap(4.0)
                .child(label(kind_lbl))
                .child(
                    text(shown_name)
                        .font(theme.title_font(19.0))
                        .color(theme.text())
                        .w_full()
                        .wrap(),
                )
                .child(
                    text(tone_names.join("  "))
                        .font(theme.ui_font(12.0, 500.0).tracking(1.5))
                        .color(theme.text_secondary()),
                ),
        )
        .children(divider())
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(if roomy && scale_mode { 0.0 } else { info_w })
                .gap(8.0)
                .child(label(info_lbl))
                .child(info),
        );

    if sg.listen_enabled {
        summary_card = summary_card.children(divider()).child(
            row().gap(10.0).center_y().child(chord_wheel).child(
                col()
                    .w(140.0)
                    .gap(3.0)
                    .child(label(tr("jam.listening")))
                    .child(if !heard.heard_chord.is_empty() {
                        let (hc_root, hc_id) = (sg.heard_chord_root, sg.heard_chord_id.clone());
                        row()
                            .key("sg/heard-click")
                            .px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(theme.accent_tint())
                            .hover_border(theme.accent())
                            .cursor(Cursor::Pointer)
                            .help(tr("jam.clickToInspectThisDetected"))
                            .on_press(move |s: &mut AppState| {
                                // The chord as the engine heard it: its root and its chord id, not
                                // the name, whose spelling ("F♯m") Rune would have to parse back.
                                if let Some(root) = hc_root.filter(|_| !hc_id.is_empty()) {
                                    let g = &mut s.client.ext.scale_guide;
                                    g.mode = "chord".to_string();
                                    g.set_key_pitch_class(root);
                                    g.chord = hc_id.clone();
                                    g.progression.clear();
                                    sg_commit(s);
                                }
                            })
                            .child(
                                text(tr_args("jam.chord", &[("heardChord", &heard.heard_chord)]))
                                    .font(theme.ui_font(11.5, 700.0))
                                    .color(theme.accent()),
                            )
                    } else {
                        text(match crate::ui::scale_guide::active_heard_note(s) {
                            Some((_, midi, note)) => {
                                let octave = midi / 12 - 1;
                                let name = note.trim_end_matches(&octave.to_string());
                                tr_args("jam.note", &[("noteName", &name), ("octave", &octave)])
                            }
                            None => tr("jam.playGuitarToDetect").to_string(),
                        })
                        .font(theme.ui_font(11.5, 700.0))
                        .color(theme.text())
                    })
                    .child(if !heard.heard_key.is_empty() {
                        text(tr_args("jam.key", &[("heardKey", &heard.heard_key)]))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.accent())
                    } else {
                        el()
                    }),
            ),
        );
    }

    summary_card = summary_card.children(divider()).child(
        row()
            // Never narrower than it reads well: with less room it takes a line of its own.
            .w(reference_w)
            .min_w(reference_w)
            .grow(1.0)
            .gap(12.0)
            .child(icon_el(&s.assets, "guitar", 22.0, theme.text_secondary()))
            .child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(4.0)
                    .child(label(tr("common.quickReference")))
                    .child(
                        text(reference)
                            .font(theme.ui_font(11.5, 400.0))
                            .color(theme.text_secondary())
                            .w_full()
                            .wrap(),
                    ),
            ),
    );

    let phone = s.is_phone();
    let neck_bar = over.pop();
    let mut page = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(if phone { 8.0 } else { 14.0 })
        .gap(if phone { 8.0 } else { 10.0 })
        .key("sg/scroll")
        .scroll_with_bar(theme)
        .children(over);

    if !sg.progression_chords.is_empty() {
        page = page.child(steps_row);
    }

    if !scale_mode && s.sg_custom_prog_open {
        page = page.child(scale_guide_custom_prog::build_custom_progression_card(s, theme));
    }

    let heard_bar = crate::ui::scale_guide::build_heard_match_bar(s, theme);
    let chord_boxes = crate::ui::scale_guide::build_chord_boxes_section(s, theme);
    let chord_tab = crate::ui::scale_guide::build_chord_tab_card(s, theme);
    let run_tab = crate::ui::scale_guide::build_run_tab_card(s, theme);
    let prog_tab = crate::ui::scale_guide::build_progression_tab_card(s, theme);

    let has_chord_boxes = chord_mode && (!sg.progression_chord_items.is_empty() || !sg.shapes.is_empty());
    let chord_row_or_stack = if has_chord_boxes && avail >= 860.0 {
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(el().grow(1.0).min_w(0.0).child(chord_boxes))
            .child(el().w(450.0).child(chord_tab))
    } else {
        col().w_full().gap(10.0).child(chord_boxes).child(chord_tab)
    };

    // What is heard comes and goes, which on a phone would push the neck off its foot.
    let (over_neck, under_neck) = if phone {
        (None, Some(heard_bar))
    } else {
        (Some(heard_bar), None)
    };
    page.children(over_neck)
        .children(neck_bar)
        .child(fretboard)
        .children(under_neck)
        // An empty part would still take a gap of a phone's height.
        .children((!phone || chord_mode).then_some(chord_row_or_stack))
        .children((!phone || sg.run.is_some()).then_some(run_tab))
        .children((!phone || sg.progression_run.is_some()).then_some(prog_tab))
        .child(summary_card)
}
