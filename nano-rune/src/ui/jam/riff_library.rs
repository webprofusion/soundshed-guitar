use super::*;
use crate::ui::library::chrome::Menu;
use crate::ui::page_bar::{BAR_H, Panel, more_menu, panel_button, panel_check, panel_choices};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::tag_filter::{self, TagList};

use crate::app_state::RiffFilter;

pub(super) fn riff_matches_filter(
    r: &crate::model_ext::RiffItem,
    filter: RiffFilter,
    sel_tags: &[String],
    query_lower: &str,
) -> bool {
    let matches_flag = match filter {
        RiffFilter::Favorites => r.favorite,
        RiffFilter::Unused => !r.used,
        RiffFilter::All => true,
    };

    if !matches_flag {
        return false;
    }

    let matches_tags = sel_tags.iter().all(|sel| {
        r.tags.iter().any(|t| t.eq_ignore_ascii_case(sel)) || r.categories.iter().any(|c| c.eq_ignore_ascii_case(sel))
    });

    if !matches_tags {
        return false;
    }

    query_lower.is_empty()
        || r.title.to_lowercase().contains(query_lower)
        || r.notes.to_lowercase().contains(query_lower)
        || r.tags.iter().any(|t| t.to_lowercase().contains(query_lower))
        || r.categories.iter().any(|c| c.to_lowercase().contains(query_lower))
        || r.preferred_take()
            .is_some_and(|t| t.preset_name.to_lowercase().contains(query_lower))
}

fn toggle_riff_preset(s: &mut AppState) {
    let next = !s.client.ext.riffs.use_preset_on_playback;
    s.client.ext.riffs.use_preset_on_playback = next;
    s.proto.set_app_setting(
        &mut s.client,
        app_config::RIFF_LIBRARY_USE_PRESET_ON_PLAYBACK,
        json!(next),
    );
}

fn browse_import(s: &mut AppState) {
    s.proto.send(
        "browseRiffImportFile",
        json!({ "tempoBpm": s.client.ext.metronome.bpm, "timeSigNum": 4, "timeSigDen": 4 }),
    );
}

fn more_items(_: &AppState) -> Menu {
    let mut m = Menu::default();
    m.item(tr("common.import2"), browse_import);
    m.item(tr("common.refresh"), |s| s.proto.get_riff_library());
    m
}

const FILTERS: [RiffFilter; 3] = [RiffFilter::All, RiffFilter::Favorites, RiffFilter::Unused];

/// The filters as a phone has them, in one panel.
pub(crate) fn riff_filter_panel(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(panel_choices(
            s,
            theme,
            "riff/show",
            tr("jam.show"),
            &[tr("common.all"), tr("common.favourites"), tr("common.unused")],
            FILTERS.iter().position(|f| *f == s.jam_riff_filter),
            |s, i| s.jam_riff_filter = FILTERS[i],
        ))
        .child(row().child(tag_filter::button(s, theme, TagList::Riffs)))
        .child(
            panel_check(
                s,
                theme,
                "riff/use-preset",
                tr("jam.useRiffPreset"),
                s.client.ext.riffs.use_preset_on_playback,
                toggle_riff_preset,
            )
            .help(tr("jam.playRiffsBackThroughThe")),
        )
}

/// The riffs under one bar: the filters, importing and refreshing open from it.
fn on_a_phone(s: &AppState, theme: &Theme, list: El) -> El {
    let set = s.jam_riff_selected_tags.len() + usize::from(s.jam_riff_filter != RiffFilter::All);
    let new_riff = skinned_button(
        "riff/new",
        theme,
        &s.assets,
        ButtonLook::Primary,
        None,
        Some(tr("common.newRiff")),
        None,
        BAR_H,
        11.5,
        false,
        AppState::open_new_riff,
    )
    .help(tr("jam.recordANewRiff"));
    let filter = tr("common.filter");
    let bar = phone::jam_bar(s, theme, JamSection::RiffLibrary)
        .find([
            search_field(s, theme, BAR_H).min_w(90.0),
            panel_button(s, theme, Panel::RiffFilters, filter, set, filter),
        ])
        .tail([
            new_riff,
            more_menu(s, theme, "riff/more", tr("common.options"), more_items),
        ])
        .build(s, theme);
    col().w_full().h_full().min_h(0.0).child(bar).child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(10.0)
            .py(8.0)
            .key("riffs/scroll")
            .scroll_with_bar(theme)
            .child(list),
    )
}

fn search_field(s: &AppState, theme: &Theme, height: f32) -> El {
    row()
        .w(0.0)
        .grow(1.0)
        .h(height)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            text_input(&s.jam_riff_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("jam.searchRiffs"))
                .help(tr("jam.searchRiffs"))
                .placeholder(tr("jam.searchRiffsTagsNotes"), theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.jam_riff_search),
        )
}

pub(super) fn build_riff_library_section(s: &AppState, theme: &Theme) -> El {
    let q = s.jam_riff_search.text.trim().to_lowercase();
    let sel_tags: Vec<String> = {
        let mut v: Vec<String> = s.jam_riff_selected_tags.iter().cloned().collect();
        v.sort_by_key(|a| a.to_lowercase());
        v
    };
    let filtered: Vec<_> = s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .filter(|r| riff_matches_filter(r, s.jam_riff_filter, &sel_tags, &q))
        .collect();

    let fbtn = |filter: RiffFilter, lbl: &'static str| {
        let on = s.jam_riff_filter == filter;
        text(lbl)
            .font(theme.ui_font(11.0, 600.0))
            .color(if on { theme.accent() } else { theme.text_secondary() })
            .align_y(Align::Center)
            .key(format!("riff/f/{}", filter.as_usize()))
            .role("button")
            .focusable(true)
            .h(30.0)
            .px(11.0)
            .radius(15.0)
            .fill(if on {
                set_alpha(theme.accent(), 0.16)
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if on {
                    set_alpha(theme.accent(), 0.55)
                } else {
                    theme.border()
                },
            )
            .hover_fill(if on {
                set_alpha(theme.accent(), 0.22)
            } else {
                theme.card()
            })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.jam_riff_filter = filter)
    };

    let use_riff_preset = s.client.ext.riffs.use_preset_on_playback;
    let mut list = col().w_full().gap(8.0);

    for r in &filtered {
        list = list.child(riff_row::riff_row(s, theme, r));
    }

    if filtered.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(22.0)
                .gap(6.0)
                .center()
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(if s.client.ext.riffs.riffs.is_empty() {
                        tr("riffs.noRiffsYet")
                    } else {
                        tr("riffs.noMatchingRiffs")
                    })
                    .font(theme.ui_font(12.5, 700.0))
                    .color(theme.text()),
                )
                .child(
                    text(if s.client.ext.riffs.riffs.is_empty() {
                        tr("riffs.clickNewRiffToRecord")
                    } else {
                        tr("riffs.tryClearingYourSearchTags")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_secondary())
                    .max_w(s.viewport[0] - 80.0)
                    .wrap(),
                ),
        );
    }

    if s.is_phone() {
        return on_a_phone(s, theme, list);
    }

    let total_riffs = s.client.ext.riffs.riffs.len();
    let is_filtered = s.jam_riff_filter != RiffFilter::All || !q.is_empty() || !sel_tags.is_empty();
    let count_badge = if is_filtered {
        tr_args("common.of", &[("count", &filtered.len()), ("total", &total_riffs)])
    } else {
        tr_args("riffs.count", &[("count", &total_riffs)])
    };

    let inner = col()
        .w_full()
        .max_w(860.0)
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .child(fit_row(s, "riff/head", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("jam.riffLibrary"))
                        .font(theme.title_font(15.5))
                        .color(theme.text()),
                )
                .children((total_riffs > 0).then(|| {
                    el().px(7.0)
                        .py(2.0)
                        .radius(10.0)
                        .fill(set_alpha(theme.text(), 0.08))
                        .child(
                            text(count_badge.as_str())
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_muted()),
                        )
                }))
                .child(spacer())
                .child(
                    row()
                        .key("riff/new")
                        .role("button")
                        .focusable(true)
                        .h(30.0)
                        .px(12.0)
                        .gap(6.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.tab_bg())
                        .border(1.0, theme.border_medium())
                        .hover_fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.recordANewRiff"))
                        .on_press(AppState::open_new_riff)
                        .child(
                            text(tr("common.newRiff"))
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text()),
                        ),
                )
                .child(
                    skinned_button(
                        "riff/import",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("common.import2")),
                        None,
                        30.0,
                        11.5,
                        false,
                        browse_import,
                    )
                    .help(tr("jam.importAWavAiffOr")),
                )
                .child(
                    skinned_button(
                        "riff/refresh",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-refresh"),
                        None,
                        Some(30.0),
                        30.0,
                        12.0,
                        false,
                        |s| {
                            s.proto.get_riff_library();
                        },
                    )
                    .help(tr("common.refresh")),
                )
        }))
        .child({
            let tb = col().w_full().gap(6.0).child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .flex_wrap()
                    .child(search_field(s, theme, 28.0).min_w(150.0).max_w(400.0))
                    .child(tag_filter::button(s, theme, TagList::Riffs))
                    .child(fbtn(RiffFilter::All, tr("common.all")))
                    .child(fbtn(RiffFilter::Favorites, tr("common.favourites")))
                    .child(fbtn(RiffFilter::Unused, tr("common.unused")))
                    .child(
                        row()
                            .key("riff/use-p")
                            .role("checkbox")
                            .focusable(true)
                            .h(26.0)
                            .px(8.0)
                            .gap(6.0)
                            .center_y()
                            .radius(6.0)
                            .border(1.0, theme.border())
                            .cursor(Cursor::Pointer)
                            .help(tr("jam.playRiffsBackThroughThe"))
                            .on_press(toggle_riff_preset)
                            .child(
                                el().size(14.0, 14.0)
                                    .radius(3.0)
                                    .center()
                                    .fill(if use_riff_preset { theme.accent() } else { theme.input() })
                                    .border(
                                        1.5,
                                        if use_riff_preset {
                                            theme.accent()
                                        } else {
                                            set_alpha(theme.text(), 0.55)
                                        },
                                    )
                                    .child(if use_riff_preset {
                                        icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                                    } else {
                                        el()
                                    }),
                            )
                            .child(
                                text(tr("jam.useRiffPreset"))
                                    .font(theme.ui_font(10.5, 500.0))
                                    .color(theme.text_secondary()),
                            ),
                    ),
            );

            let on = tag_filter::chips(s, theme, TagList::Riffs);

            if on.is_empty() {
                tb
            } else {
                tb.child(row().w_full().gap(6.0).center_y().flex_wrap().children(on))
            }
        })
        .child(
            text(tr("jam.tipStarFavouriteARiff"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pr(SCROLL_BAR_W)
                .key("riffs/scroll")
                .scroll_with_bar(theme)
                .child(list),
        );
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .items_center()
        .child(inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_riff() -> crate::model_ext::RiffItem {
        crate::model_ext::RiffItem {
            id: "r1".into(),
            take_id: "t1".into(),
            preferred_take_id: String::new(),
            takes: Vec::new(),
            title: "Drop C Chug".into(),
            favorite: true,
            used: false,
            song_title: String::new(),
            notes: "Palm muted".into(),
            categories: vec!["Chorus".into(), "Rock".into()],
            tags: vec!["metal".into(), "drop-c".into()],
            tempo_bpm: 136.0,
            time_sig_num: 4,
            time_sig_den: 4,
            preset_id: String::new(),
            duration_sec: 12.0,
            waveform_peaks: Vec::new(),
        }
    }

    #[test]
    fn riff_filter_matches_multi_select_tags_and_categories() {
        let r = sample_riff();
        assert!(riff_matches_filter(
            &r,
            RiffFilter::All,
            &["CHORUS".into(), "metal".into()],
            ""
        ));
        assert!(!riff_matches_filter(
            &r,
            RiffFilter::All,
            &["Chorus".into(), "jazz".into()],
            ""
        ));
        assert!(riff_matches_filter(&r, RiffFilter::Favorites, &[], "rock"));
        assert!(riff_matches_filter(&r, RiffFilter::Unused, &[], "palm"));
    }

    #[test]
    fn the_search_finds_a_riff_by_its_preferred_takes_preset() {
        let take = |id: &str, preset: &str| crate::model_ext::RiffTake {
            id: id.into(),
            preset_name: preset.into(),
            ..Default::default()
        };
        let mut r = sample_riff();
        r.takes = vec![take("t1", "Clean Verb"), take("t2", "Brown Crunch")];
        r.preferred_take_id = "t2".into();
        assert!(riff_matches_filter(&r, RiffFilter::All, &[], "brown"));
        assert!(!riff_matches_filter(&r, RiffFilter::All, &[], "clean verb"));
    }
}
