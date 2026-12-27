//! New folder in a preset list's filter row, and the flyout it opens for the name
//! (`presets/newFolderFlyout.ts`). The folder goes inside the one on show, or at the top level from
//! Recents, Favourites and All Presets.

use super::*;
use crate::text_field::TextEdit;
use crate::ui::dialog::take_focus;
use crate::ui::library::Popover;
use crate::ui::tones::find_folder_recursive;
use crate::ui::widgets::{ButtonLook, skinned_button};

const FIELD: &str = "lib-pop/folder-name";

/// The button's key in the list whose keys start with `list`.
pub(crate) fn key(list: &str) -> String {
    format!("{list}/new-folder-here")
}

/// The folder on show, if it is one that can hold another.
fn parent(s: &AppState) -> Option<&PresetFolder> {
    find_folder_recursive(&s.client.ext.preset_folders, &s.preset_chooser_folder)
}

/// What the button does now: it names the folder the new one goes in.
fn title(s: &AppState) -> String {
    match parent(s) {
        Some(f) => tr_args("presets.newFolderIn", &[("name", &f.name)]),
        None => tr("presets.newFolder").to_string(),
    }
}

pub(super) fn button(s: &AppState, theme: &Theme, on: Place) -> El {
    let key = key(on.key);
    let title = title(s);
    let open = move |s: &mut AppState| {
        s.dropdown = None;
        s.lib_ui.folder_name = TextEdit::new("");
        s.lib_ui.popover = Some(Popover::NewPresetFolder(on.key));
        s.pending_focus_key = Some(FIELD.to_string());
    };
    let button = skinned_button(
        &key,
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some("ui-folder-add"),
        None,
        Some(30.0),
        30.0,
        15.0,
        false,
        open,
    );
    record_anchor(button.label(title.clone()).help(title), &key)
}

/// Makes the folder that was named; without a name the flyout stays.
fn create(s: &mut AppState) {
    let name = s.lib_ui.folder_name.text.trim().to_string();

    if name.is_empty() {
        return;
    }

    let parent = parent(s).map(|f| f.id.clone()).unwrap_or_default();
    s.lib_ui.popover = None;
    s.lib_ui.folder_name = TextEdit::new("");
    s.create_folder_in(&name, &parent);
}

/// What the button opens (`library/popovers.rs` frames it).
pub(crate) fn flyout(s: &AppState, theme: &Theme) -> El {
    let field = text_input(&s.lib_ui.folder_name, theme.ui_font(12.0, 400.0))
        .key(FIELD)
        .single_line()
        .label(tr("common.name"))
        .help(tr("common.name"))
        .placeholder(tr("app.folderName"), theme.modal_text_muted())
        .color(theme.modal_text())
        .grow(1.0)
        .min_w(0.0)
        .on_edit(|s: &mut AppState| &mut s.lib_ui.folder_name)
        .on_submit(|s: &mut AppState, _tx| create(s))
        .on_layout_tx(|s, _, tx| take_focus(s, tx, FIELD));
    col()
        .w_full()
        .gap(8.0)
        .child(
            text(title(s))
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.modal_text())
                .truncate(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(field),
                )
                .child(skinned_button(
                    "lib-pop/folder-create",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(tr("presets.create")),
                    None,
                    28.0,
                    11.5,
                    s.lib_ui.folder_name.text.trim().is_empty(),
                    create,
                )),
        )
}
