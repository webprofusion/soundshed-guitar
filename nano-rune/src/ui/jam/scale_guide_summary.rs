use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_scale_guide_page(
    s: &AppState,
    theme: &Theme,
    sg: &crate::model_ext::ScaleGuideState,
    scale_mode: bool,
    chord_mode: bool,
    arp_mode: bool,
    avail: f32,
    header: El,
    bar: El,
    arp_own_row: bool,
    arp_bar: El,
    steps_row: El,
    neck_bar: El,
    fretboard: El,
) -> El {
    let label = |t: &str| {
        text(t)
            .font(theme.ui_font(10.0, 700.0).tracking(0.6))
            .color(theme.text_muted())
    };
    let heard = &s.client.ext.tuner;
    // Mini Chord Box Diagram (shown when `sg.current_chord_frets` is populated in Chord / Progression mode)
    let chord_box_el = if sg.current_chord_frets.len() >= 2 {
        // As the web UI's chordBox.ts: low string on the left (right for a left-handed player), from
        // the nut (above the capo) when the shape fits in the box, else from its lowest fret, x for
        // a muted string and o for an open one (at or below the capo).
        let frets = &sg.current_chord_frets;
        let nstr = frets.len();
        let capo = sg.capo.max(0);
        let fretted: Vec<i32> = frets.iter().copied().filter(|&f| f > capo).collect();
        let highest = fretted.iter().copied().max().unwrap_or(capo + 1);
        let base_f = if highest - capo <= 4 {
            capo + 1
        } else {
            fretted.iter().copied().min().unwrap_or(capo + 1)
        };
        let rows = (highest - base_f + 1).max(4);
        let cb_w = 104.0_f32;
        let cb_h = 92.0_f32;
        let mut csh = Shape::new().view_box(cb_w, cb_h);
        let x0 = 16.0_f32;
        let y0 = 18.0_f32;
        let gw = cb_w - 28.0;
        let gh = cb_h - 28.0;
        let sx = gw / (nstr - 1) as f32;
        let fy = gh / rows as f32;
        let at_nut = base_f == capo + 1;
        let string_x = |si: usize| x0 + (if sg.left_handed { nstr - 1 - si } else { si }) as f32 * sx;

        for si in 0..nstr {
            let x = string_x(si);
            csh = csh.line([x, y0], [x, y0 + gh], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.4));
        }

        for fi in 0..=rows {
            let y = y0 + fi as f32 * fy;
            let nut = fi == 0 && at_nut;
            csh = csh.line(
                [x0, y],
                [x0 + gw, y],
                if nut { 3.0 } else { 1.0 },
                LineCap::Butt,
                set_alpha(theme.text(), if nut { 0.8 } else { 0.3 }),
            );
        }

        for (si, &fr) in frets.iter().enumerate() {
            let x = string_x(si);

            if fr < 0 {
                let (c, r) = ([x, y0 - 8.0], 3.0_f32);
                let col = set_alpha(theme.text(), 0.7);
                csh = csh.line([c[0] - r, c[1] - r], [c[0] + r, c[1] + r], 1.4, LineCap::Round, col);
                csh = csh.line([c[0] - r, c[1] + r], [c[0] + r, c[1] - r], 1.4, LineCap::Round, col);
            } else if fr <= capo {
                csh = fill_circle(csh, [x, y0 - 8.0], 3.5, theme.info_col());
            } else {
                let y = y0 + ((fr - base_f) as f32 + 0.5) * fy;
                csh = fill_circle(csh, [x, y], (fy * 0.4).min(5.0), theme.accent());
            }
        }

        let base_f = if at_nut { 1 } else { base_f };
        col()
            .padding(6.0)
            .gap(2.0)
            .items_center()
            .radius(8.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(
                text(if base_f > 1 {
                    tr_args("jam.chordFr", &[("fret", &base_f)])
                } else {
                    tr("jam.chordBox").to_string()
                })
                .font(theme.ui_font(8.0, 700.0))
                .color(theme.text_muted()),
            )
            .child(canvas(csh).size(cb_w, cb_h))
    } else {
        el()
    };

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

    if !scale_mode {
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
    let roomy = avail >= 820.0;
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
                .min_w(if roomy { 0.0 } else { 180.0 })
                .gap(8.0)
                .child(label(info_lbl))
                .child(info),
        )
        .child(chord_box_el);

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
                        text(if heard.detected {
                            tr_args("jam.note", &[("noteName", &heard.note_name), ("octave", &heard.octave)])
                        } else {
                            tr("jam.playGuitarToDetect").to_string()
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
            .w(250.0)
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

    let mut page = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .child(header)
        .child(bar);

    if arp_own_row {
        page = page.child(arp_bar);
    }

    if !sg.progression_chords.is_empty() {
        page = page.child(steps_row);
    }

    if !scale_mode && s.sg_custom_prog_open {
        let degrees = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let quals = ["", "m", "7", "maj7", "m7", "dim", "sus4", "5"];
        let deg_lbl = degrees.get(s.sg_custom_deg_idx).copied().unwrap_or("I");
        let qual_lbl = quals.get(s.sg_custom_qual_idx).copied().unwrap_or("");
        let qual_disp = if qual_lbl.is_empty() { "maj" } else { qual_lbl };
        let custom_card = col()
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(fit_row(s, "sg/builder", || {
                row()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(tr("jam.chordBuilder"))
                            .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                            .color(theme.text_muted()),
                    )
                    .child(dropdown(
                        "sg/cp-deg",
                        s,
                        theme,
                        deg_lbl,
                        Some(58.0),
                        24.0,
                        degrees
                            .iter()
                            .enumerate()
                            .map(|(i, d)| DropdownItem::new(*d, i == s.sg_custom_deg_idx))
                            .collect(),
                        |s, i| s.sg_custom_deg_idx = i,
                    ))
                    .child(dropdown(
                        "sg/cp-qual",
                        s,
                        theme,
                        qual_disp,
                        Some(72.0),
                        24.0,
                        quals
                            .iter()
                            .enumerate()
                            .map(|(i, q)| {
                                DropdownItem::new(if q.is_empty() { "maj" } else { *q }, i == s.sg_custom_qual_idx)
                            })
                            .collect(),
                        |s, i| s.sg_custom_qual_idx = i,
                    ))
                    .child(skinned_button(
                        "sg/cp-add-chord",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-plus"),
                        Some(tr("jam.append")),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            let d = degrees.get(s.sg_custom_deg_idx).copied().unwrap_or("I");
                            let q = quals.get(s.sg_custom_qual_idx).copied().unwrap_or("");

                            // As the web UI's romanToken writes them: "vi", "ii7", "vii°".
                            let token = match q {
                                "m" => d.to_lowercase(),
                                "m7" => format!("{}7", d.to_lowercase()),
                                "dim" => format!("{}°", d.to_lowercase()),
                                _ => format!("{d}{q}"),
                            };

                            let cur = s.sg_custom_prog_chords.text.trim().to_string();
                            let next = if cur.is_empty() {
                                token
                            } else {
                                format!("{cur}, {token}")
                            };
                            s.sg_custom_prog_chords = crate::text_field::TextEdit::new(&next);
                        },
                    ))
            }))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        row()
                            .w(160.0)
                            .h(28.0)
                            .px(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.sg_custom_prog_name, theme.ui_font(11.0, 500.0))
                                    .single_line()
                                    .label(tr("jam.progressionName"))
                                    .placeholder(tr("jam.progressionName2"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.sg_custom_prog_name),
                            ),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .h(28.0)
                            .px(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.sg_custom_prog_chords, theme.ui_font(11.0, 400.0))
                                    .single_line()
                                    .label(tr("jam.romanNumeralChords"))
                                    .placeholder(tr("jam.chordsEGIV"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.sg_custom_prog_chords),
                            ),
                    )
                    .child(skinned_button(
                        "sg/custom-prog-save",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-save"),
                        Some(tr("common.save")),
                        None,
                        28.0,
                        10.5,
                        s.sg_custom_prog_name.text.trim().is_empty() || s.sg_custom_prog_chords.text.trim().is_empty(),
                        |s| {
                            let name = s.sg_custom_prog_name.text.trim().to_string();
                            let chords: Vec<String> = s
                                .sg_custom_prog_chords
                                .text
                                .split(|c: char| c == ',' || c == '-' || c.is_whitespace())
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();

                            if !name.is_empty() && !chords.is_empty() {
                                let existing_ids: std::collections::HashSet<&str> = s
                                    .client
                                    .ext
                                    .scale_guide
                                    .user_progressions
                                    .iter()
                                    .map(|(id, _, _)| id.as_str())
                                    .collect();
                                let mut n = existing_ids.len() + 1;
                                let mut new_id = format!("p{n}");

                                while existing_ids.contains(new_id.as_str()) {
                                    n += 1;
                                    new_id = format!("p{n}");
                                }

                                // Persist the view selection first so the engine's scaleGuide.view
                                // already names `u:{new_id}` before scaleGuideProgressionAction
                                // writes scaleGuide.progressions and broadcasts appSettings.
                                s.client.ext.scale_guide.user_progressions.push((
                                    new_id.clone(),
                                    name.clone(),
                                    chords.clone(),
                                ));
                                s.client.ext.scale_guide.progression = format!("u:{new_id}");
                                s.client.ext.scale_guide.progression_step = 0;
                                s.client.ext.scale_guide.progression_anchor_step = 0;
                                sg_commit(s);
                                s.proto.scale_guide_progression_action(json!({
                                    "action": "save",
                                    "progression": {
                                        "id": new_id,
                                        "name": name,
                                        "chords": chords,
                                    }
                                }));
                            }

                            s.sg_custom_prog_name = crate::text_field::TextEdit::new("");
                            s.sg_custom_prog_chords = crate::text_field::TextEdit::new("");
                            s.sg_custom_prog_open = false;
                        },
                    ))
                    .child(if let Some(uid) = sg.progression.strip_prefix("u:") {
                        let del_id = uid.to_string();
                        skinned_button(
                            "sg/custom-prog-del",
                            theme,
                            &s.assets,
                            ButtonLook::Danger,
                            Some("ui-trash"),
                            Some(tr("jam.deleteCurrent")),
                            None,
                            28.0,
                            10.5,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("jam.deleteCurrent"),
                                    tr("jam.deleteCurrent"),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteScaleProgression(del_id.clone()),
                                );
                            },
                        )
                    } else {
                        el()
                    }),
            );
        page = page.child(custom_card);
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

    page.child(heard_bar)
        .child(neck_bar)
        .child(fretboard)
        .child(chord_row_or_stack)
        .child(run_tab)
        .child(prog_tab)
        .child(summary_card)
}
