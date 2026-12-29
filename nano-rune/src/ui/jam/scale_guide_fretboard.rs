use super::*;
use crate::ui::scroll_bar::ScrollBar;

/// The preset bar, the guide's own bar, the footer and the margins round the neck.
const PHONE_BARS_H: f32 = 140.0;

/// Which of the neck's dots light for the note heard (MIDI): that same note, in its octave, on every
/// string that has it. As the WebView's `showNotes`: only its places inside the chosen position
/// unless `everywhere`, or unless it has none there.
fn heard_dots(dots: &[ScaleGuideDot], heard: Option<i32>, everywhere: bool) -> Vec<bool> {
    let is_heard = |d: &ScaleGuideDot| heard == Some(d.midi);
    let everywhere = everywhere || !dots.iter().any(|d| d.in_position && is_heard(d));
    dots.iter()
        .map(|d| is_heard(d) && (everywhere || d.in_position))
        .collect()
}

pub(super) fn build_scale_fretboard(
    s: &AppState,
    theme: &Theme,
    sg: &crate::model_ext::ScaleGuideState,
    arp_mode: bool,
) -> El {
    // Compute fretboard dots (use live engine `sg.dots` if present, otherwise instant local music theory calculation!)
    let dots = if !sg.dots.is_empty() {
        sg.dots.clone()
    } else {
        compute_local_scale_dots(&sg.key, &sg.scale, &sg.mode, &sg.chord)
    };

    // Interactive Vector Fretboard (`#sg-neck`, N strings x 22 frets, Capo bar, Live Heard Glow, Responsive width!)
    let lh = sg.left_handed;
    let num_strings = sg.string_labels.len().clamp(4, 8);
    // Fitted to a phone the dots are too small to read: the neck keeps this width and scrolls.
    let phone = s.is_phone();
    let least = if phone { 640.0 } else { 680.0 };
    let neck_w = s.dynamic_widths.get("sg_neck").copied().unwrap_or(920.0).max(least);
    // More strings make it taller: they keep their distance.
    let gaps = (num_strings - 1) as f32;
    // A phone on its side shows the whole neck: the strings share what its bars leave of the height.
    let str_gap = if phone && !s.is_narrow() {
        ((s.viewport[1] - PHONE_BARS_H - 52.0) / gaps).clamp(24.0, 34.0)
    } else {
        34.0
    };
    let neck_h = 52.0 + gaps * str_gap;
    let pad_l = 52.0_f32;
    let pad_r = 16.0_f32;
    let pad_y = 20.0_f32;
    // The engine's neck length (`view.frets`, 24 by default), as the WebView draws it.
    let frets = sg.neck_frets.clamp(12, 30) as usize;
    let fret_w = (neck_w - pad_l - pad_r) / frets as f32;
    let strings_bottom = pad_y + (num_strings - 1) as f32 * str_gap;
    let strings_mid = pad_y + ((num_strings - 1) as f32 * 0.5) * str_gap;
    let fx = |v: f32| if lh { neck_w - v } else { v };

    let mut sh = Shape::new().view_box(neck_w, neck_h);
    // Fretboard nut
    let nut_x = fx(pad_l);
    sh = sh.line(
        [nut_x, pad_y - 4.0],
        [nut_x, strings_bottom + 4.0],
        5.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.72),
    );

    // Fret wires & inlays (up to fret 22)
    for f in 1..=frets {
        let raw_x = pad_l + f as f32 * fret_w;
        let x = fx(raw_x);
        let mid_x = fx(raw_x - fret_w * 0.5);
        sh = sh.line(
            [x, pad_y],
            [x, strings_bottom],
            1.2,
            LineCap::Butt,
            set_alpha(theme.text(), 0.24),
        );

        if matches!(f % 12, 3 | 5 | 7 | 9) && f != 12 && f != 24 {
            sh = fill_circle(sh, [mid_x, strings_mid], 4.8, set_alpha(theme.text(), 0.14));
        } else if f % 12 == 0 {
            sh = fill_circle(sh, [mid_x, pad_y + str_gap * 1.5], 4.6, set_alpha(theme.text(), 0.18));
            sh = fill_circle(
                sh,
                [mid_x, strings_bottom - str_gap * 1.5],
                4.6,
                set_alpha(theme.text(), 0.18),
            );
        }
    }

    // Capo bar visual indicator
    if sg.capo > 0 && (sg.capo as usize) <= frets {
        let cx = fx(pad_l + (sg.capo as f32 - 0.5) * fret_w);
        sh = sh.line(
            [cx, pad_y - 8.0],
            [cx, strings_bottom + 8.0],
            12.0,
            LineCap::Round,
            if theme.is_light() {
                argb(0x8C282A32)
            } else {
                argb(0x6BD6D8E0)
            },
        );
    }

    // Strings
    for vis_row in 0..num_strings {
        let y = pad_y + vis_row as f32 * str_gap;
        let thick = 1.0 + vis_row as f32 * 0.4;
        sh = sh.line(
            [fx(pad_l), y],
            [fx(neck_w - pad_r), y],
            thick,
            LineCap::Butt,
            set_alpha(theme.text_secondary(), 0.55),
        );
    }

    // Arpeggio sweep-path connector lines under the dots (matching WebView's `sg-run-path` in neck.ts).
    if arp_mode && sg.view_position > 0 {
        let note_xy = |string: i32, fret: i32| -> Option<[f32; 2]> {
            if fret < 0 || fret as usize > frets || string < 0 || string as usize >= num_strings {
                return None;
            }

            let raw_x = if fret == 0 {
                pad_l - 13.0
            } else {
                pad_l + (fret as f32 - 0.5) * fret_w
            };
            let vis_row = (num_strings - 1).saturating_sub(string as usize);
            Some([fx(raw_x), pad_y + vis_row as f32 * str_gap])
        };

        let path_pts: Vec<[f32; 2]> = if let Some(run) = &sg.run {
            run.notes.iter().filter_map(|n| note_xy(n.string, n.fret)).collect()
        } else {
            let mut ordered: Vec<&ScaleGuideDot> = dots.iter().filter(|d| d.in_position && d.order > 0).collect();
            ordered.sort_by_key(|d| d.order);
            ordered.into_iter().filter_map(|d| note_xy(d.string, d.fret)).collect()
        };

        if path_pts.len() >= 2 {
            sh = sh.stroke(path_pts, 2.6, set_alpha(theme.accent(), 0.85));
        }
    }

    let mut fretboard = el().w(neck_w).h(neck_h).child(canvas(sh).w_full().h(neck_h));

    // String labels (left in right-handed, right in left-handed)
    for (st, lbl) in sg.string_labels.iter().take(num_strings).enumerate() {
        let vis_row = (num_strings - 1).saturating_sub(st);
        let y = pad_y + vis_row as f32 * str_gap - 10.0;
        let lx = if lh { neck_w - 24.0 } else { 0.0 };
        fretboard = fretboard.child(
            text(lbl.as_str())
                .font(theme.ui_font(15.0, 500.0))
                .color(theme.text_secondary())
                .absolute(lx, y)
                .size(24.0, 20.0)
                .align(Align::Center)
                .align_y(Align::Center),
        );
    }

    // Fret numbers along bottom
    for f in [3usize, 5, 7, 9, 12, 15, 17, 19, 21, 24]
        .into_iter()
        .filter(|f| *f <= frets)
    {
        let x = fx(pad_l + (f as f32 - 0.5) * fret_w) - 5.0;
        fretboard = fretboard.child(
            text(format!("{f}"))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_secondary())
                .absolute(x, strings_bottom + 16.0),
        );
    }

    // Clickable Note Dots on Fretboard (the heard note lit wherever that same note, in its octave, is)
    let dot_d = (fret_w * 0.62).clamp(16.0, 22.0);
    let heard_midi = crate::ui::scale_guide::active_heard_note(s).map(|(_, midi, _)| midi);
    let heard = heard_dots(&dots, heard_midi, sg.listen_all_positions || sg.view_position == 0);

    for (d, is_heard) in dots.iter().zip(heard) {
        if d.fret < 0 || d.fret as usize > frets || d.string < 0 || d.string as usize >= num_strings {
            continue;
        }

        let raw_x = if d.fret == 0 {
            pad_l - 13.0
        } else {
            pad_l + (d.fret as f32 - 0.5) * fret_w
        };
        let x = fx(raw_x);
        let vis_row = (num_strings - 1).saturating_sub(d.string as usize);
        let y = pad_y + vis_row as f32 * str_gap;
        // The note Play is sounding now (scaleGuidePlayback), as the WebView's sg-dot-playing.
        let is_playing_note = sg.note_sounding(d.string, d.fret);
        // Outside the chosen position: dimmed, as the web UI's sg-dot-dim.
        // Non-root in-position dots match WebView's hollow dark circles ringed with theme text color.
        let dim = sg.view_position > 0 && !d.in_position && !is_playing_note && !is_heard;
        let fill = if dim && d.is_root {
            set_alpha(theme.accent(), 0.38)
        } else if dim {
            set_alpha(theme.text_muted(), 0.22)
        } else if is_playing_note {
            Color::WHITE
        } else if is_heard {
            theme.success()
        } else if d.is_root {
            theme.accent()
        } else {
            theme.bg()
        };
        let label_col = if dim {
            set_alpha(theme.text_muted(), 0.72)
        } else if is_playing_note || is_heard {
            argb(0xFF12141A)
        } else if d.is_root {
            theme.on_accent()
        } else {
            theme.text()
        };
        let order_s = if d.order > 0 {
            format!("{}", d.order)
        } else {
            d.degree.clone()
        };
        let finger_s = if d.finger > 0 {
            format!("{}", d.finger)
        } else {
            d.note.clone()
        };

        let label = match sg.dots_mode.as_str() {
            "intervals" if !d.interval.is_empty() => d.interval.as_str(),
            "degrees" if !d.degree.is_empty() => d.degree.as_str(),
            "order" => order_s.as_str(),
            "fingers" => finger_s.as_str(),
            _ => d.note.as_str(),
        };

        let midi = d.midi;
        let vol = sg.play_volume;
        fretboard = fretboard.child(
            text(label)
                .font(theme.ui_font(if dot_d < 18.0 { 7.5 } else { 8.5 }, 800.0))
                .color(label_col)
                .key(format!("sg/dot/{}/{}", d.string, d.fret))
                .absolute(x - dot_d * 0.5, y - dot_d * 0.5)
                .size(dot_d, dot_d)
                .radius(dot_d * 0.5)
                .align(Align::Center)
                .align_y(Align::Center)
                .fill(fill)
                .border(
                    if dim {
                        0.0
                    } else if is_playing_note || is_heard {
                        2.8
                    } else if d.is_root {
                        1.4
                    } else {
                        1.6
                    },
                    if is_playing_note {
                        theme.accent()
                    } else if is_heard || d.is_root {
                        set_alpha(Color::WHITE, 0.85)
                    } else {
                        set_alpha(theme.text(), 0.82)
                    },
                )
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.scale_guide_play_note(midi, vol);
                }),
        );
    }

    row()
        .key("sg/neck")
        .w_full()
        .min_w(0.0)
        .h(neck_h)
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_edge_fade(16.0)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            if (s.dynamic_widths.get("sg_neck").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                s.dynamic_widths.insert("sg_neck".to_string(), r[2]);
            } else {
                tx.live_only();
            }
        })
        .child(fretboard)
}

/// Re-asks the engine for the guide's view and stores its settings.
pub(super) fn sg_commit(s: &mut AppState) {
    s.proto.scale_guide_view(&s.client.ext.scale_guide);
    s.proto.save_scale_guide_settings(&mut s.client);
}

/// The Scale Guide's instrument setup (tuning, capo, hand), under its button.
pub fn build_scale_setup_overlay(s: &AppState, theme: &Theme) -> El {
    let card_w = 280.0_f32;
    let [ax, ay, aw, ah] =
        s.anchor_rects
            .get("sg/setup")
            .copied()
            .unwrap_or([s.viewport[0] - 300.0, 200.0, 160.0, 34.0]);
    let x = (ax + aw - card_w).clamp(8.0, (s.right_edge() - card_w - 8.0).max(8.0));
    let y = (ay + ah + 6.0).min(s.bottom_edge() - 220.0).max(8.0);
    let card = col()
        .key("sg-setup/card")
        .w(s.fit_w(card_w))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(14.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .children(setup_fields(s, theme, card_w - 28.0));

    el().key("sg-setup/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.sg_setup_open = false)
        .child(card.absolute(x, y))
}

/// The tuning, the capo and the hand, `w` wide.
pub(super) fn setup_fields(s: &AppState, theme: &Theme, w: f32) -> Vec<El> {
    let sg = &s.client.ext.scale_guide;
    let label = |t: &str| {
        if s.is_phone() {
            return crate::ui::page_bar::panel_legend(theme, t);
        }

        text(t.to_uppercase())
            .font(theme.ui_font(11.0, 700.0).tracking(0.9))
            .color(theme.modal_text_muted())
    };

    let tunings = sg.tunings.clone();
    let tun_lbl = tunings
        .iter()
        .find(|(id, _, _)| *id == sg.tuning)
        .map(|(_, n, _)| n.clone())
        .unwrap_or_else(|| sg.tuning.clone());
    let mut tun_items: Vec<DropdownItem> = Vec::new();
    let mut tun_map: Vec<Option<String>> = Vec::new();

    for (instrument, heading) in [
        ("guitar", tr("common.guitar")),
        ("bass", tr("common.bass")),
        ("ukulele", "Ukulele"),
    ] {
        let mut group = tunings.iter().filter(|(_, _, i)| i == instrument).peekable();

        if group.peek().is_some() {
            tun_items.push(DropdownItem::header(heading));
            tun_map.push(None);
        }

        for (id, name, _) in group {
            tun_items.push(DropdownItem::new(name.clone(), *id == sg.tuning));
            tun_map.push(Some(id.clone()));
        }
    }

    let tun_dd = dropdown(
        "sg/tuning",
        s,
        theme,
        &tun_lbl,
        Some(w),
        32.0,
        tun_items,
        move |s, i| {
            if let Some(Some(id)) = tun_map.get(i) {
                s.client.ext.scale_guide.tuning = id.clone();
                sg_commit(s);
            }
        },
    )
    .help(tr("jam.tuning"));
    let capo_dd = dropdown(
        "sg/capo",
        s,
        theme,
        &if sg.capo == 0 {
            tr("common.none").to_string()
        } else {
            sg.capo.to_string()
        },
        Some(w),
        32.0,
        (0..=12)
            .map(|f| {
                DropdownItem::new(
                    if f == 0 {
                        tr("common.none").to_string()
                    } else {
                        f.to_string()
                    },
                    sg.capo == f,
                )
            })
            .collect(),
        |s, i| {
            s.client.ext.scale_guide.capo = i as i32;
            sg_commit(s);
        },
    )
    .help(tr("common.capo"));
    let lh = sg.left_handed;
    let check = row()
        .key("sg/lh")
        .role("checkbox")
        .focusable(true)
        .gap(8.0)
        .min_h(24.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.client.ext.scale_guide.left_handed = !s.client.ext.scale_guide.left_handed;
            s.proto.save_scale_guide_settings(&mut s.client);
        })
        .child(
            el().size(16.0, 16.0)
                .radius(4.0)
                .center()
                .fill(if lh { theme.accent() } else { theme.input() })
                .border(1.0, if lh { theme.accent() } else { theme.modal_border() })
                .child(if lh {
                    icon_el(&s.assets, "ui-check", 11.0, theme.on_accent())
                } else {
                    el()
                }),
        )
        .child(
            text(tr("common.leftHanded"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text()),
        );

    let all_pos = sg.listen_all_positions;
    let listen_all_check = row()
        .key("sg-setup/listen-all")
        .role("checkbox")
        .focusable(true)
        .gap(8.0)
        .min_h(24.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.client.ext.scale_guide.listen_all_positions = !s.client.ext.scale_guide.listen_all_positions;
            sg_commit(s);
        })
        .child(
            el().size(16.0, 16.0)
                .radius(4.0)
                .center()
                .fill(if all_pos { theme.accent() } else { theme.input() })
                .border(1.0, if all_pos { theme.accent() } else { theme.modal_border() })
                .child(if all_pos {
                    icon_el(&s.assets, "ui-check", 11.0, theme.on_accent())
                } else {
                    el()
                }),
        )
        .child(
            text(tr("jam.listenMarksTheWholeNeck"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text()),
        );

    vec![
        label(tr("jam.tuning")),
        tun_dd,
        label(tr("common.capo")),
        capo_dd,
        el().h(2.0),
        check,
        listen_all_check,
    ]
}

pub(super) fn compute_local_scale_dots(key: &str, scale: &str, mode: &str, chord: &str) -> Vec<ScaleGuideDot> {
    let root_pc = crate::model_ext::key_label_pitch_class(key).unwrap_or(4);
    let intervals: &[i32] = if mode == "chord" {
        match chord {
            "major" => &[0, 4, 7],
            "7" => &[0, 4, 7, 10],
            "maj7" => &[0, 4, 7, 11],
            "m7" => &[0, 3, 7, 10],
            "5" => &[0, 7],
            _ => &[0, 3, 7],
        }
    } else {
        match scale {
            "major_pentatonic" => &[0, 2, 4, 7, 9],
            "major" => &[0, 2, 4, 5, 7, 9, 11],
            "natural_minor" => &[0, 2, 3, 5, 7, 8, 10],
            "blues" => &[0, 3, 5, 6, 7, 10],
            "dorian" => &[0, 2, 3, 5, 7, 9, 10],
            "phrygian" => &[0, 1, 3, 5, 7, 8, 10],
            "lydian" => &[0, 2, 4, 6, 7, 9, 11],
            "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
            "harmonic_minor" => &[0, 2, 3, 5, 7, 8, 11],
            _ => &[0, 3, 5, 7, 10], // minor pentatonic
        }
    };
    let int_names = ["R", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7"];
    // Standard tuning MIDI notes matching engine convention: string 0 = low E (40) .. string 5 = high e (64)
    let open_midi = [40, 45, 50, 55, 59, 64];
    let mut dots = Vec::new();

    for (st, &base) in open_midi.iter().enumerate() {
        for fret in 0..=24 {
            let midi = base + fret;
            let pc = midi % 12;
            let rel = (pc - root_pc + 12) % 12;

            if let Some(deg_idx) = intervals.iter().position(|&iv| iv == rel) {
                dots.push(ScaleGuideDot {
                    string: st as i32,
                    fret,
                    midi,
                    note: CHROMATIC[pc as usize].to_string(),
                    interval: int_names[rel as usize].to_string(),
                    degree: format!("{}", deg_idx + 1),
                    is_root: rel == 0,
                    is_chord_tone: false,
                    finger: 0,
                    order: deg_idx as i32,
                    in_position: true,
                });
            }
        }
    }

    dots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heard_note_lights_only_in_its_own_octave() {
        let mut dots = compute_local_scale_dots("E", "minor_pentatonic", "scale", "");
        let lit = |dots: &[ScaleGuideDot], midi: i32, everywhere: bool| -> Vec<(i32, i32)> {
            let on = heard_dots(dots, Some(midi), everywhere);
            dots.iter()
                .zip(on)
                .filter(|(_, on)| *on)
                .map(|(d, _)| (d.string, d.fret))
                .collect()
        };
        // E4, the open top string: the same pitch on the others, no E2, E3 or E5.
        let e4 = [(0, 24), (1, 19), (2, 14), (3, 9), (4, 5), (5, 0)];
        assert_eq!(lit(&dots, 64, true), e4);

        // A position with E4 in it marks it there alone; one without it marks it everywhere.
        for d in &mut dots {
            d.in_position = d.fret <= 3;
        }

        assert_eq!(lit(&dots, 64, false), [(5, 0)]);

        for d in &mut dots {
            d.in_position = d.string == 0 && d.fret <= 3;
        }

        assert_eq!(lit(&dots, 64, false), e4);
        assert!(heard_dots(&dots, None, true).iter().all(|on| !on));
    }
}
