use super::*;
use crate::ui::dialog::close_button;
use crate::ui::presets::{Place, folders_and_presets, search_box, source_chips, tags_and_sort};

/// The chooser's Presets / Multi-Rig switch: full-round pills, the open one filled with the accent.
pub(super) fn pc_pill(
    key: &str,
    theme: &Theme,
    label: &'static str,
    active: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key.to_string())
        .role("tab")
        .focusable(true)
        .h(28.0)
        .px(14.0)
        .center()
        .radius(14.0)
        .fill(if active {
            theme.accent()
        } else {
            set_alpha(theme.modal_text(), 0.08)
        })
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(text(label).font(theme.ui_font(11.5, 700.0)).color(if active {
            theme.on_accent()
        } else {
            theme.modal_text()
        }))
}

/// The library under the preset name (`preset-library-popover.html`): Presets and Multi-Rig tabs,
/// the search and filters, the folders, and a line for each preset.
pub fn build_preset_chooser_overlay(s: &AppState, theme: &Theme) -> El {
    let folder = s.preset_chooser_folder.as_str();
    let folder_preset_set = s.chooser_folder_ids();
    let on_presets = s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets;
    let narrow = s.is_narrow();
    let on = Place::chooser(theme);
    let card_w = s.fit_w((s.viewport[0] - 80.0).clamp(560.0, 820.0));
    let (body, longest) = if on_presets {
        folders_and_presets(s, theme, on, card_w - 28.0, narrow)
    } else {
        let none = s.client.ext.mixer.composite_presets.is_empty();
        (
            preset_chooser_body::multi_rig_list(s, theme),
            if none { 0.0 } else { f32::INFINITY },
        )
    };

    // Below the preset bar, as the WebView's chooser drops from it.
    let mut card_h = s.fit_h((s.viewport[1] - if s.viewport[1] >= 700.0 { 236.0 } else { 116.0 }).clamp(360.0, 600.0));

    // No taller than its two lists need.
    if !narrow || longest == 0.0 {
        card_h = card_h.min((longest + 110.0).max(240.0));
    }

    let top = if s.viewport[1] >= 700.0 {
        176.0
    } else {
        56.0_f32.min(s.viewport[1] - card_h - 8.0)
    };
    let head = || row().w_full().center_y().gap(8.0);
    let tabs = |head: El| {
        head.child(pc_pill("pc/tab-p", theme, tr("common.presets"), on_presets, |s| {
            s.preset_chooser_tab = crate::app_state::PresetChooserTab::Presets
        }))
        .child(if s.client.ext.feature_enabled("multiRig") {
            pc_pill(
                "pc/tab-mr",
                theme,
                tr("common.multiRig"),
                s.preset_chooser_tab == crate::app_state::PresetChooserTab::MultiRig,
                |s| s.preset_chooser_tab = crate::app_state::PresetChooserTab::MultiRig,
            )
        } else {
            el()
        })
    };
    // Nothing to search while there is no Multi-Rig.
    let searchable = on_presets || !s.client.ext.mixer.composite_presets.is_empty();
    let finds = |head: El| {
        if !searchable {
            return head.child(spacer());
        }

        head.child(search_box(s, theme, on).w(0.0).grow(1.0).min_w(0.0))
            .children(on_presets.then(|| source_chips(s, theme, on)))
    };
    let close = close_button(s, theme, "pc/close", |s| {
        s.preset_chooser_open = false;
        s.client.loading_preset_id.clear();
    });
    // The open folder's presets, or all the user's own.
    let export = on_presets.then(|| {
        let folder_name = is_real_folder(folder)
            .then(|| crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, folder))
            .flatten()
            .map(|f| f.name.clone());
        let ids: Vec<String> = s
            .client
            .preset_list
            .iter()
            .filter(|p| match (&folder_name, &folder_preset_set) {
                (Some(_), Some(set)) => set.contains(&p.id),
                _ => p.source != "factory",
            })
            .map(|p| p.id.clone())
            .collect();
        let name = folder_name.unwrap_or_else(|| tr("app.allUserPresets").to_string());
        skinned_button(
            "pc/export",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-share"),
            None,
            Some(24.0),
            24.0,
            12.5,
            ids.is_empty(),
            move |s| s.proto.export_preset_archive(&ids, &name),
        )
        .help(tr("library.exportPresets"))
    });
    let header = if narrow {
        col()
            .w_full()
            .gap(8.0)
            .child(tabs(head()).child(spacer()).children(export).child(close))
            .children(searchable.then(|| finds(head())))
    } else {
        finds(tabs(head())).children(export).child(close)
    };
    let card = col()
        .key("preset-chooser/card")
        .w(card_w)
        .h(card_h)
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .children(on_presets.then(|| tags_and_sort(s, theme, on)))
        .child(body);

    let x = ((s.viewport[0] - card_w) * 0.5).max(8.0);
    let backdrop = el().key("preset-chooser/backdrop").absolute(0.0, 0.0);
    // Out of the way while a preset is dragged, as it may go to a setlist pad beside the chooser.
    let backdrop = if s.dragging_preset.is_some() {
        backdrop.size(0.0, 0.0)
    } else {
        backdrop
            .w_full()
            .h_full()
            .fill(argb(0x55000000))
            .on_press(|s: &mut AppState| {
                s.preset_chooser_open = false;
                s.client.loading_preset_id.clear();
            })
    };
    backdrop.child(card.absolute(x, top))
}
