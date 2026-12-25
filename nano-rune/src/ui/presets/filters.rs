use super::*;
use crate::app_state::{DropdownItem, PresetFilter, offered_preset_tags};
use crate::ui::widgets::{ButtonLook, dropdown, skinned_button};

/// The search, which reads every word in all that a preset holds.
pub(crate) fn search_box(s: &AppState, theme: &Theme, on: Place) -> El {
    row()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, on.line)
        .child(
            text_input(&s.preset_search, theme.ui_font(12.0, 400.0))
                .key(format!("{}/search", on.key))
                .single_line()
                .label(tr("app.searchPresets"))
                .placeholder(tr("common.searchPresets"), on.muted)
                .color(on.ink)
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.preset_search),
        )
}

/// All, User or Factory.
pub(crate) fn source_chips(s: &AppState, theme: &Theme, on: Place) -> El {
    let chosen = s.preset_source();
    row().gap(8.0).center_y().children(
        [
            ("all", tr("common.all"), PresetFilter::All),
            ("user", tr("common.user"), PresetFilter::User),
            ("factory", tr("common.factory"), PresetFilter::Factory),
        ]
        .map(|(key, label, source)| {
            skinned_button(
                &format!("{}/f/{key}", on.key),
                theme,
                &s.assets,
                if chosen == source {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(label),
                None,
                26.0,
                11.0,
                false,
                move |s| s.choose_preset_source(source),
            )
        }),
    )
}

/// The tags of the presets in the open folder, and the order of the list at the end of them.
pub(crate) fn tags_and_sort(s: &AppState, theme: &Theme, on: Place) -> El {
    let mut tags = row().w(0.0).grow(1.0).min_w(0.0).gap(4.0).center_y().flex_wrap();

    for tag in offered_preset_tags(s.chooser_folder_presets(), &s.preset_chooser_tags) {
        tags = tags.child(tag_chip(s, theme, on, tag));
    }

    if !s.preset_chooser_tags.is_empty() {
        tags = tags.child(skinned_button(
            &format!("{}/tag-clear", on.key),
            theme,
            &s.assets,
            ButtonLook::Plain,
            None,
            Some(tr("common.clear")),
            None,
            22.0,
            11.0,
            false,
            |s| s.preset_chooser_tags.clear(),
        ));
    }

    let rated = s.presets_by_rating();
    let sort = dropdown(
        &format!("{}/sort", on.key),
        s,
        theme,
        tr(if rated { "common.topRated" } else { "common.nameAZ2" }),
        Some(116.0),
        26.0,
        vec![
            DropdownItem::new(tr("common.nameAZ2"), !rated),
            DropdownItem::new(tr("common.topRated"), rated),
        ],
        |s, i| s.sort_presets_by_rating(i == 1),
    )
    .label(tr("common.sortPresets"));
    row().w_full().gap(10.0).items_start().child(tags).child(sort)
}

fn tag_chip(s: &AppState, theme: &Theme, on: Place, tag: String) -> El {
    let chosen = s.preset_chooser_tags.contains(&tag);
    let label = tag.clone();
    row()
        .key(format!("{}/tag/{tag}", on.key))
        .role("button")
        .focusable(true)
        .h(24.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .fill(if chosen {
            theme.accent_tint()
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if chosen { theme.accent() } else { Color::TRANSPARENT })
        .hover_fill(set_alpha(on.ink, 0.06))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            if !s.preset_chooser_tags.remove(&tag) {
                s.preset_chooser_tags.insert(tag.clone());
            }
        })
        .child(
            text(label)
                .font(theme.ui_font(11.0, 500.0))
                .color(if chosen { theme.accent() } else { on.soft }),
        )
}
