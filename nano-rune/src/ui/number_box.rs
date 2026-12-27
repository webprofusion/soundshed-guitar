//! A small number field with its unit after it, as the WebView's number inputs in a panel.

use crate::app_state::{AppState, KnobValueEdit};
use crate::text_field::TextEdit;
use crate::theme::{Theme, set_alpha};
use rune::{Cursor, El, el, row, text, text_input};
use std::rc::Rc;

pub(crate) struct NumberBox<'a> {
    /// Its element key, and the key of its edit.
    pub key: String,
    /// The number, as shown and as an edit starts with it.
    pub value: String,
    /// Drawn after the number; empty centres the number in the field.
    pub unit: &'a str,
    pub label: &'a str,
    pub width: f32,
    pub size: f32,
    pub min: f64,
    pub max: f64,
}

/// A typed number: a comma for the point, a unit after it and "1.5k" are all taken.
pub(crate) fn parse_number(typed: &str) -> Option<f64> {
    let lower = typed.trim().to_lowercase().replace('\u{2212}', "-").replace(',', ".");
    let digits = lower.trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace());
    let thousands = lower[digits.len()..].trim_start().starts_with('k');
    let value: f64 = digits.parse().ok()?;
    let value = if thousands { value * 1000.0 } else { value };
    value.is_finite().then_some(value)
}

pub(crate) fn number_box(
    s: &AppState,
    theme: &Theme,
    b: &NumberBox<'_>,
    set: impl Fn(&mut AppState, f64) + 'static,
) -> El {
    let ink = theme.text();
    let font = theme.ui_font(b.size, 600.0);
    let editing = s.editing_knob.as_ref().filter(|e| e.key == b.key);
    let field = row().w(b.width).h(b.size + 6.0).center_y().px(1.0);
    let field = if let Some(open) = editing {
        let set = Rc::new(set);
        let (min, max) = (b.min, b.max);
        let commit = move |s: &mut AppState| {
            if let Some(typed) = s.editing_knob.take()
                && let Some(v) = parse_number(&typed.edit.text)
            {
                set(s, v.clamp(min, max));
            }
        };
        let commit = Rc::new(commit);
        let on_leave = commit.clone();
        field.key(format!("{}/ed", b.key)).child(
            text_input(&open.edit, font)
                .single_line()
                .label(b.label)
                .help(b.label)
                .color(ink)
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .select_all_on_focus(true)
                .on_edit(|s: &mut AppState| match &mut s.editing_knob {
                    Some(k) => &mut k.edit,
                    None => &mut s.knob_edit_dummy,
                })
                .on_submit(move |s: &mut AppState, _tx| commit(s))
                .on_focus_lost(move |s: &mut AppState, _tx| on_leave(s)),
        )
    } else {
        let (key, raw) = (b.key.clone(), b.value.clone());
        let field = field.key(b.key.clone());
        let field = if b.unit.is_empty() {
            field.justify_center()
        } else {
            field.justify_end()
        };
        field
            .cursor(Cursor::Text)
            .focusable(true)
            .role("textbox")
            .label(format!("{} {}", b.label, b.value))
            .help(format!("{} {}", b.label, b.value))
            .hover_fill(set_alpha(ink, 0.06))
            .on_press(move |s: &mut AppState| {
                s.editing_knob = Some(KnobValueEdit {
                    key: key.clone(),
                    edit: TextEdit::new(&raw),
                });
            })
            .child(text(b.value.as_str()).font(font).color(ink))
    };
    let line = if editing.is_some() {
        theme.accent()
    } else {
        theme.border()
    };
    row()
        .gap(2.0)
        .center_y()
        .child(field.child(el().absolute(0.0, b.size + 5.0).w(b.width).h(1.0).fill(line)))
        .children((!b.unit.is_empty()).then(|| text(b.unit).font(font).color(theme.text_secondary())))
}

#[cfg(test)]
mod tests {
    use super::parse_number;

    #[test]
    fn typed_numbers_may_carry_a_unit() {
        assert_eq!(parse_number(" 3.5 dB"), Some(3.5));
        assert_eq!(parse_number("-2,5"), Some(-2.5));
        assert_eq!(parse_number("\u{2212}6"), Some(-6.0));
        assert_eq!(parse_number("1.5k"), Some(1500.0));
        assert_eq!(parse_number("1.5 kHz"), Some(1500.0));
        assert_eq!(parse_number("Hz"), None);
        assert_eq!(parse_number(""), None);
    }
}
