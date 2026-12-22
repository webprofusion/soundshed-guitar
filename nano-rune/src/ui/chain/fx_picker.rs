use super::*;

#[derive(Clone)]
pub struct FxLibraryDrag {
    pub(crate) entry: FxPickerEntry,
}

/// Docked FX Library panel under the signal chain (A1-46): keeps the chain visible for drag-and-drop.
pub fn build_effect_picker_docked(s: &AppState, theme: &Theme) -> El {
    let Some(target) = s.effect_picker.clone() else {
        return el();
    };
    build_effect_picker_inner(s, theme, target, true)
}

/// FX Library Effect Picker modal overlay (used for edge insert / node replace or non-split narrow mode).
pub fn build_effect_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(target) = s.effect_picker.clone() else {
        return el();
    };
    let modal = build_effect_picker_inner(s, theme, target, false);
    el().key("fxp/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.effect_picker = None)
        .child(modal)
}

fn build_effect_picker_inner(s: &AppState, theme: &Theme, target: PickerTarget, docked: bool) -> El {
    let heading = if docked {
        tr_upper("common.fxLibrary")
    } else {
        match &target {
            PickerTarget::AppendEnd => tr("effects.fxLibraryAddEffect"),
            PickerTarget::InsertOnEdge(_) => tr("effects.fxLibraryInsertEffect"),
            PickerTarget::ReplaceNode(_) => tr("effects.fxLibraryReplaceEffect"),
        }
    };

    let query = s.picker_search.text.trim().to_lowercase();
    let entries = collect_fx_picker_entries(s);
    let visible_indices = filter_fx_picker_entries(s, &entries);

    // Current node identity when replacing an existing node (shows a "Current" badge)
    let replace_current: Option<(String, String, String)> = match &target {
        PickerTarget::ReplaceNode(nid) => s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(nid))
            .map(|n| {
                let bid = n.config.get("blendId").cloned().unwrap_or_default();
                let cid = n.config.get("customEffectId").cloned().unwrap_or_default();
                (n.node_type.to_lowercase(), bid, cid)
            }),
        _ => None,
    };

    // Count all entries (catalog + blends + custom WASM + composites) by aliased category
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let total_allowed = entries.len();

    for entry in &entries {
        *counts.entry(entry.category.clone()).or_default() += 1;
    }

    // Category sidebar
    let narrow = s.is_narrow();
    let mut cats: Vec<El> = Vec::new();
    let make_cat_row = |id: String, name: String, count: usize, dot_col: Color| {
        let active = s.picker_category == id;
        let id_click = id.clone();
        let name = text(name)
            .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
            .color(if active { theme.accent() } else { theme.modal_text() });
        let cat = row()
            .key(format!("fxp/cat/{id}"))
            .h(28.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.5)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.picker_category = id_click.clone())
            .child(el().size(7.0, 7.0).radius(3.5).fill(dot_col))
            .child(if narrow {
                name
            } else {
                name.truncate().grow(1.0).min_w(0.0)
            })
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.modal_text_muted()),
            );

        if narrow { cat } else { cat.w_full() }
    };

    // Count favourites and recents across ALL allowed FX items (catalog, blends, custom WASM, composites)
    let fav_count = entries
        .iter()
        .filter(|e| s.client.ext.fx_favorites.iter().any(|f| f == &e.item_key))
        .count();
    let rec_count = s
        .client
        .ext
        .fx_recents
        .iter()
        .filter(|rk| entries.iter().any(|e| e.item_key == **rk))
        .count();

    let make_mark_row =
        |id: &'static str, name: &'static str, icon_name: &'static str, count: usize, icon_col: Color| {
            let active = s.picker_category == id;
            let name = text(name)
                .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                .color(if active { theme.accent() } else { theme.modal_text() });
            let cat = row()
                .key(format!("fxp/cat/{id}"))
                .role("tab")
                .focusable(true)
                .h(28.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.picker_category = id.to_string())
                .child(icon_el(
                    &s.assets,
                    icon_name,
                    12.0,
                    if active { theme.accent() } else { icon_col },
                ))
                .child(if narrow {
                    name
                } else {
                    name.truncate().grow(1.0).min_w(0.0)
                })
                .child(
                    text(format!("{count}"))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.modal_text_muted()),
                );

            if narrow { cat } else { cat.w_full() }
        };

    cats.push(make_mark_row(
        "favorites",
        tr("common.favourites"),
        "ui-star-filled",
        fav_count,
        theme.warning(),
    ));
    cats.push(make_mark_row(
        "recent",
        tr("common.recent"),
        "ui-clock",
        rec_count,
        theme.modal_text_secondary(),
    ));
    let rule = el().fill(theme.modal_border());
    cats.push(if narrow {
        rule.w(1.0).h(16.0).mx(2.0)
    } else {
        rule.w_full().h(1.0).my(3.0)
    });
    cats.push(make_cat_row(
        "all".to_string(),
        tr("effects.allEffects").to_string(),
        total_allowed,
        theme.accent(),
    ));
    let mut emitted_cats: HashSet<String> = HashSet::new();

    for cat_id in &s.assets.presentation.category_order {
        if let Some(&cnt) = counts.get(cat_id)
            && cnt > 0
        {
            emitted_cats.insert(cat_id.clone());
            let cname = s
                .assets
                .presentation
                .categories
                .get(cat_id)
                .map(|c| tr_text(&c.name).to_string())
                .unwrap_or_else(|| cat_id.clone());
            let ccol = s.assets.presentation.category_colour(cat_id);
            cats.push(make_cat_row(cat_id.clone(), cname, cnt, ccol));
        }
    }

    for (cat_id, &cnt) in &counts {
        if cnt > 0 && !emitted_cats.contains(cat_id) {
            let cname = s
                .assets
                .presentation
                .categories
                .get(cat_id)
                .map(|c| tr_text(&c.name).to_string())
                .unwrap_or_else(|| cat_id.clone());
            let ccol = s.assets.presentation.category_colour(cat_id);
            cats.push(make_cat_row(cat_id.clone(), cname, cnt, ccol));
        }
    }

    // Effect cards grid (3 equal columns per row inside vertical scroll)
    let mut cards: Vec<El> = Vec::new();

    for idx in visible_indices {
        let entry = &entries[idx];
        let col_acc = entry.accent;
        let item_key_fav = entry.item_key.clone();
        let is_fav = s.client.ext.fx_favorites.iter().any(|f| f == &entry.item_key);
        let is_current = replace_current.as_ref().is_some_and(|(et, bid, cid)| {
            entry.effect_type.eq_ignore_ascii_case(et) && entry.blend_id == *bid && entry.custom_effect_id == *cid
        });
        let entry_click = entry.clone();
        let target_click = target.clone();

        let star_btn = el()
            .key(format!("fxp/star/{}", entry.key_id))
            .role("button")
            .focusable(true)
            .size(22.0, 22.0)
            .center()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.1))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.toggle_fx_favorite(&mut s.client, &item_key_fav);
            })
            .child(icon_el(
                &s.assets,
                if is_fav { "ui-star-filled" } else { "ui-star" },
                12.0,
                if is_fav {
                    theme.warning()
                } else {
                    set_alpha(theme.modal_text_muted(), 0.65)
                },
            ));

        let entry_drag = entry.clone();
        let mut card = row()
            .key(format!("fxp/card/{}", entry.key_id))
            .role("button")
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(54.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(if is_current {
                set_alpha(theme.accent(), 0.14)
            } else {
                theme.modal_bg_raised()
            })
            .border(
                1.0,
                if is_current {
                    theme.accent()
                } else {
                    theme.modal_border()
                },
            )
            .hover_border(col_acc)
            .cursor(Cursor::Pointer)
            .drag_payload(FxLibraryDrag { entry: entry_drag })
            .on_press(move |s: &mut AppState| {
                apply_fx_picker_entry(s, &target_click, &entry_click);
            })
            .child(
                el().size(32.0, 32.0)
                    .radius(16.0)
                    .center()
                    .fill(set_alpha(col_acc, 0.16))
                    .border(1.0, set_alpha(col_acc, 0.4))
                    .child(icon_el(&s.assets, &entry.icon_name, 16.0, col_acc)),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(entry.name.as_str())
                            .font(theme.ui_font(12.0, 600.0))
                            .color(theme.modal_text())
                            .truncate(),
                    )
                    .child(
                        text(entry.subtitle.as_str())
                            .font(theme.ui_font(9.0, 600.0).tracking(0.5))
                            .color(col_acc),
                    ),
            );

        if is_current {
            card = card.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.accent(), 0.22))
                    .child(
                        text(tr("common.current"))
                            .font(theme.ui_font(8.0, 700.0))
                            .color(theme.accent()),
                    ),
            );
        } else if let Some(badge) = entry.badge {
            card = card.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(col_acc, 0.16))
                    .child(text(badge).font(theme.ui_font(8.0, 700.0)).color(col_acc)),
            );
        }

        card = card.child(star_btn);
        cards.push(card);
    }

    let mut grid = col().w_full().gap(8.0);

    if cards.is_empty() {
        let empty_msg = if !query.is_empty() {
            tr("effects.noEffectsMatchYourSearch")
        } else if s.picker_category == "favorites" {
            tr("effects.starAnEffectToKeep")
        } else if s.picker_category == "recent" {
            tr("effects.effectsYouAddToThe")
        } else {
            tr("effects.noEffectsInThisCategory")
        };
        grid = grid.child(
            el().w_full().py(40.0).center().child(
                text(empty_msg)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    }

    let cols = if docked && s.viewport[0] >= 1120.0 {
        4
    } else if !narrow {
        3
    } else if s.viewport[0] >= 480.0 {
        2
    } else {
        1
    };
    let mut iter = cards.into_iter();

    loop {
        let mut r = row().w_full().gap(8.0);
        let mut count = 0;

        for _ in 0..cols {
            if let Some(c) = iter.next() {
                r = r.child(c);
                count += 1;
            }
        }

        if count == 0 {
            break;
        }

        for _ in count..cols {
            r = r.child(el().grow(1.0).min_w(0.0));
        }

        grid = grid.child(r);
    }

    let search_bar = row()
        .w(0.0)
        .grow(1.0)
        .max_w(240.0)
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
        .child(
            text_input(&s.picker_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("effects.searchEffects"))
                .placeholder(tr("common.searchEffects"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .on_edit(|s: &mut AppState| &mut s.picker_search)
                .on_submit(|s: &mut AppState, _tx| {
                    pick_first_effect_picker_item(s);
                }),
        );

    let panel_w = (s.viewport[0] - 80.0).clamp(560.0, 860.0);
    let panel_h = (s.viewport[1] - 110.0).clamp(360.0, 560.0);

    // Beside the title a phone leaves no room to read what is typed.
    let (head_search, own_search) = if narrow {
        (None, Some(row().w_full().child(search_bar.max_w(f32::INFINITY))))
    } else {
        (Some(search_bar), None)
    };
    let mut panel = col()
        .key(if docked { "fxp/docked" } else { "fxp/modal" })
        .padding(if docked { 12.0 } else { 16.0 })
        .gap(10.0);
    panel = if docked {
        panel.w_full().grow(1.0).min_h(0.0).fill(theme.surface())
    } else {
        panel
            .w(s.fit_w(panel_w))
            .h(s.fit_h(panel_h))
            .radius(12.0)
            .fill(theme.modal_bg())
            .border(1.0, theme.modal_border())
            .shadow(14.0, 36.0, argb(0x99000000))
            .on_press(|_: &mut AppState| {})
    };

    panel
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(text(heading).font(theme.title_font(13.5)).color(theme.modal_text()))
                        .children(docked.then(|| {
                            text(tr("app.dragAnEffectIntoThe"))
                                .font(theme.ui_font(10.5, 400.0))
                                .color(theme.modal_text_muted())
                        })),
                )
                .child(spacer())
                .children(head_search)
                .child(
                    skinned_button(
                        "fxp/close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(26.0),
                        26.0,
                        14.0,
                        false,
                        |s| s.effect_picker = None,
                    )
                    .help(tr("app.closeFxLibrary")),
                ),
        )
        .children(own_search)
        .child(if narrow {
            let strip = tab_strip("fxp/cats", format!("fxp/cat/{}", s.picker_category), cats);
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(strip)
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(grid),
                )
        } else {
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(
                    col()
                        .w(166.0)
                        .h_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(col().w(160.0).gap(3.0).children(cats)),
                )
                .child(el().w(1.0).h_full().fill(theme.modal_border()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(grid),
                )
        })
}
