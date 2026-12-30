//! The dialog's TONE3000 tab (`resourceBrowser/tone3000Tab.ts`): its modes, the search, and the
//! pages. The tones themselves are drawn by `picker_t3k_rows`.

use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use rune::{El, col, el, row, spacer, text, text_input};

use super::picker_t3k_rows;
use crate::app_state::{AppState, DropdownItem, ResourcePickerTab, RpT3kMode};
use crate::i18n::tr;
use crate::model::ResourcePickerState;
use crate::model_ext::Tone3000Tone;
use crate::theme::Theme;
use crate::ui::fit_row::fit_row;
use crate::ui::tones_t3k::{audio_search, favourites_open, page_text, updated_text};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, segmented, skinned_button};

/// What the TONE3000 page showed when the dialog opened; both draw from the same results.
#[derive(Clone, Debug)]
pub struct Kept {
    request: String,
    page: i32,
    pages: i32,
    error: String,
    tones: Vec<Tone3000Tone>,
}

pub(super) fn is_ir(rp: &ResourcePickerState) -> bool {
    rp.resource_type.eq_ignore_ascii_case("ir")
}

/// The gear the tab opens on: that of the slot, or of the library category it opened with.
fn first_category(is_ir: bool, hint: &str) -> &'static str {
    let hint = hint.to_lowercase();

    match (is_ir, hint.as_str()) {
        (true, "reverb") => "space",
        (true, _) => "cab",
        (_, h) if h.contains("pedal") => "pedal",
        (_, h) if h.contains("preamp") || h == "outboard" => "preamp",
        (_, "full-rig" | "full rig" | "amp-cab") => "full-rig",
        _ => "amp",
    }
}

/// Sets the tab up for the slot the dialog opened on.
pub(super) fn open(s: &mut AppState, rp: &ResourcePickerState) {
    let ir = is_ir(rp);

    let hint = match s.lib_ui.picker.filter.category.as_str() {
        "" | "all" => rp.category.clone(),
        category => category.to_string(),
    };

    s.rp_t3k_category = first_category(ir, &hint).to_string();
    s.rp_t3k_expanded_tone_id = None;
    s.rp_t3k_sig.clear();
    s.lib_ui.cab_remote = None;

    if ir && s.rp_t3k_mode == RpT3kMode::ByAudio {
        s.rp_t3k_mode = RpT3kMode::Browse;
    }

    let ext = &mut s.client.ext;

    if s.lib_ui.t3k_kept.is_none() {
        s.lib_ui.t3k_kept = Some(Kept {
            request: ext.t3k_request.clone(),
            page: ext.t3k_page,
            pages: ext.t3k_total_pages,
            error: ext.t3k_error.clone(),
            tones: std::mem::take(&mut ext.t3k_tones),
        });
    }

    ext.t3k_arch = if ir { "" } else { "2" }.to_string();
    ext.t3k_page = 1;
}

/// Gives the TONE3000 page its results back.
pub(super) fn closed(s: &mut AppState) {
    s.lib_ui.cab_remote = None;
    let Some(kept) = s.lib_ui.t3k_kept.take() else {
        return;
    };
    let ext = &mut s.client.ext;
    ext.t3k_request = kept.request;
    ext.t3k_page = kept.page;
    ext.t3k_total_pages = kept.pages;
    ext.t3k_error = kept.error;
    ext.t3k_tones = kept.tones;
    ext.t3k_loading = false;
    ext.t3k_arch.clear();
}

/// Asks for the list when what it is asked for changed. Called on every poll.
pub fn sync(s: &mut AppState) {
    if s.resource_picker.is_none()
        || s.resource_picker_tab != ResourcePickerTab::Tone3000
        || s.rp_t3k_mode == RpT3kMode::ByAudio
    {
        return;
    }

    let favourites = s.rp_t3k_mode == RpT3kMode::Favorites;

    if favourites && !favourites_open(s) {
        s.rp_t3k_sig.clear();
        return;
    }

    let ext = &s.client.ext;
    let (arch, page) = (&ext.t3k_arch, ext.t3k_page.max(1));
    let sig = if favourites {
        format!("favorites|{page}")
    } else {
        format!("search|{}|{}|{arch}|{page}", s.rp_t3k_category, s.rp_t3k_sort)
    };

    if sig == s.rp_t3k_sig {
        return;
    }

    s.rp_t3k_sig = sig;

    if favourites {
        s.proto.fetch_tone3000(&mut s.client, "favorites", "", "popular", "all");
    } else {
        let query = s.resource_search.text.trim().to_string();
        let (sort, category) = (s.rp_t3k_sort.clone(), s.rp_t3k_category.clone());
        s.proto
            .fetch_tone3000(&mut s.client, "search", &query, &sort, &category);
    }
}

/// Searches again from the first page.
fn search(s: &mut AppState) {
    s.client.ext.t3k_page = 1;
    s.rp_t3k_sig.clear();
}

fn set_mode(s: &mut AppState, mode: RpT3kMode) {
    if s.rp_t3k_mode != mode {
        s.rp_t3k_mode = mode;
        s.rp_t3k_expanded_tone_id = None;
        search(s);
    }
}

fn modes(s: &AppState, theme: &Theme, ir: bool) -> El {
    let shown: Vec<(RpT3kMode, &str)> = [
        (RpT3kMode::Browse, tr("common.browse")),
        (RpT3kMode::ByAudio, tr("common.byAudio")),
        (RpT3kMode::Favorites, tr("common.favourites")),
    ]
    .into_iter()
    .filter(|(mode, _)| {
        *mode != RpT3kMode::ByAudio || (!ir && audio_search::offered(s.rp_t3k_mode == RpT3kMode::ByAudio))
    })
    .collect();
    let labels: Vec<String> = shown.iter().map(|(_, label)| label.to_string()).collect();
    let active = shown.iter().position(|(mode, _)| *mode == s.rp_t3k_mode);
    let picks: Vec<RpT3kMode> = shown.iter().map(|(mode, _)| *mode).collect();
    segmented("rp-t3k/mode", theme, &labels, active, 30.0, move |s, i| {
        if let Some(mode) = picks.get(i) {
            set_mode(s, *mode);
        }
    })
    .label(tr("library.tone3000View"))
}

fn choice(
    s: &AppState,
    theme: &Theme,
    key: &str,
    tip: &str,
    options: Vec<(&'static str, &'static str)>,
    current: &str,
    set: fn(&mut AppState, &str),
) -> El {
    let at = options.iter().position(|(id, _)| *id == current).unwrap_or(0);
    let items = options
        .iter()
        .enumerate()
        .map(|(i, (_, label))| DropdownItem::new(*label, i == at))
        .collect();
    dropdown(key, s, theme, options[at].1, None, 30.0, items, move |s, i| {
        if let Some((id, _)) = options.get(i) {
            set(s, id);
            search(s);
        }
    })
    .help(tip)
}

fn toolbar(s: &AppState, theme: &Theme, ir: bool) -> El {
    if s.rp_t3k_mode != RpT3kMode::Browse {
        return row().w_full().child(modes(s, theme, ir));
    }

    fit_row(s, "rp/t3k-bar", || {
        let field = row()
            .w(0.0)
            .grow(1.0)
            .min_w(if s.is_short() { 90.0 } else { 140.0 })
            .h(30.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
            .child(
                text_input(&s.resource_search, theme.ui_font(12.0, 400.0))
                    .single_line()
                    .label(tr("common.search"))
                    .help(tr("common.search"))
                    .placeholder(
                        if ir {
                            tr("common.searchIrs")
                        } else {
                            tr("tone3000.searchAmpsAndPedals")
                        },
                        theme.modal_text_muted(),
                    )
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.resource_search)
                    .on_submit(|s: &mut AppState, _tx| search(s)),
            );
        let go = skinned_button(
            "rp-t3k/search-go",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.search")),
            None,
            30.0,
            11.5,
            false,
            search,
        );
        let gears = if ir {
            vec![
                ("cab", tr("common.cabIrs")),
                ("space", tr("common.roomReverbIrs")),
                ("ir", tr("library.allIrs")),
            ]
        } else {
            vec![
                ("amp", tr("common.amps")),
                ("pedal", tr("common.pedalsFx")),
                ("preamp", tr("common.preamps")),
                ("full-rig", tr("common.fullRigs")),
            ]
        };
        let sorts = vec![
            ("popular", tr("common.popular")),
            ("newest", tr("common.recent")),
            ("trending", tr("common.trending")),
        ];
        let architectures = vec![
            ("2", "A2"),
            ("1", "A1"),
            ("custom", tr("common.custom")),
            ("", tr("common.any")),
        ];
        row()
            .gap(6.0)
            .center_y()
            .child(modes(s, theme, ir))
            .child(field)
            // The keyboard has it; the filters need its room to stay on one line.
            .children((!s.is_short()).then_some(go))
            .child(choice(
                s,
                theme,
                "rp-t3k/cat",
                tr("common.gear"),
                gears,
                &s.rp_t3k_category,
                |s, id| {
                    s.rp_t3k_category = id.to_string();
                },
            ))
            .child(choice(
                s,
                theme,
                "rp-t3k/sort",
                tr("common.sort"),
                sorts,
                &s.rp_t3k_sort,
                |s, id| {
                    s.rp_t3k_sort = id.to_string();
                },
            ))
            .children((!ir).then(|| {
                choice(
                    s,
                    theme,
                    "rp-t3k/arch",
                    tr("common.architecture"),
                    architectures,
                    &s.client.ext.t3k_arch,
                    |s, id| s.client.ext.t3k_arch = id.to_string(),
                )
            }))
    })
}

fn pages(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let (page, total) = (ext.t3k_page.max(1), ext.t3k_total_pages.max(1));
    let fetched = ext.t3k_query_cache.get(&ext.t3k_request).map(|(at, _, _)| *at);
    let button = |key: &str, label: &str, off: bool, act: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(label),
            None,
            26.0,
            10.5,
            off || ext.t3k_loading,
            act,
        )
    };
    let nav = (!ext.t3k_tones.is_empty()).then(|| {
        row()
            .gap(8.0)
            .center_y()
            .child(button("rp-t3k/prev-pg", tr("common.prev"), page <= 1, |s| {
                s.client.ext.t3k_page = (s.client.ext.t3k_page - 1).max(1);
            }))
            .child(
                text(page_text(page, total))
                    .key("rp-t3k/page")
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.modal_text_secondary()),
            )
            .child(button("rp-t3k/next-pg", tr("common.next"), page >= total, |s| {
                s.client.ext.t3k_page = s.client.ext.t3k_page.max(1) + 1;
            }))
    });
    row()
        .w_full()
        .h(28.0)
        .gap(8.0)
        .center_y()
        .child(
            text(updated_text(fetched))
                .key("rp-t3k/age")
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
        .child(
            button("rp-t3k/refresh", tr("common.refresh"), false, |s| {
                let shown = s.client.ext.t3k_request.clone();
                s.client.ext.t3k_query_cache.remove(&shown);
                s.rp_t3k_sig.clear();
            })
            .help(tr("tone3000.fetchTheseResultsFromTone3000")),
        )
        .child(spacer())
        .children(nav)
}

pub(super) fn note(theme: &Theme, message: &str) -> El {
    el().w_full().py(28.0).px(12.0).center().child(
        text(message)
            .key("rp-t3k/note")
            .font(theme.ui_font(12.0, 400.0))
            .color(theme.modal_text_muted())
            .wrap(),
    )
}

fn sign_in(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .py(28.0)
        .items_center()
        .gap(12.0)
        .child(
            text(tr("library.signInWithYourTone3000"))
                .font(theme.ui_font(12.5, 400.0))
                .color(theme.modal_text_muted())
                .wrap(),
        )
        .child(skinned_button(
            "rp-t3k/fav-signin",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.signInWithTone3000")),
            None,
            30.0,
            11.5,
            false,
            |s| {
                s.proto.start_tone3000_oauth();
                s.client.set_toast(tr("tone3000.completeSignInInYour"));
            },
        ))
}

fn has_pages(s: &AppState) -> bool {
    match s.rp_t3k_mode {
        RpT3kMode::Browse => true,
        RpT3kMode::ByAudio => false,
        RpT3kMode::Favorites => favourites_open(s),
    }
}

/// The line under the list, for the picker's footer where it leaves the list too little height.
pub fn pages_in_footer(s: &AppState, theme: &Theme) -> Option<El> {
    (s.is_short() && has_pages(s)).then(|| pages(s, theme))
}

pub fn build(s: &AppState, theme: &Theme, rp: &ResourcePickerState) -> El {
    let ext = &s.client.ext;
    let audio = s.rp_t3k_mode == RpT3kMode::ByAudio;
    let blocked = s.rp_t3k_mode == RpT3kMode::Favorites && !favourites_open(s);
    let list = if audio {
        if ext.t3k_audio_loading || ext.t3k_audio_results.is_empty() {
            note(
                theme,
                audio_search::empty_text(s, tr("tone3000.chooseAnAudioFileAbove")),
            )
        } else {
            picker_t3k_rows::build_matches(s, theme, rp)
        }
    } else if blocked {
        sign_in(s, theme)
    } else if ext.t3k_loading {
        note(theme, tr("common.loading2"))
    } else if !ext.t3k_error.is_empty() {
        note(theme, &ext.t3k_error)
    } else if ext.t3k_tones.is_empty() {
        note(
            theme,
            if s.rp_t3k_mode == RpT3kMode::Favorites {
                tr("tone3000.noFavouriteTonesFoundFavourite")
            } else {
                tr("tone3000.noTonesFoundTryA")
            },
        )
    } else {
        picker_t3k_rows::build_tones(s, theme, rp)
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(14.0)
        .py(s.dialog_pad(14.0))
        .gap(if s.is_short() { 6.0 } else { 10.0 })
        .child(toolbar(s, theme, is_ir(rp)))
        .child(
            col()
                .key("rp/t3k-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(10.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .children(audio.then(|| audio_search::build_audio_panel(s, theme)))
                .child(list),
        )
        .children((has_pages(s) && !s.is_short()).then(|| pages(s, theme)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gear_follows_the_slot() {
        assert_eq!(first_category(false, "Full-Rig"), "full-rig");
        assert_eq!(first_category(false, "pedal"), "pedal");
        assert_eq!(first_category(false, ""), "amp");
        assert_eq!(first_category(true, "reverb"), "space");
        assert_eq!(first_category(true, ""), "cab");
    }
}
