//! What stays in view under Discover, Search and Favourites: how old the results are, Refresh,
//! and the pages (`tone3000-pagination`, `tone3000BrowserCache.ts`).

use std::time::Instant;

use rune::{El, row, spacer, text};

use super::favourites_open;
use crate::app_state::{AppState, T3kMode};
use crate::i18n::{tr, tr_args};
use crate::theme::Theme;
use crate::ui::widgets::{ButtonLook, skinned_button};

/// How long ago results were fetched, in words.
pub(crate) fn age_text(at: Instant) -> String {
    let minutes = at.elapsed().as_secs() / 60;

    match minutes {
        0 => "just now".to_string(),
        1..60 => tr_args("common.minAgo", &[("minutes", &minutes)]),
        _ => tr_args("common.hoursAgo", &[("count", &(minutes / 60))]),
    }
}

/// "Updated 5 min ago", or nothing when there are no results yet.
pub(crate) fn updated_text(at: Option<Instant>) -> String {
    at.map(|at| tr_args("common.updated", &[("when", &age_text(at))]))
        .unwrap_or_default()
}

/// "Page 2 of 14".
pub(crate) fn page_text(page: i32, pages: i32) -> String {
    let of = if pages > 0 {
        tr_args("tone3000.of", &[("totalPages", &pages)])
    } else {
        String::new()
    };
    tr_args("common.page2", &[("page", &page), ("totalPages", &of)])
}

/// Shows the page `t3k_page` of the list on screen; results fetched within the hour are reused.
pub(super) fn fetch_list(s: &mut AppState) {
    // The picker's architecture filter is not the page's.
    s.client.ext.t3k_arch.clear();

    if s.tones_t3k_mode == T3kMode::Favorites {
        if favourites_open(s) {
            s.proto
                .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "popular", "all", "");
        } else {
            s.client.ext.t3k_request = "t3k:favorites:".to_string();
            s.client.ext.t3k_loading = false;
            s.client.ext.t3k_error.clear();
            s.client.ext.t3k_tones.clear();
        }

        return;
    }

    s.client.ext.t3k_page = s.lib_ui.t3k_search_page.max(1);
    let query = s.tones_t3k_search.text.trim().to_string();
    let sort = s.tones_t3k_sort.clone();
    let category = s.tones_t3k_category.clone();
    let creator = s
        .t3k_creator_filter
        .as_ref()
        .map(|(user, _)| user.clone())
        .unwrap_or_default();
    s.proto
        .fetch_tone3000_with_creator(&mut s.client, "search", &query, &sort, &category, &creator);
}

/// Leaves a tone's page for Search and shows its first page.
pub(super) fn search_from_first(s: &mut AppState) {
    s.client.ext.t3k_selected_tone = None;
    s.client.ext.t3k_tone_stack.clear();
    s.tones_t3k_mode = T3kMode::Search;
    s.lib_ui.t3k_search_page = 1;
    fetch_list(s);
}

fn go_to(s: &mut AppState, page: i32) {
    if s.tones_t3k_mode == T3kMode::Search {
        s.lib_ui.t3k_search_page = page;
    } else {
        s.client.ext.t3k_page = page;
    }

    fetch_list(s);
}

/// Asks TONE3000 for what is on screen again.
pub(super) fn refresh(s: &mut AppState) {
    if s.tones_t3k_mode == T3kMode::Discover {
        s.proto.fetch_tone3000_discover(&mut s.client, true);
        return;
    }

    let shown = s.client.ext.t3k_request.clone();
    s.client.ext.t3k_query_cache.remove(&shown);
    fetch_list(s);
}

/// When what is on screen was fetched.
pub(super) fn fetched_at(s: &AppState) -> Option<Instant> {
    let ext = &s.client.ext;

    if s.tones_t3k_mode == T3kMode::Discover {
        ext.t3k_discover_fetched_at
    } else {
        ext.t3k_query_cache.get(&ext.t3k_request).map(|(at, _, _)| *at)
    }
}

fn button(s: &AppState, theme: &Theme, key: &str, label: &str, off: bool, act: fn(&mut AppState)) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(label),
        None,
        if s.is_phone() { 32.0 } else { 26.0 },
        11.0,
        off,
        act,
    )
}

/// Previous, the page shown, and Next.
pub(super) fn page_steps(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let page = ext.t3k_page.max(1);
    let pages = ext.t3k_total_pages.max(1);
    let open = s.tones_t3k_mode != T3kMode::Favorites || favourites_open(s);
    row()
        .gap(10.0)
        .center_y()
        .child(button(
            s,
            theme,
            "t3k/prev-p",
            tr("common.previous"),
            !open || ext.t3k_loading || page <= 1,
            |s| go_to(s, s.client.ext.t3k_page - 1),
        ))
        .child(
            text(page_text(page, pages))
                .key("t3k/page")
                .font(theme.ui_font(11.0, 400.0))
                .color(if ext.t3k_loading {
                    theme.text_muted()
                } else {
                    theme.text_secondary()
                }),
        )
        .child(button(
            s,
            theme,
            "t3k/next-p",
            tr("common.next"),
            !open || ext.t3k_loading || page >= pages,
            |s| go_to(s, s.client.ext.t3k_page + 1),
        ))
}

pub(super) fn build_footer(s: &AppState, theme: &Theme) -> El {
    let discover = s.tones_t3k_mode == T3kMode::Discover;
    row()
        .w_full()
        .px(16.0)
        .py(7.0)
        .gap(10.0)
        .center_y()
        .child(
            text(updated_text(fetched_at(s)))
                .key("t3k/age")
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted()),
        )
        .child(
            button(s, theme, "t3k/refresh", tr("common.refresh"), false, refresh)
                .help(tr("tone3000.fetchTheseResultsFromTone3000")),
        )
        .child(spacer())
        .children((!discover).then(|| page_steps(s, theme)))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_age_is_told_in_minutes_then_hours() {
        assert_eq!(updated_text(None), "");
        assert_eq!(age_text(Instant::now()), "just now");

        if let Some(at) = Instant::now().checked_sub(Duration::from_secs(5 * 60 + 2)) {
            assert_eq!(age_text(at), "5 min ago");
        }

        assert_eq!(page_text(2, 14), "Page 2 of 14");
    }
}
