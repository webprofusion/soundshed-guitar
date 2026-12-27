use super::*;
use crate::ui::dialog::close_button;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

#[derive(Clone)]
pub struct FxLibraryDrag {
    pub(crate) entry: FxPickerEntry,
}

/// The categories beside the cards, wide enough for the longest of them.
const RAIL_W: f32 = 186.0;
const CARD_GAP: f32 = 8.0;
const CARD_MIN_W: f32 = 240.0;

/// Where the FX library shows: under the chain, hanging from the + it adds at, or over the page.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Docked,
    Flyout,
    Modal,
}

/// Docked FX Library panel under the signal chain (A1-46): keeps the chain visible for drag-and-drop.
pub fn build_effect_picker_docked(s: &AppState, theme: &Theme) -> El {
    let Some(target) = live_target(s) else {
        return el();
    };
    build_effect_picker_inner(s, theme, target, Place::Docked)
}

/// The FX library over the page: a flyout at the + it adds at, or a dialog to replace an effect
/// where there is no room to dock it.
pub fn build_effect_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(target) = live_target(s) else {
        return el();
    };

    let anchor = match &target {
        PickerTarget::AppendEnd => Some("chain/fab-add".to_string()),
        PickerTarget::InsertOnEdge(edge) => Some(format!("{}/plus", edge_key(edge))),
        PickerTarget::ReplaceNode(_) => None,
    };

    let backdrop = el()
        .key("fxp/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.effect_picker = None);

    match anchor {
        Some(anchor) => {
            let flyout = build_effect_picker_inner(s, theme, target, Place::Flyout).anchored(
                anchor,
                Side::Bottom,
                Align::Start,
                5.0,
            );
            el().absolute(0.0, 0.0).w_full().h_full().child(backdrop).child(flyout)
        }
        None => backdrop
            .center()
            .fill(argb(0xB3000000))
            .child(build_effect_picker_inner(s, theme, target, Place::Modal)),
    }
}

/// What the library is open for. A node that has gone leaves a plain library (`syncReplaceChooser`).
fn live_target(s: &AppState) -> Option<PickerTarget> {
    let target = s.effect_picker.clone()?;
    let gone = |id: &str| {
        s.client
            .active_preset
            .as_ref()
            .is_none_or(|p| p.graph.find_node(id).is_none())
    };

    Some(match target {
        PickerTarget::ReplaceNode(id) if gone(&id) => PickerTarget::AppendEnd,
        other => other,
    })
}

fn build_effect_picker_inner(s: &AppState, theme: &Theme, target: PickerTarget, place: Place) -> El {
    let docked = place == Place::Docked;
    let flyout = place == Place::Flyout;

    let replaced = match &target {
        PickerTarget::ReplaceNode(id) => s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(id)),
        _ => None,
    };

    let (heading, hint) = match replaced {
        Some(node) => (
            tr_args("common.replace", &[("name", &s.client.node_display_name(node))]).to_uppercase(),
            Some(tr("app.clickAnEffectToUse")),
        ),
        None if flyout => (tr_upper("common.addEffect").to_string(), None),
        None => (
            tr_upper("common.fxLibrary").to_string(),
            docked.then(|| tr("app.dragAnEffectIntoThe")),
        ),
    };

    let query = s.picker_search.text.trim().to_lowercase();
    let entries = collect_fx_picker_entries(s);
    let visible_indices = filter_fx_picker_entries(s, &entries);

    // Current node identity when replacing an existing node (shows a "Current" badge)
    let replace_current: Option<(String, String, String)> = replaced.map(|n| {
        let bid = n.config.get("blendId").cloned().unwrap_or_default();
        let cid = n.config.get("customEffectId").cloned().unwrap_or_default();
        (n.node_type.to_lowercase(), bid, cid)
    });

    let tab = open_fx_tab(s, &entries);
    let narrow = s.is_narrow();
    let mut cats: Vec<El> = Vec::new();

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

    let make_tab = |id: String, name: String, icon_name: &str, count: usize, colour: Color| {
        let active = tab == id;
        let id_click = id.clone();
        let name = text(name.to_uppercase())
            .font(theme.ui_font(10.5, 600.0).tracking(0.5))
            .color(theme.modal_text());
        let cat = row()
            .key(format!("fxp/cat/{id}"))
            .role("tab")
            .focusable(true)
            .h(30.0)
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
                    set_alpha(colour, 0.5)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.picker_category = id_click.clone())
            .child(icon_el(&s.assets, icon_name, 15.0, colour))
            .child(if narrow {
                name
            } else {
                name.truncate().grow(1.0).min_w(0.0)
            })
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(if active {
                        theme.accent()
                    } else {
                        theme.modal_text_secondary()
                    }),
            );

        if narrow { cat } else { cat.w_full() }
    };

    // Only once they have something, or while one is open.
    if fav_count > 0 || tab == "favorites" {
        cats.push(make_tab(
            "favorites".to_string(),
            tr("common.favourites").to_string(),
            "ui-heart-filled",
            fav_count,
            theme.accent(),
        ));
    }

    if rec_count > 0 || tab == "recent" {
        cats.push(make_tab(
            "recent".to_string(),
            tr("common.recent").to_string(),
            "ui-clock",
            rec_count,
            theme.modal_text_secondary(),
        ));
    }

    if !cats.is_empty() {
        let rule = el().fill(theme.modal_border());
        cats.push(if narrow {
            rule.w(1.0).h(16.0).mx(2.0)
        } else {
            rule.w_full().h(1.0).my(3.0)
        });
    }

    for (id, name, count) in fx_categories(s, &entries) {
        let colour = s.assets.presentation.category_colour(&id);
        let icon_name = s.assets.presentation.icon_for("", &id);
        cats.push(make_tab(id, name, &icon_name, count, colour));
    }

    // Effect cards grid (3 equal columns per row inside vertical scroll)
    let mut cards: Vec<El> = Vec::new();
    // A list of one category does not say it on every card.
    let mixed = !query.is_empty() || matches!(tab.as_str(), "favorites" | "recent");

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
            .size(24.0, 24.0)
            .center()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.1))
            .cursor(Cursor::Pointer)
            .label(tr_args(
                if is_fav {
                    "library.removeFromFavourites"
                } else {
                    "library.addToFavourites"
                },
                &[("name", &entry.name)],
            ))
            .help(tr(if is_fav {
                "common.removeFromFavourites"
            } else {
                "common.addToFavourites"
            }))
            .group_opacity(if is_fav { 1.0 } else { 0.0 }, 1.0)
            .on_press(move |s: &mut AppState| {
                s.proto.toggle_fx_favorite(&mut s.client, &item_key_fav);
            })
            .child(icon_el(
                &s.assets,
                if is_fav { "ui-heart-filled" } else { "ui-heart" },
                12.0,
                if is_fav {
                    theme.accent()
                } else {
                    theme.modal_text_muted()
                },
            ));

        let entry_drag = entry.clone();
        let picture = entry
            .picture
            .as_ref()
            .and_then(|(id, url)| s.assets.image_data_url(id, url, 128.0));

        let picture = match picture {
            Some(px) => el()
                .size(36.0, 26.0)
                .radius(3.0)
                .border(1.0, argb(0x1FFFFFFF))
                .pixels_fit(&px, SurfaceFit::Fill),
            None => el()
                .size(36.0, 26.0)
                .center()
                .child(icon_el(&s.assets, &entry.icon_name, 18.0, col_acc)),
        };

        let mut card = row()
            .key(format!("fxp/card/{}", entry.key_id))
            .role("button")
            .focusable(true)
            .w(0.0)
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
            .hover_group()
            .hover_group_focus()
            .cursor(Cursor::Pointer)
            .drag_payload(FxLibraryDrag { entry: entry_drag })
            .on_press(move |s: &mut AppState| {
                apply_fx_picker_entry(s, &target_click, &entry_click);
            })
            .child(picture)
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
                    .children((mixed && !entry.subtitle.eq_ignore_ascii_case(&entry.name)).then(|| {
                        text(entry.subtitle.as_str())
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.modal_text_muted())
                            .truncate()
                    })),
            );

        if is_current {
            card = card.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.accent(), 0.22))
                    .child(
                        text(tr("common.current"))
                            .font(theme.ui_font(11.0, 700.0))
                            .color(theme.accent()),
                    ),
            );
        }

        if let Some(badge) = &entry.badge {
            card = card.child(fx_badge(s, theme, badge));
        }

        card = card.child(star_btn);
        cards.push(card);
    }

    let mut grid = col().w_full().gap(8.0);

    if cards.is_empty() {
        let empty_msg = if !query.is_empty() {
            tr("effects.noEffectsMatchYourSearch")
        } else if tab == "favorites" {
            tr("effects.starAnEffectToKeep")
        } else if tab == "recent" {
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

    let (panel_w, panel_h) = if flyout {
        (560.0, 440.0)
    } else {
        (
            (s.viewport[0] - 80.0).clamp(560.0, 860.0),
            (s.viewport[1] - 110.0).clamp(360.0, 560.0),
        )
    };
    let list_w = if docked { s.viewport[0] } else { s.fit_w(panel_w) }
        - if narrow { 32.0 } else { RAIL_W + 63.0 }
        - SCROLL_BAR_W;
    let cols = if flyout { 1 } else { card_columns(list_w) };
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
            r = r.child(el().w(0.0).grow(1.0).min_w(0.0).px(11.0));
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
                .key(FX_SEARCH_KEY)
                .single_line()
                .label(tr("effects.searchEffects"))
                .help(tr("effects.searchEffects"))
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

    // Beside the title a phone leaves no room to read what is typed.
    let (head_search, own_search) = if narrow {
        (None, Some(row().w_full().child(search_bar.max_w(f32::INFINITY))))
    } else {
        (Some(search_bar), None)
    };
    let mut panel = col()
        .key(match place {
            Place::Docked => "fxp/docked",
            Place::Flyout => "fxp/flyout",
            Place::Modal => "fxp/modal",
        })
        .padding(if place == Place::Modal { 16.0 } else { 12.0 })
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
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(heading)
                                .font(theme.title_font(13.5))
                                .truncate()
                                .color(if replaced.is_some() {
                                    theme.accent()
                                } else {
                                    theme.modal_text()
                                }),
                        )
                        .children(hint.map(|hint| {
                            text(hint)
                                .font(theme.ui_font(10.5, 400.0))
                                .color(theme.modal_text_muted())
                        })),
                )
                .child(spacer())
                .children(head_search)
                .child(close_button(s, theme, "fxp/close", |s| s.effect_picker = None)),
        )
        .children(own_search)
        .child(if narrow {
            let strip = tab_strip("fxp/cats", format!("fxp/cat/{tab}"), cats);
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
                        .pr(SCROLL_BAR_W)
                        .key("fxp/cards")
                        .scroll_with_bar(theme)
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
                        .w(RAIL_W - 6.0 + SCROLL_BAR_W)
                        .h_full()
                        .min_h(0.0)
                        .key("fxp/rail")
                        .scroll_with_bar(theme)
                        .child(col().w(RAIL_W - 6.0).gap(3.0).children(cats)),
                )
                .child(el().w(1.0).h_full().fill(theme.modal_border()))
                .child(
                    col()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .pr(SCROLL_BAR_W)
                        .key("fxp/cards")
                        .scroll_with_bar(theme)
                        .child(grid),
                )
        })
}

/// How many cards go side by side, each with room for its name beside its picture, badge and star.
fn card_columns(list_w: f32) -> usize {
    ((list_w + CARD_GAP) / (CARD_MIN_W + CARD_GAP)).floor().max(1.0) as usize
}

/// A folder for an effect that needs a file, or what the user made it as.
fn fx_badge(s: &AppState, theme: &Theme, badge: &FxBadge) -> El {
    let ink = theme.modal_text_muted();
    let icon = |name: &str, help: String| {
        el().size(16.0, 16.0)
            .center()
            .help(help)
            .child(icon_el(&s.assets, name, 14.0, ink))
    };

    match badge {
        FxBadge::Requires(kind) => icon("ui-folder", tr_args("library.requires", &[("resourceType", kind)])),
        FxBadge::Blend => icon("flask", tr("common.customBlend2").to_string()),
        FxBadge::Composite => icon("ui-package", tr("library.compositeChannelStrip").to_string()),
        FxBadge::Custom => el()
            .help(tr("library.savedCustomEffect"))
            .child(text(tr("common.custom")).font(theme.ui_font(11.0, 400.0)).color(ink)),
    }
}

#[cfg(test)]
mod tests {
    use super::card_columns;

    #[test]
    fn cards_keep_room_for_their_names() {
        assert_eq!(card_columns(100.0), 1);
        assert_eq!(card_columns(487.0), 1);
        assert_eq!(card_columns(488.0), 2);
        assert_eq!(card_columns(1037.0), 4);
    }
}
