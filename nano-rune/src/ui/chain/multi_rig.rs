use super::*;

/// Multi-Rig Mixer tab strip shown when >=2 presets are active (`signalPath/mixer.ts`).
pub(super) fn build_multi_rig_tabs(s: &AppState, theme: &Theme) -> Option<El> {
    let ids = &s.client.ext.mixer.active_preset_ids;

    if ids.len() < 2 {
        return None;
    }

    let mut tabs = row()
        .w_full()
        .h(28.0)
        .px(10.0)
        .gap(6.0)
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

        let mut tab = row()
            .key(format!("mr/tab/{pid}"))
            .h(22.0)
            .px(8.0)
            .gap(5.0)
            .center_y()
            .radius(5.0)
            .fill(if active { theme.accent_tint() } else { theme.elevated() })
            .border(1.0, if active { theme.accent() } else { theme.border() })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.chain_mixer_view = false;
                s.proto.focus_mixer_preset(&pid_focus);
            })
            .child(
                text(name)
                    .font(theme.ui_font(10.5, 600.0))
                    .color(if active { theme.accent() } else { theme.text() })
                    .truncate()
                    .max_w(130.0),
            );

        if let Some(slot) = slot
            && (slot.input_source == "input1" || slot.input_source == "input2")
        {
            let badge = if slot.input_source == "input1" {
                tr("common.in1")
            } else {
                tr("common.in2")
            };
            tab = tab.child(text(badge).font(theme.ui_font(8.5, 700.0)).color(theme.accent()));
        }

        if muted {
            tab = tab.child(text("M").font(theme.ui_font(8.5, 700.0)).color(theme.error()));
        }

        if solo {
            tab = tab.child(text("S").font(theme.ui_font(8.5, 700.0)).color(theme.warning()));
        }

        tab = tab.child(
            el().size(14.0, 14.0)
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.proto.remove_active_preset_from_mixer(&pid_rm))
                .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
        );
        tabs = tabs.child(tab);
    }

    tabs = tabs.child(skinned_button(
        "mr/mix-tab",
        theme,
        &s.assets,
        if s.chain_mixer_view {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        },
        None,
        Some(tr("common.mix")),
        None,
        22.0,
        10.5,
        false,
        |s| s.chain_mixer_view = !s.chain_mixer_view,
    ));

    Some(tabs)
}

/// Inline Multi-Rig Mixer strips (`signalPath/mixer.ts`): per-rig Mix/Pan/Mute/Solo/Input + Master Out.
pub(super) fn build_multi_rig_mixer_view(s: &AppState, theme: &Theme) -> El {
    let mut strips = row().w_full().h_full().px(14.0).py(8.0).gap(12.0).center_y().scroll_x();
    // Match WebView signalPath/mixer.ts: sort active rig strips alphabetically by display name.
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

        strips = strips.child(
            col()
                .key(format!("mr/strip/{pid}"))
                .w(156.0)
                .padding(10.0)
                .gap(8.0)
                .items_center()
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(name)
                        .font(theme.ui_font(11.0, 700.0))
                        .color(theme.text())
                        .truncate()
                        .max_w(136.0),
                )
                .child(
                    row()
                        .gap(10.0)
                        .child(rotary_knob_editable(
                            s,
                            &format!("mr/mix/{pid}"),
                            theme,
                            30.0,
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
                            30.0,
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
                        )),
                )
                .child(
                    row()
                        .gap(4.0)
                        .child(skinned_button(
                            &format!("mr/m/{pid}"),
                            theme,
                            &s.assets,
                            if muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                            None,
                            Some("M"),
                            Some(24.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                let next = !muted;
                                s.client.ext.mixer.slots.entry(pid3.clone()).or_default().muted = next;
                                s.proto.set_preset_mute(&pid3, next);
                            },
                        ))
                        .child(skinned_button(
                            &format!("mr/s/{pid}"),
                            theme,
                            &s.assets,
                            if solo { ButtonLook::Active } else { ButtonLook::Tool },
                            None,
                            Some("S"),
                            Some(24.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                let next = !solo;
                                s.client.ext.mixer.slots.entry(pid4.clone()).or_default().solo = next;
                                s.proto.set_preset_solo(&pid4, next);
                            },
                        ))
                        .child({
                            let in_opts = [
                                ("all", tr("common.all")),
                                ("input1", tr("common.in1")),
                                ("input2", tr("common.in2")),
                            ];
                            let cur_lbl = in_opts
                                .iter()
                                .find(|(v, _)| *v == cur_in.as_str())
                                .map(|(_, l)| *l)
                                .unwrap_or(tr("common.all"));
                            dropdown(
                                &format!("mr/in/{pid}"),
                                s,
                                theme,
                                cur_lbl,
                                Some(64.0),
                                22.0,
                                in_opts
                                    .iter()
                                    .map(|(v, l)| DropdownItem::new(*l, *v == cur_in.as_str()))
                                    .collect(),
                                move |s, idx| {
                                    let next = in_opts.get(idx).map(|(v, _)| *v).unwrap_or("all");
                                    s.client.ext.mixer.slots.entry(pid5.clone()).or_default().input_source =
                                        next.to_string();
                                    s.proto
                                        .send("setPresetInputSource", json!({ "presetId": pid5, "inputSource": next }));
                                },
                            )
                        }),
                ),
        );
    }

    // Master strip (with exact 0.0 dB default reset + Save Multi-Rig action)
    strips = strips.child(
        col()
            .w(148.0)
            .padding(10.0)
            .gap(8.0)
            .items_center()
            .radius(8.0)
            .fill(theme.elevated())
            .border(1.0, theme.accent())
            .child(
                text(tr_upper("common.master"))
                    .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                    .color(theme.accent()),
            )
            .child(rotary_knob_editable(
                s,
                "mr/master",
                theme,
                34.0,
                ((s.client.ext.mixer.mix_gain_db + 24.0) / 36.0).clamp(0.0, 1.0) as f32,
                24.0 / 36.0,
                tr("common.out"),
                &format!("{:+.1}dB", s.client.ext.mixer.mix_gain_db),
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
            .child(skinned_button(
                "mr/save-mix",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-save"),
                Some(tr("common.saveMix")),
                None,
                22.0,
                9.5,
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

                    s.preset_chooser_open = true;
                    s.preset_chooser_tab = crate::app_state::PresetChooserTab::MultiRig;
                },
            ))
            .child(if !s.client.ext.mixer.active_composite_preset_id.is_empty() {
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
                    Some(22.0),
                    22.0,
                    10.0,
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
            } else {
                el()
            }),
    );

    col()
        .key("mr/mixer-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(strips)
}
