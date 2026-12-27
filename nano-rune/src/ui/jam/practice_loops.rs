//! The Practice Tool's Loops tab: the saved loops of the open track.

use super::*;
use crate::app_state::numbered_loop_name;
use crate::model_ext::{PracticeLoopSettings, PracticeToolState};

/// "75%" and "-1.5 st", for a loop whose speed or pitch is not the track's own.
fn settings_badges(settings: Option<PracticeLoopSettings>) -> Vec<String> {
    let Some(st) = settings else {
        return Vec::new();
    };
    let mut badges = Vec::new();

    if (st.speed - 1.0).abs() > 0.005 {
        badges.push(format!("{:.0}%", st.speed * 100.0));
    }

    if st.pitch_semitones.abs() > 0.05 {
        badges.push(format!("{:+.1} st", st.pitch_semitones));
    }

    badges
}

pub(super) fn build_practice_loops_tab(s: &AppState, theme: &Theme, pt: &PracticeToolState) -> El {
    let no_track = pt.file_path.is_empty() || pt.duration_sec <= 0.0;
    let (a, b) = s.practice_section().unwrap_or((0.0, 0.0));
    let button = |key: &str, label: &str, off: bool, on_click: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(label),
            None,
            26.0,
            11.0,
            off,
            on_click,
        )
    };
    let mut list = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(tr("jam.dragOnTheWaveformTo"))
                        .font(theme.ui_font(11.5, 400.0))
                        .color(theme.text_muted())
                        .w(0.0)
                        .grow(1.0)
                        .min_w(200.0)
                        .wrap(),
                )
                // Marks the section at the playhead, while the track plays.
                .child(button(
                    "pt/set-a",
                    &tr_args("jam.setAS", &[("aSec", &format!("{a:.1}"))]),
                    no_track,
                    |s| s.mark_practice_edge(false),
                ))
                .child(button(
                    "pt/set-b",
                    &tr_args("jam.setBS", &[("bSec", &format!("{b:.1}"))]),
                    no_track,
                    |s| s.mark_practice_edge(true),
                ))
                .child(button(
                    "pt/new-loop",
                    tr("common.newLoop"),
                    false,
                    AppState::add_practice_loop,
                )),
        )
        .children(s.jam_ui.deleted_loop.as_ref().map(|d| undo_banner(theme, &d.item.name)));

    if pt.saved_loops.is_empty() {
        let line = format!(
            "{} {} {}",
            tr("practice.noLoopsSavedForThis"),
            tr("common.newLoop"),
            tr("practice.toMarkARiffSolo")
        );
        return list.child(
            text(line)
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap()
                .py(10.0),
        );
    }

    for (i, l) in pt.saved_loops.iter().enumerate() {
        list = list.child(loop_row(s, theme, pt, i, l));
    }

    list
}

fn undo_banner(theme: &Theme, name: &str) -> El {
    let amber = theme.warning();
    row()
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(10.0)
        .center_y()
        .radius(theme.corner(8.0))
        .fill(set_alpha(amber, 0.08))
        .border(1.0, set_alpha(amber, 0.55))
        .child(
            text(tr_args("practice.deleted", &[("name", &name)]))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.text())
                .w(0.0)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(tr("common.undo"))
                .font(theme.ui_font(11.0, 700.0))
                .color(amber)
                .key("pt/lp-undo")
                .role("button")
                .focusable(true)
                .px(10.0)
                .py(3.0)
                .radius(10.0)
                .fill(set_alpha(amber, 0.08))
                .hover_fill(set_alpha(amber, 0.2))
                .border(1.0, set_alpha(amber, 0.55))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.undo_practice_loop_delete()),
        )
}

/// A quiet square button of a loop's row.
fn row_button(theme: &Theme, key: String, tip: &str, face: El) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .label(tip)
        .size(24.0, 24.0)
        .center()
        .radius(theme.corner(5.0))
        .hover_fill(set_alpha(theme.text(), 0.1))
        .cursor(Cursor::Pointer)
        .help(tip)
        .child(face)
}

fn loop_row(s: &AppState, theme: &Theme, pt: &PracticeToolState, i: usize, l: &PracticeLoopItem) -> El {
    let active = pt.active_loop_idx == Some(i);
    let editing = s.pt_editing_loop_idx == Some(i);
    let playing = active && pt.transport == "playing";
    let amber = theme.warning();
    let quiet = theme.text_secondary();
    let icon = |name: &str, ink: Color| icon_el(&s.assets, name, 11.0, ink);
    let dot = el()
        .size(9.0, 9.0)
        .radius(4.5)
        .fill(if active { amber } else { Color::TRANSPARENT })
        .border(1.5, if active { amber } else { quiet });
    let mut line = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row_button(
                theme,
                format!("pt/lp-sel/{i}"),
                tr(if active {
                    "practice.activeLoopClickToDeactivate"
                } else {
                    "practice.selectLoop"
                }),
                dot,
            )
            .on_press(move |s: &mut AppState| s.select_practice_loop(i)),
        )
        .child(
            row_button(
                theme,
                format!("pt/lp-play/{i}"),
                tr(if playing {
                    "practice.stopThisLoop"
                } else {
                    "practice.playThisLoopFromIts"
                }),
                icon(
                    if playing { "ui-stop" } else { "ui-play" },
                    if playing { amber } else { quiet },
                ),
            )
            .on_press(move |s: &mut AppState| {
                if playing {
                    s.proto
                        .practice_cmd("setPracticeToolTransport", json!({ "action": "stop" }));
                } else {
                    s.play_practice_loop_from_start(i);
                }
            }),
        );

    line = if editing {
        line.child(edit_fields(s, theme)).child(
            row_button(
                theme,
                format!("pt/lp-save/{i}"),
                tr("common.save"),
                icon("ui-check", theme.accent()),
            )
            .on_press(|s: &mut AppState| s.finish_practice_loop_edit()),
        )
    } else {
        line.child(loop_main(theme, pt, i, l, active)).child(
            row_button(
                theme,
                format!("pt/lp-ren/{i}"),
                tr("practice.editNameTime"),
                icon("ui-pencil", quiet),
            )
            .on_press(move |s: &mut AppState| {
                s.finish_practice_loop_edit();
                s.edit_practice_loop(i);
            }),
        )
    };

    let mut card = col()
        .key(format!("pt/lp/{i}"))
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .radius(theme.corner(8.0))
        .fill(if active {
            set_alpha(amber, 0.08)
        } else {
            set_alpha(theme.text(), 0.04)
        })
        .border(
            1.0,
            if editing {
                theme.accent()
            } else if active {
                set_alpha(amber, 0.55)
            } else {
                theme.border()
            },
        )
        .child(
            line.child(
                row_button(
                    theme,
                    format!("pt/lp-del/{i}"),
                    tr("common.deleteLoop"),
                    icon("ui-close", quiet),
                )
                .on_press(move |s: &mut AppState| s.delete_practice_loop(i)),
            ),
        );

    if editing {
        card = card.child(name_templates(s, theme, i));
    }

    card
}

/// The loop's name, times and settings over its place in the track. A click makes it the active
/// loop or lets it go; a double click plays it from its start.
fn loop_main(theme: &Theme, pt: &PracticeToolState, i: usize, l: &PracticeLoopItem, active: bool) -> El {
    let dur = pt.duration_sec.max(0.001);
    let left = (l.start_sec / dur).clamp(0.0, 1.0) as f32;
    let width = (((l.end_sec - l.start_sec) / dur) as f32).clamp(0.015, (1.0 - left).max(0.015));
    let played =
        (((pt.position_sec - l.start_sec) / (l.end_sec - l.start_sec).max(0.001)).clamp(0.0, 1.0)) as f32 * width;
    let ink = if active { theme.warning() } else { theme.accent() };
    let track = set_alpha(theme.text(), 0.1);
    let timeline = canvas_with(move |[w, h], _scale| {
        let mut sh = Shape::new().view_box(w, h);
        let mid = h * 0.5;
        sh = sh.line([0.0, mid], [w, mid], h, LineCap::Butt, track);
        sh = sh.line(
            [left * w, mid],
            [(left + width) * w, mid],
            h,
            LineCap::Butt,
            set_alpha(ink, if active { 0.45 } else { 0.7 }),
        );

        if active {
            sh = sh.line([left * w, mid], [(left + played) * w, mid], h, LineCap::Butt, ink);
        }

        sh
    });
    let mut top = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text(l.name.as_str())
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.text())
                .truncate(),
        )
        .child(
            text(format!("{}–{}", fmt_mm_ss(l.start_sec), fmt_mm_ss(l.end_sec)))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary()),
        );

    for badge in settings_badges(l.settings) {
        top = top.child(
            el().px(6.0)
                .py(1.0)
                .radius(7.0)
                .fill(set_alpha(theme.text(), 0.06))
                .border(1.0, theme.border_medium())
                .child(
                    text(badge)
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.text_secondary()),
                ),
        );
    }

    col()
        .key(format!("pt/lp-main/{i}"))
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(5.0)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.select_practice_loop(i))
        .on_double_press(move |s: &mut AppState| s.play_practice_loop_from_start(i))
        .child(top)
        .child(timeline.w_full().h(4.0))
}

type EditOf = for<'a> fn(&'a mut AppState) -> &'a mut rune::TextEdit;

fn edit_field(theme: &Theme, edit: &crate::text_field::TextEdit, label: &str, get: EditOf) -> El {
    text_input(edit, theme.ui_font(12.0, 500.0))
        .single_line()
        .label(label)
        .help(label)
        .color(theme.text())
        .grow(1.0)
        .min_w(0.0)
        .select_all_on_focus(true)
        .on_edit(get)
        .on_submit(|s: &mut AppState, _tx| s.finish_practice_loop_edit())
}

fn edit_fields(s: &AppState, theme: &Theme) -> El {
    let frame = |w: Option<f32>, field: El| {
        let f = row()
            .h(26.0)
            .px(6.0)
            .center_y()
            .radius(theme.corner(5.0))
            .fill(theme.input())
            .border(1.0, theme.border_medium())
            .child(field);

        match w {
            Some(w) => f.w(w),
            None => f.w(0.0).grow(1.0).min_w(0.0),
        }
    };
    let quiet = |label: &str| {
        text(label)
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.text_secondary())
    };
    row()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(6.0)
        .center_y()
        .child(frame(
            None,
            edit_field(theme, &s.pt_editing_loop_name, tr("common.loopName"), |s| {
                &mut s.pt_editing_loop_name
            })
            .placeholder(tr("common.loopName"), theme.text_muted())
            .autofocus(),
        ))
        .child(frame(
            Some(60.0),
            edit_field(
                theme,
                &s.pt_editing_loop_start,
                tr("practice.startTimeInSeconds"),
                |s| &mut s.pt_editing_loop_start,
            ),
        ))
        .child(quiet("–"))
        .child(frame(
            Some(60.0),
            edit_field(theme, &s.pt_editing_loop_end, tr("practice.endTimeInSeconds"), |s| {
                &mut s.pt_editing_loop_end
            }),
        ))
        .child(quiet("s"))
}

/// The song's parts as names to pick, each with the next free number.
fn name_templates(s: &AppState, theme: &Theme, editing: usize) -> El {
    let mut chips = row().w_full().gap(5.0).center_y().flex_wrap();

    for (n, name) in ui_shared::LOOP_NAME_TEMPLATES.iter().enumerate() {
        chips = chips.child(skinned_button(
            &format!("pt/tpl/{n}"),
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr_text(name)),
            None,
            22.0,
            10.0,
            false,
            move |s| {
                let loops = &s.client.ext.practice.saved_loops;
                let others: Vec<&str> = loops
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != editing)
                    .map(|(_, l)| l.name.as_str())
                    .collect();
                s.pt_editing_loop_name = crate::text_field::TextEdit::new(numbered_loop_name(name, &others));
            },
        ));
    }

    chips
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loops_badges_name_only_what_it_changes() {
        let plain = PracticeLoopSettings {
            gain: 1.0,
            balance: 0.0,
            speed: 1.0,
            pitch_semitones: 0.0,
        };
        assert!(settings_badges(None).is_empty());
        assert!(settings_badges(Some(plain)).is_empty());
        let changed = PracticeLoopSettings {
            speed: 0.75,
            pitch_semitones: -1.5,
            ..plain
        };
        assert_eq!(settings_badges(Some(changed)), ["75%", "-1.5 st"]);
        assert_eq!(numbered_loop_name("Verse", &["Verse 1", "Verse 3"]), "Verse 2");
    }
}
