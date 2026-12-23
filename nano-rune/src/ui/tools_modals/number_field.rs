//! The tool windows' number field: always there to type in, with a pair of steppers, and moved by
//! the arrow keys (`<input type="number">` with its ▲ ▼).
use super::*;
use crate::text_field::TextEdit;
use crate::ui::widgets::parse_typed_number;

/// Steps a coarse move makes: Shift with an arrow, the wheel or a stepper.
pub(super) const COARSE: f64 = 10.0;

pub(super) struct NumberField {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub value: fn(&AppState) -> f64,
    pub set: fn(&mut AppState, f64),
    pub edit: fn(&mut AppState) -> &mut TextEdit,
}

impl NumberField {
    /// A value the field takes: in range, and a whole number of steps.
    pub fn fit(&self, v: f64) -> f64 {
        let per_unit = (1.0 / self.step).round();
        (v.clamp(self.min, self.max) * per_unit).round() / per_unit
    }

    /// Moves the value, and keeps the field focused for the next arrow.
    pub fn nudge(&self, s: &mut AppState, steps: f64) {
        let v = (self.value)(s) + steps * self.step;
        (self.edit)(s).clear();
        (self.set)(s, self.fit(v));
    }

    /// Takes what was typed. Anything but a number leaves the value as it was.
    fn commit(&self, s: &mut AppState) {
        let typed = parse_typed_number(&(self.edit)(s).text).filter(|v| v.is_finite());
        (self.edit)(s).clear();

        if let Some(v) = typed {
            let v = self.fit(v);

            if v != (self.value)(s) {
                (self.set)(s, v);
            }
        }
    }
}

/// The field's text: the value until something is typed over it.
pub(super) fn number_text(field: &'static NumberField, edit: &TextEdit, shown: String, size: f32, theme: &Theme) -> El {
    text_input(edit, theme.ui_font(size, 600.0))
        .single_line()
        .placeholder(shown, theme.modal_text())
        .color(theme.modal_text())
        .grow(1.0)
        .min_w(0.0)
        .on_edit(|s: &mut AppState| &mut *(field.edit)(s))
        .on_submit(|s: &mut AppState, _tx| field.commit(s))
        .on_focus_lost(|s: &mut AppState, _tx| field.commit(s))
        .on_input_key(|s: &mut AppState, ev, _tx| {
            let way = match ev.key {
                Key::Up => 1.0,
                Key::Down => -1.0,
                Key::Escape if !(field.edit)(s).text.is_empty() => {
                    (field.edit)(s).clear();
                    return true;
                }
                _ => return false,
            };

            field.nudge(s, if ev.mods.shift { way * COARSE } else { way });
            true
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    static PITCH: NumberField = NumberField {
        min: 400.0,
        max: 480.0,
        step: 0.1,
        value: |s| s.client.ext.tuner.reference_hz,
        set: |s, v| s.client.ext.tuner.reference_hz = v,
        edit: |s| &mut s.tuner_ref_edit,
    };

    #[test]
    fn an_arrow_leaves_the_field_focused() {
        let mut s = AppState::for_tests();
        s.client.ext.tuner.reference_hz = 440.0;
        s.tuner_ref_edit = TextEdit::new("4");
        s.tuner_ref_edit.focused = true;
        PITCH.nudge(&mut s, 1.0);
        PITCH.nudge(&mut s, 1.0);
        assert_eq!(s.client.ext.tuner.reference_hz, 440.2);
        assert!(s.tuner_ref_edit.focused && s.tuner_ref_edit.text.is_empty());
    }

    #[test]
    fn typed_text_sets_the_value_and_anything_else_leaves_it() {
        let mut s = AppState::for_tests();
        s.client.ext.tuner.reference_hz = 440.0;
        s.tuner_ref_edit = TextEdit::new("abc");
        PITCH.commit(&mut s);
        assert_eq!(s.client.ext.tuner.reference_hz, 440.0);
        s.tuner_ref_edit = TextEdit::new("432");
        PITCH.commit(&mut s);
        assert_eq!(s.client.ext.tuner.reference_hz, 432.0);
    }

    #[test]
    fn values_stay_in_range_and_on_a_step() {
        let field = |min, max, step| NumberField {
            min,
            max,
            step,
            value: |_| 0.0,
            set: |_, _| {},
            edit: |s| &mut s.tuner_ref_edit,
        };
        let bpm = field(30.0, 300.0, 1.0);
        assert_eq!(bpm.fit(119.6), 120.0);
        assert_eq!(bpm.fit(12.0), 30.0);
        assert_eq!(bpm.fit(999.0), 300.0);
        let pitch = field(400.0, 480.0, 0.1);
        assert_eq!(pitch.fit(432.04), 432.0);
        assert_eq!(pitch.fit(441.26), 441.3);
    }
}
