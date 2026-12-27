//! Small form parts the Jam page's windows share: a number you can type in, a labelled row, a text box.

use super::*;
use crate::app_state::KnobValueEdit;
use crate::text_field::TextEdit;

/// A value in a box that a click turns into a field for typing it. `show` is what the box reads,
/// `raw` what the field starts with; Enter or leaving the field passes the text on to `commit`.
#[allow(clippy::too_many_arguments)]
pub(super) fn value_box(
    key: &str,
    s: &AppState,
    theme: &Theme,
    show: &str,
    raw: String,
    label: &str,
    w: f32,
    commit: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let frame = row().w(w).h(26.0).px(6.0).center_y().radius(5.0).fill(theme.input());

    if let Some(k) = s.editing_knob.as_ref().filter(|k| k.key == key) {
        let on_enter = commit.clone();
        let (enter_raw, leave_raw) = (raw.clone(), raw);
        return frame.border(1.0, theme.accent()).child(
            text_input(&k.edit, theme.ui_font(12.0, 500.0))
                .single_line()
                .label(label)
                .help(label)
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .select_all_on_focus(true)
                .on_edit(|s: &mut AppState| match &mut s.editing_knob {
                    Some(k) => &mut k.edit,
                    None => &mut s.knob_edit_dummy,
                })
                .on_submit(move |s: &mut AppState, _tx| take_value(s, &enter_raw, &on_enter))
                .on_focus_lost(move |s: &mut AppState, _tx| take_value(s, &leave_raw, &commit)),
        );
    }

    let k = key.to_string();
    frame
        .key(key)
        .role("spinbutton")
        .focusable(true)
        .label(label)
        .help(tr("common.tipTypeValue"))
        .border(1.0, theme.border())
        .hover_border(theme.accent())
        .cursor(Cursor::Text)
        .on_press(move |s: &mut AppState| {
            s.editing_knob = Some(KnobValueEdit {
                key: k.clone(),
                edit: TextEdit::new(&raw),
            });
        })
        .child(
            text(show)
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
}

/// Ends the typing. Text left as it was changes nothing: the box shows a rounded value.
fn take_value(s: &mut AppState, raw: &str, commit: &impl Fn(&mut AppState, &str)) {
    if let Some(k) = s.editing_knob.take()
        && k.edit.text != raw
    {
        commit(s, &k.edit.text);
    }
}

/// A `value_box` for a plain number.
#[allow(clippy::too_many_arguments)]
pub(super) fn number_box(
    key: &str,
    s: &AppState,
    theme: &Theme,
    show: &str,
    raw: String,
    label: &str,
    w: f32,
    commit: impl Fn(&mut AppState, f64) + Clone + 'static,
) -> El {
    value_box(key, s, theme, show, raw, label, w, move |s, typed| {
        if let Some(v) = crate::ui::widgets::parse_typed_number(typed).filter(|v| v.is_finite()) {
            commit(s, v);
        }
    })
}

/// A form row: the label in a column of its own, then the control.
pub(super) fn form_row(theme: &Theme, label: &str, controls: El) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text(label)
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text_secondary())
                .w(104.0)
                .wrap(),
        )
        .child(controls.w(0.0).grow(1.0).min_w(0.0))
}

/// Muted text beside a control.
pub(super) fn unit(theme: &Theme, label: &str) -> El {
    text(label)
        .font(theme.ui_font(11.5, 400.0))
        .color(theme.modal_text_muted())
}

/// A one-line text box. The `first` of a window has the keyboard when it opens.
#[allow(clippy::too_many_arguments)]
pub(super) fn text_box(
    key: &'static str,
    theme: &Theme,
    edit: &TextEdit,
    label: &str,
    placeholder: &str,
    disabled: bool,
    first: bool,
    get: impl for<'a> Fn(&'a mut AppState) -> &'a mut TextEdit + 'static,
) -> El {
    let frame = row()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .h(28.0)
        .px(9.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border());

    if disabled {
        let shown = if edit.text.is_empty() {
            placeholder
        } else {
            edit.text.as_str()
        };
        return frame.opacity(0.5).child(
            text(shown)
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text_muted())
                .truncate(),
        );
    }

    let input = text_input(edit, theme.ui_font(12.0, 400.0))
        .single_line()
        .label(label)
        .help(label)
        .placeholder(placeholder, theme.modal_text_muted())
        .color(theme.modal_text())
        .grow(1.0)
        .min_w(0.0)
        .on_edit(move |s: &mut AppState| &mut **get(s));
    frame.child(if first {
        input.autofocus().select_all_on_focus(true)
    } else {
        input
    })
}

/// A switch with its label after it.
pub(super) fn labelled_switch(
    key: &str,
    theme: &Theme,
    on: bool,
    label: &str,
    toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .gap(6.0)
        .center_y()
        .child(toggle_switch(key, theme, on, false, toggle).help(label).label(label))
        .child(unit(theme, label))
}
