use super::*;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

/// What a Multi-Rig is, and the way to a first one: another preset beside the one playing, then Save.
fn no_multi_rigs(s: &AppState, theme: &Theme) -> El {
    let playing = &s.client.ext.mixer.active_preset_ids;
    let make = if playing.len() >= 2 {
        skinned_button(
            "pc/mr-save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-save"),
            Some(tr("app.saveMultiRig")),
            None,
            30.0,
            11.5,
            false,
            |s| s.open_multi_rig_save(),
        )
    } else {
        let mut others: Vec<_> = s
            .client
            .preset_list
            .iter()
            .filter(|p| p.id != s.client.active_preset_id && !playing.contains(&p.id))
            .collect();
        others.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));
        let items = others.iter().map(|p| DropdownItem::new(&p.name, false)).collect();
        let ids: Vec<String> = others.iter().map(|p| p.id.clone()).collect();
        dropdown(
            "pc/mr-new",
            s,
            theme,
            tr("presets.addToMultiRig"),
            Some(180.0),
            30.0,
            items,
            move |s, i| {
                if let Some(id) = ids.get(i) {
                    s.proto.add_active_preset_to_mixer(id);
                }
            },
        )
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(24.0)
        .gap(16.0)
        .items_center()
        .justify_center()
        .child(
            text(tr("mixer.whatAMultiRigIs"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text_muted())
                .align(rune::Align::Center)
                .w_full()
                .wrap(),
        )
        .child(make)
}

/// The library's other tab: the Multi-Rig presets the user saved.
pub(super) fn multi_rig_list(s: &AppState, theme: &Theme) -> El {
    if s.client.ext.mixer.composite_presets.is_empty() {
        return no_multi_rigs(s, theme);
    }

    let mut mr_list = col().w_full().gap(6.0);

    if s.client.ext.mixer.active_preset_ids.len() >= 2 {
        mr_list = mr_list.child(row().w_full().justify_end().pb(6.0).child(skinned_button(
            "pc/mr-save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-save"),
            Some(tr("app.saveCurrentMix")),
            None,
            28.0,
            10.5,
            false,
            |s| s.open_multi_rig_save(),
        )));
    }

    let mr_q = s.preset_search.text.trim().to_ascii_lowercase();

    for cp in s.client.ext.mixer.composite_presets.iter().filter(|cp| {
        mr_q.is_empty()
            || cp.name.to_ascii_lowercase().contains(&mr_q)
            || cp.description.to_ascii_lowercase().contains(&mr_q)
            || cp.tags.iter().any(|t| t.to_ascii_lowercase().contains(&mr_q))
    }) {
        let cid = &cp.id;
        let cid1 = cid.clone();
        let cid2 = cid.clone();
        let cname_del = cp.name.clone();
        let is_active_mr = s.client.ext.mixer.active_composite_preset_id == *cid;
        let slot_names: Vec<String> = if !cp.slot_names.is_empty() {
            cp.slot_names.clone()
        } else {
            cp.slot_preset_ids
                .iter()
                .map(|pid| {
                    s.client
                        .find_preset_summary(pid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| pid.clone())
                })
                .collect()
        };
        let slot_count = cp.slot_preset_ids.len().max(slot_names.len());
        let mut card = col()
            .key(format!("pc/mr/{cid}"))
            .role("button")
            .focusable(true)
            .w_full()
            .px(12.0)
            .py(8.0)
            .gap(5.0)
            .radius(8.0)
            .fill(if is_active_mr {
                theme.accent_tint()
            } else {
                theme.modal_bg_raised()
            })
            .border(
                if is_active_mr { 1.5 } else { 1.0 },
                if is_active_mr {
                    theme.accent()
                } else {
                    theme.modal_border()
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.07))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.request_preset_action(PendingPresetAction::LoadComposite(cid1.clone()));
            })
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(cp.name.as_str())
                            .font(theme.ui_font(12.5, 700.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .children((slot_count > 0).then(|| {
                        text(tr_args("mixer.presets", &[("count", &slot_count)]))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.modal_text_muted())
                    }))
                    .child(skinned_button(
                        &format!("pc/mr-del/{cid}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-trash"),
                        None,
                        Some(24.0),
                        24.0,
                        11.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("effects.deleteMultiRigMix"),
                                tr_args("effects.deleteFromMultiRigMixes", &[("delName", &cname_del)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteMultiRigPreset(cid2.clone()),
                            );
                        },
                    )),
            );

        if !slot_names.is_empty() {
            let mut slots_row = row().w_full().gap(4.0).flex_wrap();

            for sn in &slot_names {
                slots_row = slots_row.child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.modal_text(), 0.08))
                        .child(
                            text(sn.as_str())
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_secondary()),
                        ),
                );
            }

            card = card.child(slots_row);
        }

        if !cp.description.is_empty() {
            card = card.child(
                text(cp.description.as_str())
                    .font(theme.ui_font(10.5, 400.0))
                    .color(theme.modal_text_muted())
                    .truncate(),
            );
        }

        if !cp.tags.is_empty() {
            let mut tags_row = row().w_full().gap(4.0).flex_wrap();

            for t in &cp.tags {
                tags_row = tags_row.child(
                    el().px(6.0)
                        .py(1.5)
                        .radius(10.0)
                        .fill(set_alpha(theme.accent(), 0.12))
                        .child(text(t.as_str()).font(theme.ui_font(11.0, 600.0)).color(theme.accent())),
                );
            }

            card = card.child(tags_row);
        }

        mr_list = mr_list.child(card);
    }

    col()
        .key("pc/scroll-mr")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(mr_list)
}
