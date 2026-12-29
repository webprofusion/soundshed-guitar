use super::*;
use crate::app_state::{PresetFilter, TonesTab};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::{ButtonLook, skinned_button};
use std::collections::HashSet;

/// The folders and the presets of the open one, `width` wide in all: side by side, or with the
/// folders over the list where `narrow`. Also says how tall the longer of them is.
pub(crate) fn folders_and_presets(s: &AppState, theme: &Theme, on: Place, width: f32, narrow: bool) -> (El, f32) {
    let (tree, tree_h) = folder_tree(s, theme, on, &of_the_source(s));
    let folders_w = if width < 520.0 { 150.0 } else { 196.0 };
    let list_w = if narrow { width } else { width - folders_w - 10.0 };
    let folders = col()
        .min_h(0.0)
        .child(scroller(theme, format!("{}/scroll-folders", on.key), tree));
    let list = col()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(preset_list(s, theme, on, list_w));
    let needs = tree_h.max(reveal(s, s.chooser_presets().len() + 3) + 8.0);

    // A phone held upright has the folders over the list, a few of them in view.
    let both = if narrow {
        let folders_h = (s.viewport[1] * 0.28).min(180.0);
        col().gap(8.0).child(folders.w_full().h(folders_h)).child(list.w_full())
    } else {
        row()
            .gap(10.0)
            .child(folders.w(folders_w).h_full())
            .child(list.h_full())
    };
    (both.w_full().grow(1.0).min_h(0.0), needs)
}

/// The presets the source filter leaves.
fn of_the_source(s: &AppState) -> HashSet<&str> {
    let source = s.preset_source();
    s.client
        .preset_list
        .iter()
        .filter(|p| source == PresetFilter::All || (p.source == "factory") == (source == PresetFilter::Factory))
        .map(|p| p.id.as_str())
        .collect()
}

/// The folders as a phone has them, in a panel under the one on show.
pub(crate) fn folder_panel(s: &AppState, theme: &Theme) -> El {
    let on = Place {
        key: "tl",
        ..Place::chooser(theme)
    };
    folder_tree(s, theme, on, &of_the_source(s)).0
}

fn scroller(theme: &Theme, key: String, inner: El) -> El {
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(inner)
}

/// The presets of the open folder, `list_w` wide.
pub(crate) fn preset_list(s: &AppState, theme: &Theme, on: Place, list_w: f32) -> El {
    let presets = s.chooser_presets();
    let mut list = col().w_full().child(preset_rows(s, theme, on, &presets, list_w));

    if presets.is_empty() {
        list = list.child(nothing_here(s, theme, on));
    }

    // Another folder starts at its top.
    let list_key = format!("{}/scroll-presets/{}", on.key, s.preset_chooser_folder);
    scroller(theme, list_key.clone(), list).on_layout_tx(move |s: &mut AppState, _r, tx| {
        if std::mem::take(&mut s.preset_chooser_reveal) {
            tx.scroll_into_view(format!("{}/fld/{}", on.key, s.preset_chooser_folder));
            let playing = &s.client.active_preset_id;
            let at = s.chooser_presets().iter().position(|p| p.id == *playing);
            // Not a glide: a row must not move under a click.
            tx.scroll_to_instant(list_key.as_str(), 0.0, at.map_or(0.0, |at| reveal(s, at)));
        }

        tx.live_only();
    })
}

/// Why the list is empty, and where to find presets when there are none at all.
fn nothing_here(s: &AppState, theme: &Theme, on: Place) -> El {
    let folder = s.preset_chooser_folder.as_str();
    let says = if !s.chooser_folder_presets().is_empty() {
        "common.noPresetsMatchThisSearch"
    } else {
        match folder {
            "__favorites__" => "common.noFavouritesYetUseThe",
            "__recents__" => "common.presetsYouLoadWillShow",
            "" => "common.noPresetsOnThisMachine",
            _ => "common.thisFolderIsEmpty",
        }
    };
    let browse = says == "common.noPresetsOnThisMachine" && s.client.ext.feature_enabled("onlineTones");
    col()
        .w_full()
        .py(24.0)
        .items_center()
        .gap(10.0)
        .child(text(tr(says)).font(theme.ui_font(12.0, 500.0)).color(on.muted).wrap())
        .children(browse.then(|| {
            skinned_button(
                &format!("{}/browse-community", on.key),
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.browseCommunityPresets")),
                None,
                28.0,
                11.0,
                false,
                |s| {
                    s.close_all_popovers();
                    s.page = Page::Tones;
                    s.tones_tab = TonesTab::Community;

                    if s.client.ext.community_items.is_empty() {
                        s.proto.fetch_community(&mut s.client, "items", "");
                    }
                },
            )
        }))
}
