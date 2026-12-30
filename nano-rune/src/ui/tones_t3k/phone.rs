//! TONE3000 in a phone-sized window: one bar over the list. How old the results are, their pages and
//! what narrows them are in the bar's menus or at the end of the list.

use rune::{El, col};

use super::footer::{fetched_at, refresh, updated_text};
use super::search::categories;
use super::*;
use crate::ui::library::chrome::Menu;
use crate::ui::page_bar::{BAR_H, Panel, more_menu, panel_button, panel_choices};

pub(super) fn build(s: &AppState, theme: &Theme) -> El {
    let shown = s.tones_t3k_mode;
    let offered = modes(shown);
    let items = offered
        .iter()
        .map(|(mode, name)| DropdownItem::new(*name, *mode == shown))
        .collect();
    let name = offered.iter().find(|(mode, _)| *mode == shown).map_or("", |(_, n)| *n);
    let mode = dropdown("t3k/mode", s, theme, name, None, BAR_H, items, move |s, i| {
        if let Some((mode, _)) = offered.get(i) {
            show_mode(s, *mode);
        }
    });
    // Discover shows every kind; a search is always of one, so the button names it.
    let filter = if shown == T3kMode::Search {
        categories()
            .iter()
            .find(|(id, _)| *id == s.tones_t3k_category)
            .map_or(tr("common.filter"), |(_, name)| *name)
    } else {
        tr("common.filter")
    };
    let find = matches!(shown, T3kMode::Discover | T3kMode::Search).then(|| {
        [
            search_field(s, theme, BAR_H),
            panel_button(s, theme, Panel::ToneFilters, filter, 0, tr("common.filter")),
        ]
    });
    let bar = crate::ui::tones::tones_bar(s, theme)
        .lead([mode])
        .find(find.into_iter().flatten())
        .tail([more_menu(s, theme, "t3k/more", tr("common.options"), more_items)])
        .build(s, theme);
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(bar)
        .child(build_mode(s, theme))
}

fn more_items(s: &AppState) -> Menu {
    let mut m = Menu::default();

    if s.tones_t3k_mode != T3kMode::Audio {
        m.item(tr("common.refresh"), refresh);
    }

    m.item(tr("common.visitTone3000"), |s| {
        s.proto.open_url(app_config::LINK_TONE3000)
    });
    let age = updated_text(fetched_at(s));

    if s.tones_t3k_mode != T3kMode::Audio && !age.is_empty() {
        m.note(age);
    }

    m
}

/// The categories and the order. Choosing one searches, as it does elsewhere.
pub(crate) fn filter_panel(s: &AppState, theme: &Theme) -> El {
    let categories = categories();
    let picked = categories.iter().position(|(id, _)| *id == s.tones_t3k_category);
    col()
        .w_full()
        .gap(10.0)
        .child(panel_choices(
            s,
            theme,
            "t3k/cat",
            tr("common.category"),
            &categories.map(|(_, name)| name),
            picked,
            move |s, i| {
                s.tones_t3k_category = categories[i].0.to_string();
                search_from_first(s);
            },
        ))
        .child(panel_choices(
            s,
            theme,
            "t3k/sort",
            tr("common.sort"),
            &sorts().map(|(_, name)| name),
            Some(sort_index(s)),
            sort_by,
        ))
}
