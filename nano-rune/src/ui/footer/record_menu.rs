//! Auto Record's flyout, on the footer's Rec button (`ts/autoRecord.ts`): record a riff, keep what
//! was just played, and how much of it to hold.

use super::*;
use crate::model_ext::{AutoRecordState, clock};
use crate::ui::presets::menu_row;
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::widgets::toggle_switch;
use crate::ui_shared::AUTO_RECORD_SECONDS_OPTIONS;

/// The full footer's button and the compact one's: only one is on screen.
pub(super) const ANCHOR: &str = "anchor/rec";

/// The Rec button's icon: a ring round the dot while Auto Record is on.
pub(super) fn icon(s: &AppState) -> &'static str {
    if s.client.ext.auto_record.on() {
        "ui-dot-ring"
    } else {
        "ui-dot"
    }
}

fn status(auto: &AutoRecordState) -> String {
    if auto.can_keep() {
        tr_args("autoRecord.holding", &[("time", &clock(auto.filled_seconds))])
    } else if auto.enabled {
        tr("autoRecord.nothingYet").to_string()
    } else {
        tr("autoRecord.off").to_string()
    }
}

fn length_label(seconds: i32) -> String {
    if seconds < 60 {
        tr_args("autoRecord.seconds", &[("count", &seconds)])
    } else {
        tr_args("autoRecord.minutes", &[("count", &(seconds / 60))])
    }
}

fn rule(theme: &Theme) -> El {
    el().w_full().h(1.0).my(4.0).fill(theme.modal_border())
}

fn note(theme: &Theme, label: String) -> El {
    text(label)
        .font(theme.ui_font(10.5, 500.0))
        .color(theme.modal_text_muted())
        .w_full()
        .px(8.0)
        .py(3.0)
}

pub fn build_record_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let auto = &s.client.ext.auto_record;
    let record = menu_row(
        theme,
        "rec-menu/record".into(),
        tr("app.recordRiff"),
        String::new(),
        0,
        false,
    )
    .cursor(Cursor::Pointer)
    .on_press(|s: &mut AppState| s.open_and_arm_riff_capture());

    let switch = row()
        .w_full()
        .h(30.0)
        .px(8.0)
        .center_y()
        .child(
            text(tr("autoRecord.title"))
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.modal_text())
                .grow(1.0),
        )
        .child(toggle_switch("rec-menu/auto", theme, auto.enabled, false, |s| {
            let on = !s.client.ext.auto_record.enabled;
            s.proto.set_auto_record(json!({ "enabled": on }));
        }))
        .help(tr("autoRecord.description"));

    let can_keep = auto.can_keep();
    let held = if can_keep {
        clock(auto.performance_seconds.max(1))
    } else {
        String::new()
    };
    let mut keep = menu_row(
        theme,
        "rec-menu/keep".into(),
        tr("autoRecord.keepLast"),
        held,
        0,
        !can_keep,
    );

    if can_keep {
        keep = keep.cursor(Cursor::Pointer).on_press(|s: &mut AppState| {
            s.record_menu_open = false;
            s.proto.keep_auto_record();
        });
    }

    let can_save = auto.can_save_bars();
    let bars = if can_save {
        tr_args("autoRecord.bars", &[("count", &auto.performance_bars)])
    } else {
        String::new()
    };
    let mut save = menu_row(
        theme,
        "rec-menu/save".into(),
        tr("autoRecord.keepAndContinue"),
        bars,
        0,
        !can_save,
    )
    .help(tr("autoRecord.keepAndContinueTip"));

    if can_save {
        save = save.cursor(Cursor::Pointer).on_press(|s: &mut AppState| {
            s.record_menu_open = false;
            s.proto.save_auto_record();
        });
    }

    let lengths = AUTO_RECORD_SECONDS_OPTIONS.iter().map(|&seconds| {
        let chosen = seconds == auto.seconds;
        let r = menu_row(
            theme,
            format!("rec-menu/{seconds}"),
            &length_label(seconds),
            if chosen { "✓".to_string() } else { String::new() },
            0,
            !auto.enabled,
        )
        .role("menuitemradio");

        if !auto.enabled {
            return r;
        }

        r.cursor(Cursor::Pointer).on_press(move |s: &mut AppState| {
            s.proto.set_auto_record(json!({ "seconds": seconds }));
        })
    });

    let w = s.fit_w(250.0);
    let h = 330.0_f32.min(s.dialog_room());
    let card = col()
        .key("rec-menu/card")
        .role("menu")
        .w(w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(6.0)
        .gap(1.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(record)
        .child(rule(theme))
        .child(switch)
        .child(note(theme, status(auto)))
        .child(keep)
        .child(save)
        .child(rule(theme))
        .child(note(theme, tr("autoRecord.keepUpTo").to_string()))
        .children(lengths);
    let (x, y) = anchored_popover_pos(
        s,
        ANCHOR,
        w,
        h,
        true,
        (s.viewport[0] - w) * 0.5,
        (s.viewport[1] - h - 60.0).max(8.0),
    );
    el().key("rec-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.record_menu_open = false)
        .child(card.absolute(x, y))
}
