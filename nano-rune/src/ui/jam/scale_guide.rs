use super::*;

pub(super) fn build_scale_guide_section(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let phone = s.is_phone();
    let scale_mode = sg.mode == "scale";
    let chord_mode = sg.mode == "chord";
    let arp_mode = sg.mode == "arpeggio";
    // Chords and Arpeggios take one chord on a root, or a progression in a key (as the WebView).
    let single_chord = !scale_mode && sg.progression.is_empty();
    let label = |t: &str| {
        text(t.to_uppercase())
            .font(theme.ui_font(9.5, 700.0).tracking(0.9))
            .color(theme.text_muted())
    };

    // Scales / Chords / Arpeggios: large underlined tabs (the WebView's `.sg-tab`).
    let mode_tab = |id: &'static str, lbl: &'static str| {
        let on = sg.mode == id;
        col()
            .key(format!("sg/m/{id}"))
            .role("tab")
            .focusable(true)
            .gap(7.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| set_guide_mode(s, id))
            .child(text(lbl).font(theme.ui_font(15.0, 700.0).tracking(1.0)).color(if on {
                theme.text()
            } else {
                theme.text_muted()
            }))
            .child(
                el().w_full()
                    .h(2.0)
                    .radius(1.0)
                    .fill(if on { theme.accent() } else { Color::TRANSPARENT }),
            )
    };

    // The page's width, as the fretboard measured it: rows that would not fit split in two
    // (a wrapping row does not wrap inside the page's scroll view).
    let avail = s.dynamic_widths.get("sg_neck").copied().unwrap_or(1000.0);
    let tight_sg = avail < 760.0 || s.viewport[1] < 460.0;
    let ctrl_h = if tight_sg { 26.0 } else { 32.0 };
    let bar_gap = if tight_sg { 6.0 } else { 10.0 };
    let mut bar = row().w_full().center_y().gap(bar_gap).flex_wrap();
    bar = bar
        .child(label(if single_chord {
            tr("common.root")
        } else {
            tr("common.key")
        }))
        .child(key_dropdown(s, theme, 88.0));

    if scale_mode {
        bar = bar.child(
            row()
                .gap(10.0)
                .center_y()
                .child(label(tr("common.scale")))
                .child(scale_dropdown(s, theme, 244.0)),
        );
    } else {
        bar = bar
            .child(label(tr("common.play")))
            .child(progression_dropdown(s, theme))
            .children(edit_progression_button(s, theme, ctrl_h));

        if single_chord {
            bar = bar
                .child(label(tr("common.chord")))
                .child(chord_dropdown(s, theme, 200.0));
        }
    }

    let arp_own_row = arp_mode && avail < 1000.0;
    let mut arp_bar = row().w_full().center_y().gap(10.0).flex_wrap();

    if arp_mode {
        arp_bar = arp_bar.child(label(tr("common.style"))).child(segmented(
            "sg/arp",
            theme,
            &arpeggio_style_names(),
            arpeggio_style(sg),
            32.0,
            set_arpeggio_style,
        ));

        if let Some((choices, active)) = arpeggio_strings(sg) {
            arp_bar = arp_bar.child(label(tr("common.strings"))).child(segmented(
                "sg/as",
                theme,
                &choices.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
                active,
                ctrl_h,
                move |s, i| set_arpeggio_strings(s, choices[i]),
            ));
        }

        if !arp_own_row {
            bar = bar.child(arp_bar);
            arp_bar = row();
        }
    }

    // A progression's chords, the current one lit, with back / forward / restart.
    let steps_row = if !sg.progression_chords.is_empty() {
        let count = sg.progression_chords.len() as i32;
        let mut r = row().w_full().center_y().gap(5.0).flex_wrap();

        for (idx, ch) in sg.progression_chords.iter().enumerate() {
            let active = sg.progression_step == idx as i32;
            let done = (idx as i32) < sg.progression_step;
            let numeral = sg.progression_chord_items.get(idx).map(|c| c.numeral.as_str());
            r = r.child(
                row()
                    .key(format!("sg/pr-s/{idx}"))
                    .role("button")
                    .focusable(true)
                    .h(28.0)
                    .px(10.0)
                    .gap(5.0)
                    .center_y()
                    .radius(theme.corner(8.0))
                    .fill(if active { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if active { theme.accent() } else { theme.border() })
                    .hover_border(theme.accent())
                    .opacity(if done { 0.7 } else { 1.0 })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.client.ext.scale_guide.progression_step = idx as i32;
                        s.proto.scale_guide_view(&s.client.ext.scale_guide);
                    })
                    .child(text(ch.as_str()).font(theme.ui_font(12.0, 700.0)).color(theme.text()))
                    .children(
                        numeral
                            .filter(|n| !n.is_empty())
                            .map(|n| text(n).font(theme.ui_font(10.5, 500.0)).color(theme.text_muted())),
                    ),
            );
        }

        r.child(el().w(6.0))
            .child(skinned_button(
                "sg/pr-prev",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-prev"),
                None,
                Some(28.0),
                26.0,
                10.0,
                false,
                move |s| {
                    s.client.ext.scale_guide.progression_step =
                        (s.client.ext.scale_guide.progression_step - 1).rem_euclid(count);
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ))
            .child(skinned_button(
                "sg/pr-next",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-next"),
                None,
                Some(28.0),
                26.0,
                10.0,
                false,
                move |s| {
                    s.client.ext.scale_guide.progression_step = (s.client.ext.scale_guide.progression_step + 1) % count;
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ))
            .child(skinned_button(
                "sg/pr-first",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some("↺"),
                Some(28.0),
                26.0,
                10.0,
                false,
                |s| {
                    s.restart_scale_guide_round();
                    s.client.ext.scale_guide.progression_step = 0;
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ))
            .children(sg.listen_enabled.then(|| {
                text(tr_args("scaleGuide.round", &[("value", &s.scale_guide_round())]).to_uppercase())
                    .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                    .color(theme.text_muted())
            }))
    } else {
        el()
    };

    let pos_seg = segmented(
        "sg/pos",
        theme,
        &position_names(sg),
        Some(shown_position(sg)),
        32.0,
        set_position,
    );
    let (dot_ids, dot_names) = dot_labels(sg);
    let dots_active = dot_ids.iter().position(|d| *d == sg.dots_mode).or(Some(0));
    let dots_seg = segmented("sg/d", theme, &dot_names, dots_active, 32.0, move |s, i| {
        set_dots(s, dot_ids[i])
    });
    let labelled = |name: &str, choices: El| row().center_y().gap(10.0).child(label(name)).child(choices);
    let neck_bar = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .flex_wrap()
        .child(labelled(
            if chord_mode {
                tr("common.shape")
            } else {
                tr("common.position")
            },
            pos_seg,
        ))
        .child(spacer())
        .child(labelled(tr("common.dots"), dots_seg));

    // Instrument setup (tuning, capo, hand) behind one button, as the WebView's `sg-setup`.
    let tuning_name = sg
        .tunings
        .iter()
        .find(|(id, _, _)| *id == sg.tuning)
        .map(|(_, n, _)| n.clone())
        .unwrap_or_else(|| sg.tuning.clone());
    let setup_lbl = if sg.capo > 0 {
        tr_args("jam.capo", &[("tuningName", &tuning_name), ("capo", &sg.capo)])
    } else {
        tuning_name
    };
    let setup_btn = row()
        .key("sg/setup")
        .role("button")
        .focusable(true)
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .fill(theme.input())
        .border(
            1.0,
            if s.sg_setup_open {
                theme.accent()
            } else {
                theme.border()
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(tr("jam.instrumentTuningCapoAndHand"))
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            s.anchor_rects.insert("sg/setup".to_string(), r);
            tx.live_only();
        })
        .on_press(|s: &mut AppState| s.sg_setup_open = !s.sg_setup_open)
        .child(icon_el(&s.assets, "guitar", 15.0, theme.text_secondary()))
        .child(text(setup_lbl).font(theme.ui_font(12.5, 600.0)).color(theme.text()))
        .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted()));

    let heard = &s.client.ext.tuner;

    // While Play runs, what is heard is the guide itself.
    let live_lbl = match crate::ui::scale_guide::active_heard_note(s) {
        Some(_) if sg.play_busy() => String::new(),
        Some(_) if !heard.heard_chord.is_empty() => heard.heard_chord.clone(),
        Some((_, _, note)) => note,
        None => String::new(),
    };

    let tabs = row()
        .center_y()
        .gap(if tight_sg { 12.0 } else { 22.0 })
        .child(mode_tab("scale", tr_upper("common.scales")))
        .child(mode_tab("chord", tr_upper("common.chords")))
        .child(mode_tab("arpeggio", tr_upper("common.arpeggios")));
    // What is heard takes the room the tabs and actions leave and moves neither as it comes and goes.
    // Too long for that, it wraps under the empty first item, out of sight: the bar below says it too.
    let hearing = row()
        .w(0.0)
        .min_w(0.0)
        .grow(1.0)
        .h(22.0)
        .flex_wrap()
        .clip_rounded(0.0)
        .child(el().w(0.0).h(22.0))
        .children((!live_lbl.is_empty()).then(|| {
            row().h(22.0).pl(if tight_sg { 6.0 } else { 16.0 }).center_y().child(
                el().px(8.0)
                    .py(3.0)
                    .radius(10.0)
                    .fill(set_alpha(theme.success(), 0.18))
                    .child(
                        text(tr_args("jam.hearing", &[("liveLbl", &live_lbl)]))
                            .font(theme.ui_font(10.5, 700.0))
                            .color(theme.success()),
                    ),
            )
        }));
    let tabs = row().center_y().gap(6.0).grow(1.0).child(tabs).child(hearing);
    let actions = || {
        let target_chord = if !chord_mode {
            None
        } else if !sg.progression_chords.is_empty() {
            sg.progression_chords
                .get(sg.progression_step.max(0) as usize)
                .or_else(|| sg.progression_chords.first())
                .cloned()
        } else if !sg.summary_name.is_empty() {
            Some(sg.summary_name.split(" · ").next().unwrap_or(&sg.key).to_string())
        } else if !sg.key.is_empty() {
            Some(sg.key.clone())
        } else {
            None
        };
        // One Play/Stop control, as the WebView's: a press while it sounds (or was just asked
        // for) stops it, so two quick presses never start overlapping runs.
        row()
            .center_y()
            .justify_end()
            .gap(bar_gap)
            .children(target_chord.map(|ch| {
                row()
                    .key("sg/play-readout")
                    .px(8.0)
                    .h(ctrl_h)
                    .gap(4.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(
                        text(tr("common.play"))
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text_muted()),
                    )
                    .child(text(ch).font(theme.ui_font(11.5, 700.0)).color(theme.accent()))
            }))
            .child(play_button(s, theme, ctrl_h, true))
            .children(
                (!tight_sg || avail >= 560.0).then(|| volume_slider(s, theme, if tight_sg { 56.0 } else { 72.0 })),
            )
            .child(listen_button(s, theme, ctrl_h, !tight_sg))
            .child(setup_btn)
    };
    // Tabs and actions share a line when they fit (including landscape phones like 740x360), else stack tightly.
    // A long tuning or chord name can still need more, and takes the actions to a line of their own.
    let header = if avail >= 620.0 {
        row()
            .w_full()
            .center_y()
            .gap(6.0)
            .flex_wrap()
            .child(tabs)
            .child(actions())
    } else {
        col()
            .w_full()
            .gap(if tight_sg { 5.0 } else { 10.0 })
            .child(tabs)
            .child(fit_row(s, "sg/actions", actions))
    };

    let fretboard = scale_guide_fretboard::build_scale_fretboard(s, theme, sg, arp_mode);

    if phone {
        let page = scale_guide_summary::build_scale_guide_page(
            s,
            theme,
            sg,
            scale_mode,
            chord_mode,
            arp_mode,
            avail,
            Vec::new(),
            steps_row,
            fretboard,
        );
        return col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(phone_guide_bar(s, theme, single_chord))
            .child(page);
    }

    let mut over = vec![header, bar];

    if arp_own_row {
        over.push(arp_bar);
    }

    over.push(neck_bar);
    scale_guide_summary::build_scale_guide_page(
        s, theme, sg, scale_mode, chord_mode, arp_mode, avail, over, steps_row, fretboard,
    )
}

/// Opens the editor on a new progression, a copy or one of the player's own.
fn edit_progression(s: &mut AppState, id: Option<String>, name: &str, chords: Vec<String>) {
    s.sg_custom_prog_edit_id = id;
    s.sg_custom_prog_name = crate::text_field::TextEdit::new(name);
    s.sg_custom_prog_chords = crate::text_field::TextEdit::new(chords.join(", "));
    s.sg_custom_prog_list = chords;
    s.sg_custom_prog_open = true;
    s.form_filled(OpenForm::Progression);
}

#[derive(Clone)]
enum ProgressionPick {
    None,
    Play(String),
    Write,
}

/// "Axis · I V vi IV".
fn progression_label(name: &str, numerals: &[String]) -> String {
    if numerals.is_empty() {
        name.to_string()
    } else {
        format!("{name} · {}", numerals.join(" "))
    }
}

/// One chord, the engine's progressions, the player's own, and writing one.
pub(super) fn progression_dropdown(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let writing = s.sg_custom_prog_open && s.sg_custom_prog_edit_id.is_none();
    let chosen = |id: &str| !writing && sg.progression == id;
    let mut shown = tr(if writing {
        "scaleGuide.writeAProgression"
    } else {
        "scaleGuide.oneChord"
    })
    .to_string();
    let mut items = vec![DropdownItem::new(tr("scaleGuide.oneChord"), chosen(""))];
    let mut picks = vec![ProgressionPick::Play(String::new())];
    let built_in = sg
        .progressions
        .iter()
        .map(|(id, name, numerals)| (id.clone(), progression_label(name, numerals)));
    let own = sg
        .user_progressions
        .iter()
        .map(|(id, name, _)| (format!("u:{id}"), name.clone()));

    for (heading, list) in [
        ("scaleGuide.progressionsLabel", built_in.collect::<Vec<_>>()),
        ("scaleGuide.savedProgressions", own.collect()),
    ] {
        if !list.is_empty() {
            items.push(DropdownItem::header(tr(heading)));
            picks.push(ProgressionPick::None);
        }

        for (id, name) in list {
            if chosen(&id) {
                shown.clone_from(&name);
            }

            items.push(DropdownItem::new(name, chosen(&id)));
            picks.push(ProgressionPick::Play(id));
        }
    }

    items.push(DropdownItem::new(tr("scaleGuide.writeAProgression"), writing));
    picks.push(ProgressionPick::Write);
    dropdown(
        "sg/progression",
        s,
        theme,
        &shown,
        Some(244.0),
        32.0,
        items,
        move |s, i| match picks.get(i).cloned() {
            Some(ProgressionPick::Play(id)) => {
                s.sg_custom_prog_open = false;
                s.sg_custom_prog_edit_id = None;
                s.client.ext.scale_guide.progression = id;
                s.client.ext.scale_guide.progression_step = 0;
                s.client.ext.scale_guide.progression_anchor_step = 0;
                sg_commit(s);
            }
            Some(ProgressionPick::Write) => edit_progression(s, None, "", Vec::new()),
            Some(ProgressionPick::None) | None => {}
        },
    )
    .help(tr("scaleGuide.progression"))
}

/// Opens the chosen progression in the editor. The engine's own are never changed: editing one
/// makes the player a copy.
pub(super) fn edit_progression_button(s: &AppState, theme: &Theme, h: f32) -> Option<El> {
    let sg = &s.client.ext.scale_guide;

    if s.sg_custom_prog_open {
        return None;
    }

    let (id, name, chords) = match sg.progression.strip_prefix("u:") {
        Some(own) => {
            let (id, name, chords) = sg.user_progressions.iter().find(|(id, _, _)| id == own)?;
            (Some(id.clone()), name.clone(), chords.clone())
        }
        None => {
            let (_, name, numerals) = sg.progressions.iter().find(|(id, _, _)| *id == sg.progression)?;
            (
                None,
                tr_args("scaleGuide.copyOf", &[("name", name)]),
                numerals.iter().map(|n| n.replace('♭', "b").replace('♯', "#")).collect(),
            )
        }
    };

    Some(skinned_button(
        "sg/custom-prog-edit",
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some("ui-edit"),
        Some(tr("common.edit")),
        None,
        h,
        10.5,
        false,
        move |s| edit_progression(s, id.clone(), &name, chords.clone()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_progression_is_listed_with_its_numerals() {
        let numerals: Vec<String> = ["I", "V", "vi", "IV"].map(String::from).to_vec();
        assert_eq!(progression_label("Axis", &numerals), "Axis · I V vi IV");
        assert_eq!(progression_label("Mine", &[]), "Mine");
    }
}
