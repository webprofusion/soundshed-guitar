use super::*;
use crate::app_state::offered_preset_tags;
use crate::ui::presets::{Place, folder_tree, preset_rows, reveal};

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
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let effective = s.effective_preset_filter(s.preset_filter);
    let filtered = s.chooser_presets();

    let chip = |label: &'static str, f: PresetFilter| {
        let active = effective == f;
        skinned_button(
            &format!("pc/f/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                s.preset_filter = s.choose_preset_filter(f);
            },
        )
    };

    let narrow = s.is_narrow();
    let on = Place::chooser(theme);

    // Filtered folder counts respecting active source filter (WebView presets/filter.ts parity)
    let visible_ids: std::collections::HashSet<&str> = s
        .client
        .preset_list
        .iter()
        .filter(|p| s.client.preset_passes_source(p))
        .filter(|p| match effective {
            PresetFilter::All => true,
            PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
            PresetFilter::Factory => p.source == "factory",
            PresetFilter::User => p.source != "factory",
        })
        .map(|p| p.id.as_str())
        .collect();
    let (folder_tree, tree_h) = folder_tree(s, theme, on, &visible_ids);
    let card_w = s.fit_w((s.viewport[0] - 80.0).clamp(560.0, 820.0));
    let list_w = card_w
        - 28.0
        - if narrow {
            0.0
        } else {
            preset_chooser_body::FOLDERS_W + 10.0
        };
    let rows = preset_rows(s, theme, on, &filtered, list_w);
    let body = preset_chooser_body::build_preset_chooser_body(s, theme, narrow, filtered.is_empty(), folder_tree, rows);
    let search_box = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(
            text_input(&s.preset_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("app.searchPresets"))
                .placeholder(tr("common.searchPresets"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.preset_search),
        );

    // Below the preset bar, as the WebView's chooser drops from it.
    let mut card_h = s.fit_h((s.viewport[1] - if s.viewport[1] >= 700.0 { 236.0 } else { 116.0 }).clamp(360.0, 600.0));

    // No taller than its two lists need.
    if !narrow && s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets {
        let longest = tree_h.max(reveal(s, filtered.len() + 3) + 8.0);
        card_h = card_h.min((longest + 110.0).max(240.0));
    }

    let top = if s.viewport[1] >= 700.0 {
        176.0
    } else {
        56.0_f32.min(s.viewport[1] - card_h - 8.0)
    };
    let head = || row().w_full().center_y().gap(8.0);
    let tabs = |head: El| {
        head.child(pc_pill(
            "pc/tab-p",
            theme,
            tr("common.presets"),
            s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets,
            |s| s.preset_chooser_tab = crate::app_state::PresetChooserTab::Presets,
        ))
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
    let finds = |head: El| {
        let on_presets = s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets;
        head.child(search_box.w(0.0).grow(1.0).min_w(0.0))
            .child(if on_presets {
                chip(tr("common.all"), PresetFilter::All)
            } else {
                el()
            })
            .child(if on_presets {
                chip(tr("common.user"), PresetFilter::User)
            } else {
                el()
            })
            .child(if on_presets && factory_on {
                chip(tr("common.factory"), PresetFilter::Factory)
            } else {
                el()
            })
    };
    let close = skinned_button(
        "pc/close",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(24.0),
        24.0,
        12.5,
        false,
        |s| {
            s.preset_chooser_open = false;
            s.client.loading_preset_id.clear();
        },
    )
    .help(tr("common.close"));
    // The open folder's presets, or all the user's own.
    let export = (s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets).then(|| {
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
            .child(finds(head()))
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
        .child(if s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets {
            let mut tags = row().w_full().gap(4.0).center_y().flex_wrap();

            for tg in offered_preset_tags(s.chooser_folder_presets(), &s.preset_chooser_tags) {
                let on = s.preset_chooser_tags.contains(&tg);
                let tg_owned = tg.clone();
                tags = tags.child(
                    row()
                        .key(format!("pc/tag/{tg}"))
                        .role("button")
                        .focusable(true)
                        .h(22.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
                        .border(1.0, if on { theme.accent() } else { Color::TRANSPARENT })
                        .hover_fill(set_alpha(theme.modal_text(), 0.06))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            if !s.preset_chooser_tags.remove(&tg_owned) {
                                s.preset_chooser_tags.insert(tg_owned.clone());
                            }
                        })
                        .child(text(tg).font(theme.ui_font(10.5, 500.0)).color(if on {
                            theme.accent()
                        } else {
                            theme.modal_text_secondary()
                        })),
                );
            }

            if !s.preset_chooser_tags.is_empty() {
                tags = tags.child(skinned_button(
                    "pc/tag-clear",
                    theme,
                    &s.assets,
                    ButtonLook::Plain,
                    None,
                    Some(tr("common.clear")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.preset_chooser_tags.clear();
                    },
                ));
            }

            tags
        } else {
            el()
        })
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
