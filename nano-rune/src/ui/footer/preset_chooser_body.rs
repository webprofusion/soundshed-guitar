use super::*;
use crate::ui::presets::reveal;

pub(super) const FOLDERS_W: f32 = 196.0;

pub(super) fn build_preset_chooser_body(
    s: &AppState,
    theme: &Theme,
    narrow: bool,
    none_found: bool,
    folder_tree: El,
    rows: El,
) -> El {
    if s.preset_chooser_tab == crate::app_state::PresetChooserTab::MultiRig {
        // Multi-Rig Composite Presets tab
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
                            Some(22.0),
                            22.0,
                            11.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("effects.deleteMultiRigMix"),
                                    tr_args("app.permanentlyDeleteMultiRigMix", &[("cnameDel", &cname_del)]),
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
                                    .font(theme.ui_font(9.5, 500.0))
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
                            .child(text(t.as_str()).font(theme.ui_font(9.0, 600.0)).color(theme.accent())),
                    );
                }

                card = card.child(tags_row);
            }

            mr_list = mr_list.child(card);
        }

        if s.client.ext.mixer.composite_presets.is_empty() {
            mr_list = mr_list.child(
                el().w_full().py(32.0).center().child(
                    text(tr("app.noSavedMultiRigMixes"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        col()
            .key("pc/scroll-mr")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(mr_list)
    } else {
        let mut list = col().w_full().pr(6.0).child(rows);

        if none_found {
            list = list.child(
                el().w_full().py(24.0).center().child(
                    text(tr("app.noPresetsMatchYourCurrent"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        // Another folder starts at its top.
        let list_key = format!("pc/scroll-presets/{}", s.preset_chooser_folder);
        let scroller = |k: String, inner: El| {
            col()
                .key(k)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(inner)
        };
        let folders = col()
            .min_h(0.0)
            .gap(6.0)
            .child(scroller("pc/scroll-folders".to_string(), folder_tree));
        let presets = col()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .child(
                scroller(list_key.clone(), list).on_layout_tx(move |s: &mut AppState, _r, tx| {
                    if std::mem::take(&mut s.preset_chooser_reveal) {
                        tx.scroll_into_view(format!("pc/fld/{}", s.preset_chooser_folder));
                        let at = s
                            .chooser_presets()
                            .iter()
                            .position(|p| p.id == s.client.active_preset_id);
                        tx.scroll_to(list_key.as_str(), 0.0, at.map_or(0.0, |at| reveal(s, at)));
                    }

                    tx.live_only();
                }),
            );

        // A phone held upright has the folders over the list, a few of them in view.
        if narrow {
            let folders_h = (s.viewport[1] * 0.28).min(180.0);
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(folders.w_full().h(folders_h))
                .child(presets.w_full())
        } else {
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(10.0)
                .child(folders.w(FOLDERS_W).h_full())
                .child(presets.h_full())
        }
    }
}
