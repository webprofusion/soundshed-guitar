use super::*;
use crate::ui::widgets::toggle_switch;

/// Multi-Rig Mixer tab strip shown when >=2 presets are active (`signalPath/mixer.ts`):
/// underlined rig tabs with "⚖ Mix" aligned to the far right.
pub(super) fn build_multi_rig_tabs(s: &AppState, theme: &Theme) -> Option<El> {
    let ids = &s.client.ext.mixer.active_preset_ids;

    if ids.len() < 2 {
        return None;
    }

    let mut tabs = row()
        .w_full()
        .h(30.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .fill(set_alpha(theme.bg(), 0.55));

    for pid in ids {
        let active = !s.chain_mixer_view && s.client.active_preset_id == *pid;
        let name = s
            .client
            .find_preset_summary(pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| pid.clone());
        let slot = s.client.ext.mixer.slots.get(pid);
        let muted = slot.is_some_and(|x| x.muted);
        let solo = slot.is_some_and(|x| x.solo);
        let pid_focus = pid.clone();
        let pid_rm = pid.clone();

        let mut inner = row().h(26.0).px(4.0).gap(5.0).center_y().child(
            text(name)
                .font(theme.ui_font(11.0, if active { 700.0 } else { 500.0 }))
                .color(if active { theme.accent() } else { theme.text_secondary() })
                .truncate()
                .max_w(148.0),
        );

        if let Some(slot) = slot
            && (slot.input_source == "input1" || slot.input_source == "input2")
        {
            let badge = if slot.input_source == "input1" {
                tr("common.in1")
            } else {
                tr("common.in2")
            };
            inner = inner.child(text(badge).font(theme.ui_font(8.5, 700.0)).color(theme.accent()));
        }

        if muted {
            inner = inner.child(text("M").font(theme.ui_font(8.5, 700.0)).color(theme.error()));
        }

        if solo {
            inner = inner.child(text("S").font(theme.ui_font(8.5, 700.0)).color(theme.warning()));
        }

        inner = inner.child(
            el().size(14.0, 14.0)
                .center()
                .cursor(Cursor::Pointer)
                .help(tr("common.remove"))
                .on_press(move |s: &mut AppState| s.proto.remove_active_preset_from_mixer(&pid_rm))
                .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
        );

        let tab = col()
            .key(format!("mr/tab/{pid}"))
            .role("tab")
            .focusable(true)
            .h(30.0)
            .justify_between()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.chain_mixer_view = false;
                s.proto.focus_mixer_preset(&pid_focus);
            })
            .child(inner)
            .child(
                el().w_full()
                    .h(2.0)
                    .fill(if active { theme.accent() } else { Color::TRANSPARENT }),
            );
        tabs = tabs.child(tab);
    }

    tabs = tabs.child(spacer()).child(
        col()
            .key("mr/mix-tab")
            .role("tab")
            .focusable(true)
            .h(30.0)
            .justify_between()
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.chain_mixer_view = !s.chain_mixer_view)
            .child(
                row().h(26.0).px(6.0).gap(4.0).center_y().child(
                    text(format!("⚖ {}", tr("common.mix")))
                        .font(theme.ui_font(11.0, if s.chain_mixer_view { 700.0 } else { 600.0 }))
                        .color(if s.chain_mixer_view {
                            theme.accent()
                        } else {
                            theme.text_secondary()
                        }),
                ),
            )
            .child(el().w_full().h(2.0).fill(if s.chain_mixer_view {
                theme.accent()
            } else {
                Color::TRANSPARENT
            })),
    );

    Some(tabs)
}

/// Compact inline Multi-Rig Mixer strips (`signalPath/mixer.ts`):
/// one row per active rig (MIX, PAN, MUTE/SOLO switches, labelled INPUT select) + Master at far right.
pub(super) fn build_multi_rig_mixer_view(s: &AppState, theme: &Theme) -> El {
    let mut strips = row().w_full().h_full().px(14.0).py(6.0).gap(12.0).center_y().scroll_x();
    let mut sorted_ids: Vec<(String, String)> = s
        .client
        .ext
        .mixer
        .active_preset_ids
        .iter()
        .map(|pid| {
            let name = s
                .client
                .find_preset_summary(pid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| pid.clone());
            (pid.clone(), name)
        })
        .collect();
    sorted_ids.sort_by(|a, b| compare_names(&a.1, &b.1).then_with(|| a.0.cmp(&b.0)));

    for (pid_owned, name) in sorted_ids {
        let pid = &pid_owned;
        let slot = s
            .client
            .ext
            .mixer
            .slots
            .get(pid)
            .cloned()
            .unwrap_or(crate::model_ext::MixerSlotState {
                preset_id: pid.clone(),
                mix: 1.0,
                pan: 0.0,
                muted: false,
                solo: false,
                input_source: "all".to_string(),
            });
        let pid1 = pid.clone();
        let pid2 = pid.clone();
        let pid3 = pid.clone();
        let pid4 = pid.clone();
        let pid5 = pid.clone();
        let muted = slot.muted;
        let solo = slot.solo;
        let cur_in = slot.input_source.clone();
        let in_opts = [
            ("all", tr("common.allInputs")),
            ("input1", tr("common.in1")),
            ("input2", tr("common.in2")),
        ];
        let cur_lbl = in_opts
            .iter()
            .find(|(v, _)| *v == cur_in.as_str())
            .map(|(_, l)| *l)
            .unwrap_or(tr("common.allInputs"));

        strips = strips.child(
            col()
                .key(format!("mr/strip/{pid}"))
                .px(10.0)
                .py(6.0)
                .gap(4.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(name)
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.text())
                        .truncate()
                        .max_w(240.0),
                )
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(rotary_knob_editable(
                            s,
                            &format!("mr/mix/{pid}"),
                            theme,
                            28.0,
                            slot.mix.clamp(0.0, 1.0) as f32,
                            1.0,
                            tr_upper("common.mix"),
                            &format!("{:.0}%", slot.mix.clamp(0.0, 1.0) * 100.0),
                            format!("{:.0}", slot.mix.clamp(0.0, 1.0) * 100.0),
                            None,
                            move |s, norm| {
                                let v = (norm as f64).clamp(0.0, 1.0);
                                s.client.ext.mixer.slots.entry(pid1.clone()).or_default().mix = v;
                                s.proto.set_preset_mix(&pid1, v);
                            },
                            {
                                let pid1b = pid.clone();
                                move |s, v| {
                                    let m = (v / 100.0).clamp(0.0, 1.0);
                                    s.client.ext.mixer.slots.entry(pid1b.clone()).or_default().mix = m;
                                    s.proto.set_preset_mix(&pid1b, m);
                                }
                            },
                        ))
                        .child(rotary_knob_editable(
                            s,
                            &format!("mr/pan/{pid}"),
                            theme,
                            28.0,
                            ((slot.pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
                            0.5,
                            tr_upper("common.pan"),
                            &crate::model::format_pan(slot.pan),
                            format!("{:.0}", slot.pan * 100.0),
                            None,
                            move |s, norm| {
                                let v = ((norm as f64) * 2.0 - 1.0).clamp(-1.0, 1.0);
                                s.client.ext.mixer.slots.entry(pid2.clone()).or_default().pan = v;
                                s.proto.set_preset_pan(&pid2, v);
                            },
                            {
                                let pid2b = pid.clone();
                                move |s, v| {
                                    let p = (v / 100.0).clamp(-1.0, 1.0);
                                    s.client.ext.mixer.slots.entry(pid2b.clone()).or_default().pan = p;
                                    s.proto.set_preset_pan(&pid2b, p);
                                }
                            },
                        ))
                        .child(
                            col()
                                .gap(4.0)
                                .child(
                                    row()
                                        .gap(5.0)
                                        .center_y()
                                        .child(
                                            text(tr_upper("common.mute"))
                                                .font(theme.ui_font(8.5, 700.0))
                                                .color(if muted { theme.error() } else { theme.text_muted() })
                                                .w(32.0),
                                        )
                                        .child(toggle_switch(&format!("mr/m/{pid}"), theme, muted, false, move |s| {
                                            let next = !muted;
                                            s.client.ext.mixer.slots.entry(pid3.clone()).or_default().muted = next;
                                            s.proto.set_preset_mute(&pid3, next);
                                        })),
                                )
                                .child(
                                    row()
                                        .gap(5.0)
                                        .center_y()
                                        .child(
                                            text(tr_upper("common.solo"))
                                                .font(theme.ui_font(8.5, 700.0))
                                                .color(if solo { theme.warning() } else { theme.text_muted() })
                                                .w(32.0),
                                        )
                                        .child(toggle_switch(&format!("mr/s/{pid}"), theme, solo, false, move |s| {
                                            let next = !solo;
                                            s.client.ext.mixer.slots.entry(pid4.clone()).or_default().solo = next;
                                            s.proto.set_preset_solo(&pid4, next);
                                        })),
                                ),
                        )
                        .child(
                            col()
                                .gap(3.0)
                                .child(
                                    text(tr_upper("common.input"))
                                        .font(theme.ui_font(8.0, 700.0).tracking(0.6))
                                        .color(theme.text_muted()),
                                )
                                .child(dropdown(
                                    &format!("mr/in/{pid}"),
                                    s,
                                    theme,
                                    cur_lbl,
                                    Some(96.0),
                                    24.0,
                                    in_opts
                                        .iter()
                                        .map(|(v, l)| DropdownItem::new(*l, *v == cur_in.as_str()))
                                        .collect(),
                                    move |s, idx| {
                                        let next = in_opts.get(idx).map(|(v, _)| *v).unwrap_or("all");
                                        s.client.ext.mixer.slots.entry(pid5.clone()).or_default().input_source =
                                            next.to_string();
                                        s.proto.send(
                                            "setPresetInputSource",
                                            json!({ "presetId": pid5, "inputSource": next }),
                                        );
                                    },
                                )),
                        ),
                ),
        );
    }

    // Push Master strip to the far right with Save & Delete icon actions.
    strips = strips.child(spacer()).child(
        row()
            .px(10.0)
            .py(6.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .fill(theme.elevated())
            .border(1.0, theme.accent())
            .child(rotary_knob_editable(
                s,
                "mr/master",
                theme,
                28.0,
                ((s.client.ext.mixer.mix_gain_db + 24.0) / 36.0).clamp(0.0, 1.0) as f32,
                24.0 / 36.0,
                tr_upper("common.master"),
                &format!("{:+.1} dB", s.client.ext.mixer.mix_gain_db),
                format!("{:.1}", s.client.ext.mixer.mix_gain_db),
                None,
                |s, norm| {
                    let db = (norm as f64) * 36.0 - 24.0;
                    s.client.ext.mixer.mix_gain_db = db;
                    s.proto.set_mix_gain(db);
                },
                |s, v| {
                    let db = v.clamp(-24.0, 12.0);
                    s.client.ext.mixer.mix_gain_db = db;
                    s.proto.set_mix_gain(db);
                },
            ))
            .child(
                col()
                    .gap(4.0)
                    .child(
                        skinned_button(
                            "mr/save-mix",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-save"),
                            None,
                            Some(26.0),
                            26.0,
                            12.0,
                            false,
                            |s| {
                                let cur_id = s.client.ext.mixer.active_composite_preset_id.clone();

                                if !cur_id.is_empty()
                                    && let Some((_, cname)) = s
                                        .client
                                        .ext
                                        .mixer
                                        .composite_presets
                                        .iter()
                                        .find(|(id, _)| id == &cur_id)
                                {
                                    let name = cname.clone();
                                    s.proto.save_composite_preset_with_id(&name, "", &cur_id);
                                    return;
                                }

                                s.close_all_popovers();
                                s.multi_rig_save_name = crate::text_field::TextEdit::new("");
                                s.multi_rig_save_desc = crate::text_field::TextEdit::new("");
                                s.multi_rig_save_tags = crate::text_field::TextEdit::new("");
                                s.multi_rig_save_selected_tags.clear();
                                s.multi_rig_save_modal_open = true;
                            },
                        )
                        .help(tr("mixer.saveMultiRigMix")),
                    )
                    .children((!s.client.ext.mixer.active_composite_preset_id.is_empty()).then(|| {
                        let del_id = s.client.ext.mixer.active_composite_preset_id.clone();
                        let del_name = s
                            .client
                            .ext
                            .mixer
                            .composite_presets
                            .iter()
                            .find(|(id, _)| id == &del_id)
                            .map(|(_, name)| name.clone())
                            .unwrap_or_else(|| tr("common.preset").to_string());
                        skinned_button(
                            "mr/del-mix",
                            theme,
                            &s.assets,
                            ButtonLook::Danger,
                            Some("ui-trash"),
                            None,
                            Some(26.0),
                            26.0,
                            11.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("effects.deleteMultiRigMix"),
                                    tr_args("effects.deleteFromMultiRigMixes", &[("delName", &del_name)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteMultiRigPreset(del_id.clone()),
                                );
                            },
                        )
                        .help(tr("effects.deleteMultiRigMix"))
                    })),
            ),
    );

    el().key("mr/mixer-scroll").w_full().h_full().child(strips)
}

/// Dedicated "Save Multi-Rig Mix" modal (A1-42): Title, Description, tag chips, Cancel / Save Mix.
pub fn build_save_multi_rig_modal_overlay(s: &AppState, theme: &Theme) -> El {
    const MIX_TAG_CHIPS: &[&str] = &[
        "clean", "crunch", "metal", "lead", "ambient", "live", "stereo", "dual-amp", "acoustic", "bass",
    ];
    let mut chip_row = row().w_full().gap(5.0).flex_wrap();

    for &tag in MIX_TAG_CHIPS {
        let on = s.multi_rig_save_selected_tags.contains(tag);
        chip_row = chip_row.child(skinned_button(
            &format!("mr-save/tag/{tag}"),
            theme,
            &s.assets,
            if on { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(tag),
            None,
            22.0,
            10.0,
            false,
            move |s| {
                if !s.multi_rig_save_selected_tags.remove(tag) {
                    s.multi_rig_save_selected_tags.insert(tag.to_string());
                }
            },
        ));
    }

    let do_save = |s: &mut AppState| {
        let name = s.multi_rig_save_name.text.trim().to_string();

        if name.is_empty() {
            s.client.set_toast(tr("presets.enterANameForThis"));
            return;
        }

        let desc = s.multi_rig_save_desc.text.trim().to_string();
        let mut tags: Vec<String> = s.multi_rig_save_selected_tags.iter().cloned().collect();

        for raw in s.multi_rig_save_tags.text.split(',') {
            let t = raw.trim().to_string();

            if !t.is_empty() && !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                tags.push(t);
            }
        }

        tags.sort();
        s.proto.save_composite_preset_with_tags(&name, &desc, &tags);
        s.client.set_toast(tr_args("app.savedMultiRigMix", &[("name", &name)]));
        s.multi_rig_save_modal_open = false;
    };

    let card = col()
        .key("mr-save/card")
        .w(s.fit_w(440.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("mixer.saveMultiRigMix"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    skinned_button(
                        "mr-save/close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        12.0,
                        false,
                        |s| s.multi_rig_save_modal_open = false,
                    )
                    .help(tr("common.close")),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.title"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.multi_rig_save_name, theme.ui_font(12.0, 500.0))
                                .single_line()
                                .label(tr("app.multiRigMixName"))
                                .placeholder(tr("presets.myLiveMix"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.multi_rig_save_name)
                                .on_submit(move |s: &mut AppState, _tx| do_save(s)),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.description"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.multi_rig_save_desc, theme.ui_font(11.5, 400.0))
                                .single_line()
                                .label(tr("app.multiRigDescription"))
                                .placeholder(tr("app.descriptionOptional"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.multi_rig_save_desc),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text(tr_upper("common.tags"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(chip_row)
                .child(
                    row()
                        .w_full()
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.multi_rig_save_tags, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("app.multiRigTags"))
                                .placeholder(tr("app.tagsCommaSep"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.multi_rig_save_tags),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(6.0)
                .gap(8.0)
                .justify_end()
                .child(skinned_button(
                    "mr-save/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| s.multi_rig_save_modal_open = false,
                ))
                .child(skinned_button(
                    "mr-save/ok",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveMix")),
                    None,
                    28.0,
                    11.0,
                    s.multi_rig_save_name.text.trim().is_empty(),
                    do_save,
                )),
        );

    el().key("mr-save/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.multi_rig_save_modal_open = false)
        .child(card)
}
