use super::local_folders::*;
use super::*;

pub(super) fn build_your_presets_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_local_search.text.to_lowercase();
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let local_filter = s.effective_preset_filter(s.tones_local_filter);

    // Resolve deleted/missing folder IDs back to All Presets (matching localPresets.ts::resolveFolderId)
    let folder = match s.tones_local_folder.as_str() {
        "" | "__recents__" | "__favorites__" => s.tones_local_folder.as_str(),
        fid if find_folder_recursive(&s.client.ext.preset_folders, fid).is_some() => fid,
        _ => "",
    };

    let passes_source = |p: &crate::model::PresetSummary| -> bool {
        if !s.client.preset_passes_source(p)
            && !(local_filter == PresetFilter::Favorites && (factory_on || p.source != "factory"))
        {
            return false;
        }

        match local_filter {
            PresetFilter::All => true,
            PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
            PresetFilter::Factory => p.source == "factory",
            PresetFilter::User => p.source != "factory",
        }
    };

    let source_presets: Vec<(usize, &crate::model::PresetSummary)> = s
        .client
        .preset_list
        .iter()
        .enumerate()
        .filter(|(_, p)| passes_source(p))
        .collect();
    let source_ids: std::collections::HashSet<&str> = source_presets.iter().map(|(_, p)| p.id.as_str()).collect();
    let recents_rank: std::collections::HashMap<&str, usize> = s
        .client
        .ext
        .preset_recents
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let recents_count = source_presets
        .iter()
        .filter(|(_, p)| recents_rank.contains_key(p.id.as_str()))
        .count();
    let favorites_count = source_presets
        .iter()
        .filter(|(_, p)| s.client.favorite_preset_ids.contains(&p.id))
        .count();

    // Single-pass recursive folder count computation (replaces O(Folders * Presets) scans).
    fn compute_folder_counts<'a>(
        folders: &'a [crate::model_ext::PresetFolder],
        source_ids: &std::collections::HashSet<&str>,
        out: &mut std::collections::HashMap<&'a str, usize>,
    ) -> std::collections::HashSet<&'a str> {
        let mut combined = std::collections::HashSet::new();

        for f in folders {
            let mut sub = compute_folder_counts(&f.children, source_ids, out);

            for pid in &f.preset_ids {
                if source_ids.contains(pid.as_str()) {
                    sub.insert(pid.as_str());
                }
            }

            out.insert(f.id.as_str(), sub.len());
            combined.extend(sub);
        }

        combined
    }

    let mut folder_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let _ = compute_folder_counts(&s.client.ext.preset_folders, &source_ids, &mut folder_counts);

    let count_in_folder = |fid: &str| -> usize {
        if fid == "__recents__" {
            recents_count
        } else if fid == "__favorites__" {
            favorites_count
        } else if fid.is_empty() {
            source_presets.len()
        } else {
            folder_counts.get(fid).copied().unwrap_or(0)
        }
    };

    let folder_set: Option<std::collections::HashSet<&str>> = if folder == "__recents__" {
        Some(s.client.ext.preset_recents.iter().map(|x| x.as_str()).collect())
    } else if folder == "__favorites__" {
        Some(s.client.favorite_preset_ids.iter().map(|x| x.as_str()).collect())
    } else if !folder.is_empty() {
        find_folder_recursive(&s.client.ext.preset_folders, folder).map(|f| {
            let mut set = std::collections::HashSet::new();
            collect_folder_preset_ids(f, &mut set);
            set
        })
    } else {
        None
    };

    let in_folder: Vec<(usize, &crate::model::PresetSummary)> = source_presets
        .iter()
        .copied()
        .filter(|(_, p)| folder_set.as_ref().is_none_or(|set| set.contains(p.id.as_str())))
        .collect();
    let in_folder_count = in_folder.len();

    // Collect tags present in the current folder (matching localPresets.ts::collectPresetTags)
    let mut folder_tags: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for (_, p) in &in_folder {
        for tg in &p.tags {
            let trimmed = tg.trim();

            if !trimmed.is_empty() {
                folder_tags.insert(trimmed.to_string());
            }
        }
    }

    let folder_tags_vec: Vec<String> = folder_tags.into_iter().collect();
    let effective_tag = if !s.tones_local_tag_filter.is_empty()
        && folder_tags_vec
            .iter()
            .any(|t| t.eq_ignore_ascii_case(&s.tones_local_tag_filter))
    {
        s.tones_local_tag_filter.clone()
    } else {
        String::new()
    };
    let tag_filter_lower = effective_tag.to_lowercase();

    let mut filtered: Vec<(usize, &crate::model::PresetSummary)> = in_folder
        .into_iter()
        .filter(|(_, p)| {
            tag_filter_lower.is_empty() || p.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter_lower))
        })
        .filter(|(_, p)| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();

    if folder == "__recents__" {
        filtered.sort_by_key(|(_, p)| recents_rank.get(p.id.as_str()).copied().unwrap_or(usize::MAX));
    } else if s.tones_local_sort_rating {
        filtered.sort_by(|(_, a), (_, b)| {
            let ra = s.client.ext.preset_ratings.get(&a.id).copied().unwrap_or(0);
            let rb = s.client.ext.preset_ratings.get(&b.id).copied().unwrap_or(0);
            rb.cmp(&ra).then_with(|| compare_names(&a.name, &b.name))
        });
    } else {
        filtered.sort_by(|(_, a), (_, b)| compare_names(&a.name, &b.name));
    }

    let (narrow, folder_rail) = build_local_folder_rail(s, theme, folder, &count_in_folder);
    let mut filters: Vec<(String, PresetFilter)> = vec![
        (tr("common.all").into(), PresetFilter::All),
        (tr("common.user").into(), PresetFilter::User),
    ];

    if factory_on {
        filters.push((tr("common.factory").into(), PresetFilter::Factory));
    }

    let filter_labels: Vec<String> = filters.iter().map(|(l, _)| l.clone()).collect();
    let filter_vals: Vec<PresetFilter> = filters.iter().map(|(_, f)| *f).collect();
    let filter_seg = segmented(
        "tl/f",
        theme,
        &filter_labels,
        filter_vals.iter().position(|f| *f == local_filter),
        30.0,
        move |s, i| {
            s.tones_local_filter = s.choose_preset_filter(filter_vals[i]);
            s.tones_presets_page = 0;
        },
    );

    let tag_dd = if !folder_tags_vec.is_empty() {
        let tag_cur = folder_tags_vec
            .iter()
            .position(|t| t.eq_ignore_ascii_case(&effective_tag));
        let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
        tag_items.extend(
            folder_tags_vec
                .iter()
                .enumerate()
                .map(|(i, t)| DropdownItem::new(t.clone(), tag_cur == Some(i))),
        );
        let tags_pick = folder_tags_vec.clone();
        dropdown(
            "tl/tag-dd",
            s,
            theme,
            tag_cur
                .map(|i| folder_tags_vec[i].as_str())
                .unwrap_or(tr("common.allTags")),
            Some(124.0),
            30.0,
            tag_items,
            move |s, i| {
                s.tones_local_tag_filter = if i == 0 {
                    String::new()
                } else {
                    tags_pick[i - 1].clone()
                };
                s.tones_presets_page = 0;
            },
        )
    } else {
        el()
    };

    let sort_dd = dropdown(
        "tl/sort",
        s,
        theme,
        if s.tones_local_sort_rating {
            tr("common.topRated")
        } else {
            tr("common.nameAZ2")
        },
        Some(128.0),
        30.0,
        vec![
            DropdownItem::new(tr("common.nameAZ2"), !s.tones_local_sort_rating),
            DropdownItem::new(tr("common.topRated"), s.tones_local_sort_rating),
        ],
        |s, i| s.tones_local_sort_rating = i == 1,
    );

    let count_summary = if filtered.len() != in_folder_count {
        tr_args(
            "tones.ofPresets",
            &[("count", &filtered.len()), ("inFolderCount", &in_folder_count)],
        )
    } else {
        tr_args("mixer.presets", &[("count", &filtered.len())])
    };

    // Single inline toolbar matching WebView tones-local-presets.html (Setlist toggle on right)
    let toolbar = fit_row(s, "tl/toolbar", || {
        row()
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(140.0)
                    .max_w(250.0)
                    .h(30.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(icon_el(&s.assets, "ui-search", 12.0, theme.text_muted()))
                    .child(
                        text_input(&s.tones_local_search, theme.ui_font(12.0, 400.0))
                            .single_line()
                            .label(tr("presets.searchYourPresets"))
                            .placeholder(tr("common.searchPresets"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| {
                                s.tones_presets_page = 0;
                                &mut s.tones_local_search
                            }),
                    ),
            )
            .child(filter_seg)
            .child(tag_dd)
            .child(sort_dd)
            .child(spacer())
            .child(
                text(count_summary)
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_secondary()),
            )
            .child(
                skinned_button(
                    "tl/sl-toggle",
                    theme,
                    &s.assets,
                    if s.tones_local_setlist_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-pads"),
                    Some(tr("common.setlist")),
                    None,
                    30.0,
                    11.0,
                    false,
                    |s| {
                        s.tones_local_setlist_open = !s.tones_local_setlist_open;
                        s.proto.set_app_setting(
                            &mut s.client,
                            app_config::TONES_LOCAL_SETLIST_PANEL,
                            json!(s.tones_local_setlist_open),
                        );
                    },
                )
                .help(tr("tones.showTheSetlistBuilder")),
            )
    });

    const PRESET_PAGE_SIZE: usize = 48;
    let total_preset_pages = filtered.len().div_ceil(PRESET_PAGE_SIZE);
    let cur_preset_page = if total_preset_pages == 0 {
        0
    } else {
        s.tones_presets_page.min(total_preset_pages - 1)
    };
    let page_start = cur_preset_page * PRESET_PAGE_SIZE;

    // Cards keep Nano Q's least width, so their buttons fit: a small iPad gets fewer columns.
    let wide = s.is_wide();
    let setlist_shown = s.tones_local_setlist_open && s.viewport[0] >= 900.0;
    let beside = if wide || s.is_portrait_stack() { 0.0 } else { 61.0 }
        + if narrow { 0.0 } else { 221.0 }
        + 28.0
        + if setlist_shown { 311.0 } else { 0.0 };
    let fitting = ((s.viewport[0] - beside + 10.0) / (if wide { 230.0 } else { 190.0 } + 10.0)) as usize;
    let cols = fitting.clamp(
        1,
        if s.tones_local_setlist_open && s.viewport[0] < 1300.0 {
            2
        } else {
            3
        },
    );
    // Only the rows in view are built at first, then half a screen either side of them: with every
    // card built, even 21 presets doubled the work of opening Tones.
    let (ahead, edge) = if s.preset_rows_ahead { (0.5, 0.25) } else { (0.06, 0.02) };
    let shown: std::rc::Rc<[usize]> = filtered
        .iter()
        .skip(page_start)
        .take(PRESET_PAGE_SIZE)
        .map(|(idx, _)| *idx)
        .collect();
    let mut grid = col().w_full().gap(10.0);

    if !shown.is_empty() {
        let theme = *theme;
        grid = grid.child(
            col()
                .key("tl/rows")
                .w_full()
                .gap(10.0)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    shown.len().div_ceil(cols),
                    136.0,
                    |_: &AppState, i| format!("tl/row/{i}").into(),
                    move |s: &AppState, i| {
                        let mut r = row().w_full().gap(10.0);

                        for n in i * cols..(i + 1) * cols {
                            r = r.child(match shown.get(n).and_then(|&at| s.client.preset_list.get(at)) {
                                Some(p) => preset_card(s, &theme, p),
                                None => el().grow(1.0).min_w(0.0),
                            });
                        }

                        r
                    },
                )
                .virtual_overscan(ahead, edge),
        );
    }

    if total_preset_pages > 1 {
        grid = grid.child(
            row()
                .w_full()
                .pt(8.0)
                .justify_center()
                .center_y()
                .gap(10.0)
                .child(skinned_button(
                    "tl/prev-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-prev"),
                    Some(tr("common.prev")),
                    None,
                    24.0,
                    10.0,
                    cur_preset_page == 0,
                    |s| {
                        s.tones_presets_page = s.tones_presets_page.saturating_sub(1);
                    },
                ))
                .child(
                    text(tr_args(
                        "tones.pagePresets",
                        &[
                            ("curPresetPage", &(cur_preset_page + 1)),
                            ("totalPresetPages", &total_preset_pages),
                            ("count", &filtered.len()),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "tl/next-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-next"),
                    Some(tr("common.next")),
                    None,
                    24.0,
                    10.0,
                    cur_preset_page + 1 >= total_preset_pages,
                    |s| {
                        s.tones_presets_page += 1;
                    },
                )),
        );
    }

    if filtered.is_empty() {
        let empty_msg = if in_folder_count > 0 {
            tr("common.noPresetsMatchThisSearch")
        } else if folder == "__favorites__" {
            tr("common.noFavouritesYetUseThe")
        } else if folder == "__recents__" {
            tr("common.presetsYouLoadWillShow")
        } else if !folder.is_empty() {
            tr("common.thisFolderIsEmpty")
        } else {
            tr("common.noPresetsOnThisMachine")
        };
        grid = grid.child(
            col()
                .w_full()
                .py(36.0)
                .items_center()
                .gap(10.0)
                .child(
                    text(empty_msg)
                        .font(theme.ui_font(12.5, 500.0))
                        .color(theme.text_muted()),
                )
                .child(
                    if folder.is_empty() && in_folder_count == 0 && s.client.ext.feature_enabled("toneSharing") {
                        skinned_button(
                            "tl/browse-com",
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
                                s.tones_tab = TonesTab::Community;

                                if s.client.ext.community_items.is_empty() {
                                    s.proto.fetch_community(&mut s.client, "items", "");
                                }
                            },
                        )
                    } else {
                        el()
                    },
                ),
        );
    }

    let center_col = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(toolbar)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(grid),
        );

    let mut root_row = row()
        .w_full()
        .grow(1.0)
        .min_h(110.0)
        .clip_rounded(0.0)
        .child(with_menu(theme, narrow, folder_rail, center_col).h_full());

    if s.tones_local_setlist_open && s.viewport[0] >= 900.0 {
        root_row = root_row.child(el().w(1.0).h_full().fill(theme.border())).child(
            col()
                .w(310.0)
                .h_full()
                .min_h(0.0)
                .clip_rounded(0.0)
                .padding(12.0)
                .fill(theme.surface())
                .child(setlist::build_setlist_bank_view(s, theme, true)),
        );
    } else if s.tones_local_setlist_open {
        let sl_h = (s.viewport[1] * 0.40).clamp(120.0, 220.0);
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(root_row)
            .child(el().w_full().h(1.0).fill(theme.border()))
            .child(
                col()
                    .w_full()
                    .h(sl_h)
                    .min_h(0.0)
                    .clip_rounded(0.0)
                    .padding(8.0)
                    .gap(4.0)
                    .fill(theme.surface())
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr("common.setlist"))
                                    .font(theme.ui_font(11.0, 700.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(spacer())
                            .child(skinned_button(
                                "tl/sl-close",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                Some("ui-close"),
                                None,
                                Some(24.0),
                                24.0,
                                11.0,
                                false,
                                |s| {
                                    s.tones_local_setlist_open = false;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::TONES_LOCAL_SETLIST_PANEL,
                                        json!(false),
                                    );
                                },
                            )),
                    )
                    .child(
                        col()
                            .key("tl/sl-scroll")
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .scroll(ScrollSpec::default())
                            .child(setlist::build_setlist_bank_view(s, theme, true)),
                    ),
            );
    }

    root_row
}

// ── Tab 2: TONE3000 Browser (`tones_t3k.rs`) ───────────────────────────────────

// ── Tab 3: Library — Models & IRs (`tones-models.html`) ────────────────────────
