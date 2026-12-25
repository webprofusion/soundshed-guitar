//! The list of the library's presets: a line for each, its folders, and their "⋯" menus.

mod folders;
mod menu;
mod rows;

pub(crate) use folders::folder_tree;
pub(crate) use menu::{build_menu_overlay, menu_row};
pub(crate) use rows::{preset_rows, reveal};

use crate::app_state::{AppState, ChooserMenuFor, PendingPresetAction, PresetDrag, PresetFolderDrag, is_real_folder};
use crate::i18n::{tr, tr_args};
use crate::model::PresetSummary;
use crate::model_ext::PresetFolder;
use crate::name_order::compare_names;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{icon_el, record_anchor};
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, text};

/// Where a list is drawn: the start of its keys, and the colours of what is behind it.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub key: &'static str,
    ink: Color,
    soft: Color,
    muted: Color,
}

impl Place {
    /// The library under the preset name.
    pub fn chooser(theme: &Theme) -> Self {
        Self {
            key: "pc",
            ink: theme.modal_text(),
            soft: theme.modal_text_secondary(),
            muted: theme.modal_text_muted(),
        }
    }
}

/// Fingers need taller rows than a mouse.
fn row_height(s: &AppState) -> f32 {
    if s.client.ext.touch_controls() { 44.0 } else { 34.0 }
}

/// The "⋯" at the end of a row: opens its menu under itself.
fn more_button(s: &AppState, on: Place, id: &str, label: String, menu: ChooserMenuFor, size: f32) -> El {
    let anchor = format!("{}/more/{id}", on.key);
    let button = el()
        .key(anchor.clone())
        .role("button")
        .label(label)
        .focusable(true)
        .size(size, size)
        .center()
        .radius(5.0)
        .hover_fill(set_alpha(on.ink, 0.12))
        .cursor(Cursor::Pointer)
        .on_press({
            let anchor = anchor.clone();
            move |s: &mut AppState| {
                let [x, y, w, h] = s.anchor_rects.get(&anchor).copied().unwrap_or_default();
                s.preset_chooser_menu = Some((menu.clone(), x + w - menu::WIDTH, y + h + 2.0));
            }
        })
        .child(icon_el(&s.assets, "ui-more", 13.0, on.soft));
    record_anchor(button, &anchor)
}
