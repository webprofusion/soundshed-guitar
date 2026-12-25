use super::tuner::quality_color;
use super::*;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

pub(super) fn append_intonation_panel(
    s: &AppState,
    theme: &Theme,
    t: &crate::model_ext::TunerState,
    mut scroll_body: El,
) -> El {
    let it = &t.intonation;
    let cur_str = it.current_string();
    let candidate = it.candidate();
    let in_fret_phase = cur_str.is_some();

    let hint_msg = if !in_fret_phase {
        if let Some((cname, _, ccents)) = &candidate {
            tr_args(
                "tuner.heardSetItAsThe",
                &[("name", &cname), ("cents", &format_intonation_cents(*ccents))],
            )
        } else {
            tr("tuner.tuneAnOpenStringPick").to_string()
        }
    } else {
        let sname = cur_str.map(|st| st.name.as_str()).unwrap_or("");

        if it.off_string {
            tr_args(
                "tuner.thatNoteIsntOnThe",
                &[("name", &sname), ("kIntonationMaxFret", &INTONATION_MAX_FRET)],
            )
        } else {
            tr_args("tuner.playTheStringAtAny", &[("name", &sname)])
        }
    };

    let mut int_panel = col()
        .w_full()
        .px(20.0)
        .pt(14.0)
        .pb(16.0)
        .gap(10.0)
        .fill(theme.modal_bg())
        .child(
            text(hint_msg)
                .font(theme.ui_font(12.5, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        );

    // 1. Live steady measurement card (4px left quality stripe, matching tuner.css:506-540)
    if in_fret_phase {
        if let Some(m) = &it.measurement {
            let qcol = quality_color(m.quality, theme);
            let fret_lbl = if m.fret == 0 {
                tr("common.open").to_string()
            } else {
                tr_args("common.fret", &[("fretFrom", &m.fret)])
            };
            let adv = intonation_advice(m.fret, m.cents);
            int_panel = int_panel.child(
                row()
                    .w_full()
                    .radius(10.0)
                    .clip_rounded(10.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(el().w(4.0).h_full().fill(qcol))
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .px(14.0)
                            .py(10.0)
                            .center_y()
                            .gap(12.0)
                            .child(
                                text(fret_lbl)
                                    .font(theme.ui_font(16.0, 600.0))
                                    .color(theme.modal_text()),
                            )
                            .child(
                                text(format_intonation_cents(m.cents))
                                    .font(theme.ui_font(16.0, 400.0))
                                    .color(theme.modal_text()),
                            )
                            .child(spacer())
                            .child(text(m.quality.label()).font(theme.ui_font(13.0, 600.0)).color(qcol)),
                    ),
            );

            // 2. Advice paragraph outside the result card (tuner-modal.html:46)
            if !adv.is_empty() {
                int_panel = int_panel.child(
                    text(adv)
                        .font(theme.ui_font(12.5, 400.0))
                        .color(theme.modal_text_secondary())
                        .w_full()
                        .wrap(),
                );
            }
        } else {
            int_panel = int_panel.child(
                row()
                    .w_full()
                    .radius(10.0)
                    .clip_rounded(10.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(el().w(4.0).h_full().fill(theme.modal_border()))
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .px(14.0)
                            .py(10.0)
                            .center_y()
                            .gap(12.0)
                            .child(
                                text(tr("common.fret2"))
                                    .font(theme.ui_font(15.0, 600.0))
                                    .color(theme.modal_text_muted()),
                            )
                            .child(spacer())
                            .child(
                                text(tr("tuner.waitingForASteadyNote"))
                                    .font(theme.ui_font(12.5, 400.0))
                                    .color(theme.modal_text_muted()),
                            ),
                    ),
            );
        }
    }

    // 3. Action buttons row (tuner-modal.html:47-51)
    let mut action_row = row().w_full().center_y().gap(8.0).flex_wrap();

    if !in_fret_phase {
        let set_lbl = candidate
            .as_ref()
            .map(|(n, _, _)| tr_args("tuner.setAsOpenString", &[("name", n)]))
            .unwrap_or_else(|| tr("tuner.setOpenString").to_string());
        action_row = action_row.child(skinned_button(
            "tuner/int-open",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(&set_lbl),
            None,
            30.0,
            12.5,
            candidate.is_none(),
            |s| {
                s.client.ext.tuner.intonation.set_open_string();
            },
        ));
    } else {
        action_row = action_row.child(skinned_button(
            "tuner/int-new-str",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.newString")),
            None,
            30.0,
            12.5,
            false,
            |s| {
                s.client.ext.tuner.intonation.new_string();
            },
        ));
    }

    if !it.strings.is_empty() {
        action_row = action_row.child(skinned_button(
            "tuner/int-clear",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.clearResults")),
            None,
            30.0,
            12.5,
            false,
            |s| {
                s.client.ext.tuner.intonation.clear();
            },
        ));
    }

    int_panel = int_panel.child(action_row);

    // 4. Per-string checked frets summary (tuner.css:586-645)
    if !it.strings.is_empty() {
        let mut str_list = col()
            .w_full()
            .max_h(180.0)
            .gap(6.0)
            .pr(SCROLL_BAR_W)
            .key("tuner/strings")
            .scroll_with_bar(theme);

        for (s_idx, st) in it.strings.iter().enumerate() {
            let is_cur = it.current_index == Some(s_idx);
            let mut fret_chips = row().gap(5.0).center_y().flex_wrap().w(0.0).grow(1.0).min_w(0.0);

            if st.frets.is_empty() {
                fret_chips = fret_chips.child(
                    text(tr("tuner.noFretsCheckedYet"))
                        .font(theme.ui_font(12.0, 400.0))
                        .color(theme.modal_text_muted()),
                );
            } else {
                for fr in &st.frets {
                    let qcol = quality_color(fr.quality, theme);
                    fret_chips = fret_chips.child(
                        row()
                            .px(7.0)
                            .py(2.0)
                            .gap(4.0)
                            .center_y()
                            .radius(999.0)
                            .border(1.0, qcol)
                            .child(
                                text(format!("{}", fr.fret))
                                    .font(theme.ui_font(12.0, 700.0))
                                    .color(qcol),
                            )
                            .child(
                                text(format_intonation_cents(fr.cents))
                                    .font(theme.ui_font(12.0, 400.0))
                                    .color(theme.modal_text()),
                            ),
                    );
                }
            }

            let diag = string_advice(&st.frets);
            let mut srow = col()
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(4.0)
                .radius(8.0)
                .fill(if is_cur {
                    theme.modal_bg_raised()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if is_cur {
                        theme.modal_border()
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text(st.name.as_str())
                                .font(theme.ui_font(13.0, 600.0))
                                .color(theme.modal_text())
                                .w(36.0),
                        )
                        .child(fret_chips),
                );

            if !diag.is_empty() {
                srow = srow.child(
                    row().w_full().pl(46.0).child(
                        text(diag.join(" "))
                            .font(theme.ui_font(12.0, 400.0))
                            .color(theme.modal_text_secondary())
                            .w_full()
                            .wrap(),
                    ),
                );
            }

            str_list = str_list.child(srow);
        }

        int_panel = int_panel.child(str_list);
    }

    scroll_body = scroll_body
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(int_panel);

    scroll_body
}
