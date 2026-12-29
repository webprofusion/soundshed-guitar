use super::*;
use crate::app_state::{DropdownItem, PresetFilter};
use crate::ui::page_bar::panel_choices;
use crate::ui::tag_filter;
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
                .help(tr("app.searchPresets"))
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

/// New folder, the tag filter, the tags that are on, and the order of the list at the end of them.
pub(crate) fn tags_and_sort(s: &AppState, theme: &Theme, on: Place) -> El {
    let rated = s.presets_by_rating();
    let sort = dropdown(
        &format!("{}/sort", on.key),
        s,
        theme,
        tr(if rated { "common.topRated" } else { "common.nameAZ2" }),
        Some(116.0),
        30.0,
        vec![
            DropdownItem::new(tr("common.nameAZ2"), !rated),
            DropdownItem::new(tr("common.topRated"), rated),
        ],
        |s, i| s.sort_presets_by_rating(i == 1),
    )
    .help(tr("common.sortPresets"))
    .label(tr("common.sortPresets"));
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(new_folder::button(s, theme, on))
        .child(tag_filter::button(s, theme, on.tags))
        .child(
            row()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(6.0)
                .center_y()
                .flex_wrap()
                .children(tag_filter::chips(s, theme, on.tags)),
        )
        .child(sort)
}

/// How many of the filters in a phone's panel are on.
pub(crate) fn filters_set(s: &AppState) -> usize {
    s.preset_chooser_tags.len() + usize::from(s.preset_source() != PresetFilter::All)
}

/// The filters and the order as a phone has them, in one panel.
pub(crate) fn filter_panel(s: &AppState, theme: &Theme) -> El {
    let sources = [PresetFilter::All, PresetFilter::User, PresetFilter::Factory];
    let picked = sources.iter().position(|source| *source == s.preset_source());
    col()
        .w_full()
        .gap(10.0)
        .child(panel_choices(
            s,
            theme,
            "tl/f",
            tr("common.source"),
            &[tr("common.all"), tr("common.user"), tr("common.factory")],
            picked,
            move |s, i| s.choose_preset_source(sources[i]),
        ))
        .child(panel_choices(
            s,
            theme,
            "tl/sort",
            tr("common.sort"),
            &[tr("common.nameAZ2"), tr("common.topRated")],
            Some(usize::from(s.presets_by_rating())),
            |s, i| s.sort_presets_by_rating(i == 1),
        ))
        .child(row().child(tag_filter::button(s, theme, TagList::YourPresets)))
}
