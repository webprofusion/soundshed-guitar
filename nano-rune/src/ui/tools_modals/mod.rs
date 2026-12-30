mod looper;
mod looper_layers;
mod looper_options;
mod metronome;
mod midi;
mod midi_add_mapping;
mod midi_keys;
mod midi_learn_menu;
mod midi_mappings;
mod midi_output;
mod midi_slots;
mod midi_target_list;
mod number_field;
mod tuner;
mod tuner_intonation;

pub use looper::{build_looper_strip, looper_button_name, looper_button_tip, looper_state_ink};
pub use metronome::{build_metronome_modal_overlay, default_beat_pattern_for};
pub use midi::build_midi_modal_overlay;
pub use midi_learn_menu::build_midi_learn_menu_overlay;
pub use tuner::{build_tuner_modal_overlay, build_tuner_page};

use crate::app_state::{AppState, ConfirmAction, DropdownItem, SaveFirst};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model_ext::{
    INTONATION_MAX_FRET, IntonationQuality, LooperState, format_intonation_cents, fret_reading, intonation_advice,
    string_advice,
};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::dialog::{close_button, title_bar};
use crate::ui::fit_row::{fit_row, keep_label, narrow_icon};
use crate::ui::widgets::{ButtonLook, dropdown, h_slider, icon_el, rotary_knob, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{Color, Cursor, El, Key, LineCap, Shape, Spring, canvas, col, el, row, spacer, text, text_input};
use serde_json::json;

#[cfg(test)]
mod meter_tests {
    use super::*;

    #[test]
    fn default_patterns_follow_the_engine() {
        let p = |n, d, g| {
            default_beat_pattern_for(n, d, g)
                .iter()
                .map(|l| l.chars().next().unwrap())
                .collect::<String>()
        };
        assert_eq!(p(4, 4, ""), "annn");
        assert_eq!(p(5, 4, ""), "annnn");
        assert_eq!(p(6, 8, ""), "annmnn");
        assert_eq!(p(7, 8, "2+2+3"), "anmnmnn");
        assert_eq!(p(5, 8, "3+2"), "annmn");
        assert_eq!(p(7, 8, "3+3"), "annnnnn"); // does not add up: dropped
    }
}
