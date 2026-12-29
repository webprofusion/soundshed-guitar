use super::cards::build_result_card;
use super::*;
use crate::name_order::compare_names;
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::side_menu::{tab_strip, with_menu};

/// The categories, as `tone3000ResultCards.ts` orders them.
pub(super) fn categories() -> [(&'static str, &'static str); 6] {
    [
        ("pedal", tr("common.pedalsFx")),
        ("outboard", tr("common.preamps")),
        ("amp", tr("common.amps")),
        ("full-rig", tr("common.fullRigs")),
        ("cab-ir", tr("common.cabIrs")),
        ("room-ir", tr("common.roomReverbIrs")),
    ]
}

/// The category a tone's gear is listed under.
pub(super) fn category_of_gear(gear: &str) -> Option<&'static str> {
    match gear {
        "pedal" => Some("pedal"),
        "outboard" => Some("outboard"),
        "amp" => Some("amp"),
        "amp-cab" | "full-rig" => Some("full-rig"),
        "cab" => Some("cab-ir"),
        "space" => Some("room-ir"),
        _ => None,
    }
}

fn category_tabs(s: &AppState, theme: &Theme, above: bool) -> Vec<El> {
    categories()
        .into_iter()
        .map(|(id, name)| {
            let active = s.tones_t3k_category == id;
            let tab = row()
                .key(format!("t3k/cat/{id}"))
                .role("button")
                .focusable(true)
                .h(29.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { theme.card() })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.6)
                    } else {
                        theme.border()
                    },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.tones_t3k_category = id.to_string();
                    search_from_first(s);
                })
                .child(
                    text(name.to_uppercase())
                        .font(theme.ui_font(10.0, 600.0).tracking(0.6))
                        .color(if active { theme.text() } else { theme.text_secondary() }),
                );

            if above { tab } else { tab.w_full() }
        })
        .collect()
}

fn note(theme: &Theme, message: &str) -> El {
    el().w_full().py(32.0).center().child(
        text(message)
            .font(theme.ui_font(12.0, 400.0))
            .color(theme.text_secondary()),
    )
}

fn sign_in_button(s: &AppState, theme: &Theme, key: &str) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Primary,
        None,
        Some(tr("common.signInWithTone3000")),
        None,
        32.0,
        11.5,
        false,
        |s| {
            s.proto.start_tone3000_oauth();
            s.client.set_toast(tr("tone3000.completeSignInInYour"));
        },
    )
}

/// Favourites with nobody signed in.
fn sign_in_prompt(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .py(32.0)
        .items_center()
        .gap(12.0)
        .child(
            text(if s.client.ext.t3k_auth_expired {
                tr("tone3000.tone3000SessionExpiredSignIn")
            } else {
                tr("library.signInWithYourTone3000")
            })
            .font(theme.ui_font(12.5, 400.0))
            .color(theme.text_secondary()),
        )
        .child(sign_in_button(s, theme, "t3k/fav-signin"))
}

fn failed(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .py(32.0)
        .items_center()
        .gap(12.0)
        .child(
            text(tr_args(
                "tone3000.tone3000Notice",
                &[("error", &s.client.ext.t3k_error)],
            ))
            .key("t3k/error")
            .font(theme.ui_font(12.0, 500.0))
            .color(theme.warning()),
        )
        .child(skinned_button(
            "t3k/err-retry",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.retry")),
            None,
            30.0,
            11.0,
            false,
            fetch_list,
        ))
}

/// How many cards fit beside each other, none narrower than 220.
fn columns(width: f32) -> usize {
    ((width + 10.0) / 230.0).floor().max(1.0) as usize
}

/// Cards in rows of `columns`, the last one filled up with room.
pub(super) fn grid(cards: Vec<El>, columns: usize) -> El {
    let mut grid = col().w_full().gap(10.0);
    let mut cards = cards.into_iter().peekable();

    while cards.peek().is_some() {
        let line: Vec<El> = cards.by_ref().take(columns).collect();
        let short = columns - line.len();
        grid = grid.child(
            row()
                .w_full()
                .gap(10.0)
                .items_stretch()
                .children(line)
                .children((0..short).map(|_| el().grow(1.0).w(0.0).min_w(0.0))),
        );
    }

    grid
}

pub(super) fn card_columns(s: &AppState, beside: f32) -> usize {
    columns(s.viewport[0] - beside)
}

pub(super) fn build_search_view(s: &AppState, theme: &Theme, favourites: bool) -> El {
    // A creator's tones are listed whatever their gear.
    let menu_shown = !favourites && s.t3k_creator_filter.is_none();
    let above = !s.is_wide();
    let ext = &s.client.ext;
    let content = if favourites && !favourites_open(s) {
        sign_in_prompt(s, theme)
    } else if ext.t3k_loading {
        note(theme, tr("common.loading2"))
    } else if !ext.t3k_error.is_empty() {
        failed(s, theme)
    } else if ext.t3k_tones.is_empty() {
        note(
            theme,
            if favourites {
                tr("tone3000.noFavouriteTonesFoundFavourite")
            } else {
                tr("tone3000.noTonesFoundInThis")
            },
        )
    } else {
        let mut tones: Vec<&Tone3000Tone> = ext.t3k_tones.iter().collect();

        if !favourites && s.tones_t3k_sort == "name-az" {
            tones.sort_by(|a, b| compare_names(&a.title, &b.title));
        }

        let owned = T3kOwnedIndex::from_state(s);
        let cards = tones
            .into_iter()
            .map(|tone| build_result_card(s, theme, tone, &owned, None))
            .collect();
        grid(cards, card_columns(s, if menu_shown && !above { 208.0 } else { 40.0 }))
    };
    // A new list starts at its top.
    let page = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .key(format!("t3k/list/{}", ext.t3k_request))
        .scroll_with_bar(theme)
        .padding(if s.is_phone() { 10.0 } else { 14.0 })
        .gap(10.0)
        // Under the controls and over the pages' own footer, but for a phone, which has neither.
        .children(
            creator_chip(s, theme)
                .filter(|_| s.is_phone())
                .map(|chip| row().child(chip)),
        )
        .child(content)
        .children(
            (s.is_phone() && !ext.t3k_tones.is_empty())
                .then(|| row().w_full().justify_center().child(footer::page_steps(s, theme))),
        );

    if !menu_shown || s.is_phone() {
        return row().w_full().grow(1.0).min_h(0.0).child(page);
    }

    let tabs = category_tabs(s, theme, above);
    let menu = if above {
        col().w_full().px(10.0).py(6.0).fill(theme.surface()).child(tab_strip(
            "t3k/cats",
            format!("t3k/cat/{}", s.tones_t3k_category),
            tabs,
        ))
    } else {
        col()
            .w(168.0)
            .h_full()
            .padding(10.0)
            .gap(7.0)
            .fill(theme.surface())
            .children(tabs)
    };
    with_menu(theme, above, menu, page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gear_is_listed_under_its_category() {
        assert_eq!(category_of_gear("amp-cab"), Some("full-rig"));
        assert_eq!(category_of_gear("space"), Some("room-ir"));
        assert_eq!(category_of_gear("experimental"), None);

        for (id, _) in categories() {
            assert!(!id.is_empty() && id != "all");
        }
    }

    #[test]
    fn cards_are_never_narrower_than_the_smallest() {
        assert_eq!(columns(100.0), 1);
        assert_eq!(columns(450.0), 2);
        assert_eq!(columns(1072.0), 4);
    }
}
