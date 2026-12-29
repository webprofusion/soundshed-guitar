//! The list of the library's presets: a line for each, its folders, and their "⋯" menus. The
//! library under the preset name and Tones > Your Presets both show it, with one folder, search,
//! source, set of tags and order between them.

mod filters;
mod folders;
mod lists;
mod menu;
pub(crate) mod new_folder;
mod rows;

pub(crate) use filters::{filter_panel, filters_set, search_box, source_chips, tags_and_sort};
pub(crate) use folders::folder_name;
pub(crate) use lists::{folder_panel, folders_and_presets, preset_list};
pub(crate) use menu::{build_menu_overlay, menu_row};

use folders::folder_tree;
use rows::{preset_rows, reveal};

use crate::app_state::{AppState, ChooserMenuFor, PendingPresetAction, PresetDrag, PresetFolderDrag, is_real_folder};
use crate::i18n::{tr, tr_args};
use crate::model::{Page, PresetSummary};
use crate::model_ext::PresetFolder;
use crate::name_order::compare_names;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::tag_filter::TagList;
use crate::ui::widgets::{icon_el, record_anchor};
use rune::{Color, Cursor, El, col, el, row, text, text_input};

/// Where a list is drawn: the start of its keys, and the colours of what is behind it.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub key: &'static str,
    tags: TagList,
    ink: Color,
    soft: Color,
    muted: Color,
    line: Color,
}

impl Place {
    /// The library under the preset name.
    pub fn chooser(theme: &Theme) -> Self {
        Self {
            key: "pc",
            tags: TagList::PresetChooser,
            ink: theme.modal_text(),
            soft: theme.modal_text_secondary(),
            muted: theme.modal_text_muted(),
            line: theme.modal_border(),
        }
    }

    /// Tones > Your Presets.
    pub fn page(theme: &Theme) -> Self {
        Self {
            key: "tl",
            tags: TagList::YourPresets,
            ink: theme.text(),
            soft: theme.text_secondary(),
            muted: theme.text_muted(),
            line: theme.border(),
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
        .help(label.as_str())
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
                s.lib_ui.popover = None;
                s.preset_chooser_menu = Some((menu.clone(), x + w - menu::WIDTH, y + h + 2.0));
            }
        })
        .child(icon_el(&s.assets, "ui-more", 13.0, on.soft));
    record_anchor(button, &anchor)
}
