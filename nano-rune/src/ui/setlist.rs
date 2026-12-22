use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem, PendingPresetAction};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{GUID_MIXER, INPUT_NODE_ID, OUTPUT_NODE_ID, is_splitter_type};
use crate::model_ext::{EffectPadAssignment, SetlistBank};
use crate::theme::{Theme, set_alpha};
use crate::ui::widgets::{ButtonLook, dropdown, skinned_button};
use rune::{Color, Cursor, El, Key, ScrollSpec, Shape, canvas, col, el, row, spacer, text, text_input};
use serde_json::json;

fn persist_effect_assignments(s: &mut AppState) {
    let mut map = serde_json::Map::new();

    for (pid, list) in &s.client.ext.setlists.effect_assignments {
        let arr: Vec<serde_json::Value> = list
            .iter()
            .map(|a| {
                json!({
                    "padIndex": a.pad_index,
                    "nodeId": a.node_id,
                    "effectType": a.effect_type,
                    "label": a.label,
                })
            })
            .collect();
        map.insert(pid.clone(), serde_json::Value::Array(arr));
    }

    s.proto.set_app_setting(
        &mut s.client,
        app_config::PERFORMANCE_PADS_ASSIGNMENTS,
        serde_json::Value::Object(map),
    );
}

/// The pads' effects saved for `preset_id`. A preset with none saved shows the first effects of
/// its chain on the pads, so changing one pad starts from those rather than from empty pads.
fn effect_assignments_for<'a>(s: &'a mut AppState, preset_id: &str) -> &'a mut Vec<EffectPadAssignment> {
    if !s.client.ext.setlists.effect_assignments.contains_key(preset_id) {
        let defaults: Vec<EffectPadAssignment> = s
            .client
            .active_preset
            .as_ref()
            .map(|p| {
                p.graph
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.id != INPUT_NODE_ID
                            && n.id != OUTPUT_NODE_ID
                            && !is_splitter_type(&n.node_type)
                            && !n.node_type.eq_ignore_ascii_case(GUID_MIXER)
                    })
                    .enumerate()
                    .take(8)
                    .map(|(i, n)| EffectPadAssignment {
                        pad_index: i,
                        node_id: n.id.clone(),
                        effect_type: n.node_type.clone(),
                        label: s.client.node_display_name(n),
                    })
                    .collect()
            })
            .unwrap_or_default();
        s.client
            .ext
            .setlists
            .effect_assignments
            .insert(preset_id.to_string(), defaults);
    }

    s.client
        .ext
        .setlists
        .effect_assignments
        .entry(preset_id.to_string())
        .or_default()
}

/// Full-stage Performance Pads / Setlists Panel (`performance-pad-panel.html` + `setlistPads/view.ts`).
pub fn build_setlist_page(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .child(build_setlist_bank_view(s, theme, false))
}

/// Adds a bank under the first free number and opens its name editor. The engine takes the id
/// given here and makes the bank current, so the editor opens on it, not on the bank shown now.
fn add_bank_and_name_it(s: &mut AppState) {
    let sl = &s.client.ext.setlists;
    let used: std::collections::HashSet<i32> = sl.banks.iter().map(|b| b.bank_number).collect();
    let n = (1..).find(|k| !used.contains(k)).unwrap_or(1);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let id = format!("bank-{stamp:x}-{n}");
    let name = tr_args("common.bank", &[("bank", &n)]);
    s.proto
        .send("createSetlist", json!({ "name": name, "bank": n, "id": id }));
    s.setlist_bank_name_edit = crate::text_field::TextEdit::new(&name);
    s.setlist_editing_bank = Some(id);
}

/// Shared Setlist Bank View reused by both Play → Performance Pads (`builder = false`)
/// and Tones → Your Presets → Setlist Builder sidebar (`builder = true`).
pub fn build_setlist_bank_view(s: &AppState, theme: &Theme, builder: bool) -> El {
    build_setlist_bank_view_inner(s, theme, builder, None)
}

/// Narrow-drawer Setlist Bank View with an inline close button in its header row (avoids a
/// duplicate "Setlist" bar above the panel on short/narrow viewports).
pub fn build_setlist_bank_view_with_close(s: &AppState, theme: &Theme, close_btn: El) -> El {
    build_setlist_bank_view_inner(s, theme, true, Some(close_btn))
}

fn build_setlist_bank_view_inner(s: &AppState, theme: &Theme, builder: bool, close_btn: Option<El>) -> El {
    let sl = &s.client.ext.setlists;
    let pad_count = sl.pad_count.clamp(4, 8);

    // Resolve active bank index
    let bank_idx = sl.banks.iter().position(|b| b.id == sl.active_setlist_id).unwrap_or(0);
    let active_bank: Option<&SetlistBank> = sl.banks.get(bank_idx);

    let fx_pads_enabled = s.client.ext.feature_enabled("effectsPerformancePads");
    let effective_effects_mode = !builder && fx_pads_enabled && sl.effects_mode;

    // The pad count as the WebView's PADS select.
    let pads_dd = dropdown(
        &format!("sl/pads-dd/{builder}"),
        s,
        theme,
        &format!("{pad_count}"),
        Some(56.0),
        28.0,
        [4usize, 6, 8]
            .iter()
            .map(|c| DropdownItem::new(format!("{c}"), *c == pad_count))
            .collect(),
        |s, i| {
            if let Some(&cnt) = [4usize, 6, 8].get(i) {
                s.client.ext.setlists.pad_count = cnt;
                s.proto
                    .set_app_setting(&mut s.client, app_config::PERFORMANCE_PADS_PAD_COUNT, json!(cnt));
            }
        },
    );
    let header = if builder {
        let add_bank_pill = row()
            .key("sl/add-bank/builder")
            .role("button")
            .focusable(true)
            .h(28.0)
            .px(12.0)
            .center()
            .radius(14.0)
            .border(1.0, theme.border_medium())
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                add_bank_and_name_it(s);
            })
            .child(
                text(tr("setlist.addBank"))
                    .font(theme.ui_font(10.5, 700.0))
                    .color(theme.text()),
            );
        let bank_jump_dd = if sl.banks.len() > 1 {
            let bank_ids: Vec<String> = sl.banks.iter().map(|b| b.id.clone()).collect();
            let cur_bank_lbl = active_bank
                .map(|b| tr_args("setlist.bank", &[("bankNumber", &b.bank_number), ("name", &b.name)]))
                .unwrap_or_else(|| tr("setlist.selectBank").to_string());
            dropdown(
                "sl/bank-jump",
                s,
                theme,
                &cur_bank_lbl,
                Some(156.0),
                26.0,
                sl.banks
                    .iter()
                    .enumerate()
                    .map(|(i, b)| {
                        DropdownItem::new(
                            tr_args("setlist.bank", &[("bankNumber", &b.bank_number), ("name", &b.name)]),
                            i == bank_idx,
                        )
                    })
                    .collect(),
                move |s, i| {
                    if let Some(id) = bank_ids.get(i) {
                        s.proto.select_setlist(id);
                    }
                },
            )
        } else {
            el()
        };
        col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(tr("common.setlist"))
                            .font(theme.title_font(13.0))
                            .color(theme.text()),
                    )
                    .child(spacer())
                    .child(add_bank_pill)
                    .children(close_btn),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(bank_jump_dd)
                    .child(spacer())
                    .child(
                        text(tr_upper("setlist.pads"))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                            .color(theme.text()),
                    )
                    .child(pads_dd),
            )
            .child(
                text(tr("setlist.dragPresetsFromTheList"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_secondary())
                    .wrap(),
            )
    } else {
        // performancePads.ts renderHeader: "Add bank" (on the last bank) | Setlist/Effects | Pads.
        let is_last = sl.banks.is_empty() || bank_idx + 1 >= sl.banks.len();
        let mode_btn = |key: &str, label: &'static str, active: bool, fx: bool| {
            row()
                .key(key.to_string())
                .role("button")
                .focusable(true)
                .h(28.0)
                .px(14.0)
                .center()
                .radius(8.0)
                .fill(if active { theme.accent() } else { Color::TRANSPARENT })
                .border(1.0, if active { theme.accent() } else { theme.border_medium() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.setlists.effects_mode = fx;
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::PERFORMANCE_PADS_MODE,
                        json!(if fx { "effects" } else { "setlist" }),
                    );
                })
                .child(text(label).font(theme.ui_font(11.0, 700.0)).color(if active {
                    theme.on_accent()
                } else {
                    theme.text()
                }))
        };
        row()
            .w_full()
            .center_y()
            .gap(8.0)
            .child(if !effective_effects_mode && is_last {
                row()
                    .key("sl/add-bank/perf")
                    .role("button")
                    .focusable(true)
                    .h(28.0)
                    .px(12.0)
                    .center()
                    .radius(14.0)
                    .border(1.0, theme.border_medium())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| {
                        add_bank_and_name_it(s);
                    })
                    .child(
                        text(tr("setlist.addBank"))
                            .font(theme.ui_font(10.5, 700.0))
                            .color(theme.text()),
                    )
            } else {
                el()
            })
            .child(spacer())
            .child(if effective_effects_mode {
                skinned_button(
                    "sl/fx-edit-mode",
                    theme,
                    &s.assets,
                    if s.setlist_effects_edit_mode {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-pencil"),
                    Some(if s.setlist_effects_edit_mode {
                        tr("setlist.doneEditing")
                    } else {
                        tr("setlist.editAssignments")
                    }),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| s.setlist_effects_edit_mode = !s.setlist_effects_edit_mode,
                )
            } else {
                el()
            })
            .child(
                row()
                    .gap(4.0)
                    .child(mode_btn(
                        "sl/mode-sl",
                        tr("common.setlist"),
                        !effective_effects_mode,
                        false,
                    ))
                    .child(if fx_pads_enabled {
                        mode_btn("sl/mode-fx", tr("common.effects"), effective_effects_mode, true)
                    } else {
                        el()
                    }),
            )
            .child(
                text(tr_upper("setlist.pads"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                    .color(theme.text()),
            )
            .child(pads_dd)
    };

    // Effects Bypass Pads mode (when toggled in full Performance view)
    if effective_effects_mode {
        let active_pid = s.client.active_preset_id.clone();
        // Toggleable nodes: exclude input/output boundaries, splitters, and mixers
        let toggleable_nodes: Vec<(String, String, String, bool)> = s
            .client
            .active_preset
            .as_ref()
            .map(|p| {
                p.graph
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.id != INPUT_NODE_ID
                            && n.id != OUTPUT_NODE_ID
                            && !is_splitter_type(&n.node_type)
                            && !n.node_type.eq_ignore_ascii_case(GUID_MIXER)
                    })
                    .map(|n| {
                        (
                            n.id.clone(),
                            n.node_type.clone(),
                            s.client.node_display_name(n),
                            n.enabled,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        let saved_for_preset = sl.effect_assignments.get(&active_pid);
        let selected_assign_pad = s.setlist_assign_pad.min(pad_count.saturating_sub(1));
        let edit_mode = s.setlist_effects_edit_mode;

        let cols = if pad_count <= 4 {
            2
        } else if pad_count == 6 {
            3
        } else {
            4
        };
        let mut grid = col()
            .key("sl/fxpads-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .scroll(ScrollSpec::default());

        for row_i in 0..pad_count.div_ceil(cols) {
            let mut r = row().w_full().grow(1.0).min_h(116.0).gap(10.0);

            for col_i in 0..cols {
                let idx = row_i * cols + col_i;

                if idx >= pad_count {
                    r = r.child(el().grow(1.0).min_w(0.0));
                    continue;
                }

                // Resolve pad target: (node_id, label, enabled, is_missing)
                let (nid, name, enabled, is_missing) = if let Some(list) = saved_for_preset {
                    if let Some(a) = list.iter().find(|a| a.pad_index == idx) {
                        if let Some((nid, _, nname, en)) = toggleable_nodes
                            .iter()
                            .find(|(nid, _, _, _)| *nid == a.node_id)
                            .or_else(|| {
                                toggleable_nodes.iter().find(|(_, et, _, _)| {
                                    !a.effect_type.is_empty() && et.eq_ignore_ascii_case(&a.effect_type)
                                })
                            })
                        {
                            let lbl = if !a.label.is_empty() {
                                a.label.clone()
                            } else {
                                nname.clone()
                            };
                            (nid.clone(), lbl, *en, false)
                        } else {
                            let lbl = if !a.label.is_empty() {
                                a.label.clone()
                            } else {
                                tr("setlist.removedEffect").to_string()
                            };
                            (String::new(), lbl, false, true)
                        }
                    } else {
                        (String::new(), tr("setlist.emptyPad").to_string(), false, false)
                    }
                } else if let Some((nid, _, nname, en)) = toggleable_nodes.get(idx) {
                    (nid.clone(), nname.clone(), *en, false)
                } else {
                    (String::new(), tr("setlist.emptyPad").to_string(), false, false)
                };

                let has = !nid.is_empty();
                let nid_click = nid.clone();
                let is_target_pad = edit_mode && selected_assign_pad == idx;
                let pid_clr = active_pid.clone();

                r = r.child(
                    col()
                        .key(format!("sl/fxpad/{idx}"))
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(116.0)
                        .padding(14.0)
                        .gap(6.0)
                        .justify_between()
                        .radius(12.0)
                        .fill(if has && enabled {
                            theme.accent_tint()
                        } else {
                            theme.card()
                        })
                        .border(
                            if is_target_pad || (has && enabled) { 2.0 } else { 1.0 },
                            if has && enabled {
                                theme.accent()
                            } else if is_target_pad {
                                set_alpha(theme.accent(), 0.75)
                            } else if is_missing {
                                theme.warning()
                            } else {
                                theme.border()
                            },
                        )
                        .cursor(if has || edit_mode {
                            Cursor::Pointer
                        } else {
                            Cursor::Default
                        })
                        .on_press(move |s: &mut AppState| {
                            if edit_mode {
                                s.setlist_assign_pad = idx;
                            } else if !nid_click.is_empty() {
                                s.proto.set_node_bypassed(&mut s.client, &nid_click, enabled);
                            }
                        })
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(6.0)
                                .child(
                                    text(tr_args("setlist.pad3", &[("idx", &(idx + 1))]))
                                        .font(theme.ui_font(10.0, 800.0).tracking(0.8))
                                        .color(if is_target_pad {
                                            theme.accent()
                                        } else {
                                            theme.text_muted()
                                        }),
                                )
                                .child(spacer())
                                .child(
                                    text(if is_missing {
                                        tr_upper("common.missing")
                                    } else if !has {
                                        "—"
                                    } else if enabled {
                                        tr("common.on")
                                    } else {
                                        tr("setlist.bypassed")
                                    })
                                    .font(theme.ui_font(10.0, 700.0))
                                    .color(if is_missing {
                                        theme.warning()
                                    } else if !has {
                                        theme.text_muted()
                                    } else if enabled {
                                        theme.success()
                                    } else {
                                        theme.error()
                                    }),
                                )
                                .child(if edit_mode {
                                    skinned_button(
                                        &format!("sl/fxpad-clr/{idx}"),
                                        theme,
                                        &s.assets,
                                        ButtonLook::Tool,
                                        Some("ui-close"),
                                        None,
                                        Some(22.0),
                                        22.0,
                                        10.0,
                                        !has && !is_missing,
                                        move |s| {
                                            if pid_clr.is_empty() {
                                                return;
                                            }

                                            effect_assignments_for(s, &pid_clr).retain(|a| a.pad_index != idx);
                                            persist_effect_assignments(s);
                                        },
                                    )
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(name)
                                .font(theme.title_font(16.0))
                                .color(if has {
                                    theme.text()
                                } else if is_missing {
                                    theme.warning()
                                } else {
                                    theme.text_muted()
                                })
                                .truncate(),
                        ),
                );
            }

            grid = grid.child(r);
        }

        // Effect Assignment Bar for the selected pad (persisted per preset in performancePads.assignments)
        let mut node_chips = row().gap(6.0).flex_wrap().grow(1.0);

        for (nid, etype, nname, _) in &toggleable_nodes {
            let nid_c = nid.clone();
            let et_c = etype.clone();
            let nm_c = nname.clone();
            let pid_c = active_pid.clone();
            let assigned_here = if let Some(list) = saved_for_preset {
                list.iter()
                    .find(|a| a.pad_index == selected_assign_pad)
                    .is_some_and(|a| a.node_id == *nid)
            } else {
                toggleable_nodes
                    .get(selected_assign_pad)
                    .is_some_and(|(auto_nid, _, _, _)| auto_nid == nid)
            };
            node_chips = node_chips.child(skinned_button(
                &format!("sl/fxassign/{selected_assign_pad}/{nid}"),
                theme,
                &s.assets,
                if assigned_here {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(nname.as_str()),
                None,
                24.0,
                10.5,
                pid_c.is_empty(),
                move |s| {
                    let list = effect_assignments_for(s, &pid_c);
                    list.retain(|a| a.pad_index != selected_assign_pad);
                    list.push(EffectPadAssignment {
                        pad_index: selected_assign_pad,
                        node_id: nid_c.clone(),
                        effect_type: et_c.clone(),
                        label: nm_c.clone(),
                    });
                    list.sort_by_key(|a| a.pad_index);
                    persist_effect_assignments(s);
                },
            ));
        }

        let pid_auto = active_pid.clone();
        let assign_bar = col()
            .w_full()
            .padding(10.0)
            .gap(6.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        text(tr_args(
                            "setlist.assignEffectToPadFor",
                            &[("assignPad", &(selected_assign_pad + 1))],
                        ))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.7))
                        .color(theme.text_muted()),
                    )
                    .child(spacer())
                    .child(skinned_button(
                        "sl/fxassign-reset",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("setlist.autoFillFromChain")),
                        None,
                        22.0,
                        10.0,
                        pid_auto.is_empty(),
                        move |s| {
                            s.client.ext.setlists.effect_assignments.remove(&pid_auto);
                            persist_effect_assignments(s);
                        },
                    )),
            )
            .child(if toggleable_nodes.is_empty() {
                text(tr("setlist.noToggleableEffectsInThe"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_muted())
            } else {
                node_chips
            });

        let mut fx_root = col().w_full().grow(1.0).min_h(0.0).gap(12.0).child(header);

        if edit_mode {
            fx_root = fx_root.child(assign_bar);
        }

        return fx_root.child(grid);
    }

    // Bank strip (setlistPads/view.ts): the bank before | this bank or its editor | the bank after.
    let prev_id = if bank_idx > 0 {
        sl.banks.get(bank_idx - 1).map(|b| b.id.clone())
    } else {
        None
    };
    let next_id = if active_bank.is_some() {
        sl.banks.get(bank_idx + 1).map(|b| b.id.clone())
    } else {
        None
    };
    let prev_name = prev_id
        .as_ref()
        .map(|_| sl.banks[bank_idx - 1].name.clone())
        .unwrap_or_else(|| tr("setlist.first").to_string());
    let next_name = next_id
        .as_ref()
        .map(|_| sl.banks[bank_idx + 1].name.clone())
        .unwrap_or_else(|| tr("setlist.last").to_string());
    let strip_h = if builder { 64.0 } else { 86.0 };
    let nav_btn = |key: String, down: bool, label: String, target: Option<String>| {
        let enabled = target.is_some();
        let (tw, th) = (18.0_f32, 12.0_f32);
        let tri = if down {
            vec![[0.0, 0.0], [tw, 0.0], [tw * 0.5, th]]
        } else {
            vec![[tw * 0.5, 0.0], [tw, th], [0.0, th]]
        };
        let col_tri = if enabled {
            theme.accent()
        } else {
            set_alpha(theme.accent(), 0.45)
        };
        col()
            .key(key)
            .role("button")
            .focusable(enabled)
            .w(if builder { 52.0 } else { 0.0 })
            .grow(if builder { 0.0 } else { 1.0 })
            .min_w(if builder { 52.0 } else { 64.0 })
            .h(strip_h)
            .gap(6.0)
            .center()
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .cursor(if enabled { Cursor::Pointer } else { Cursor::Default })
            .on_press(move |s: &mut AppState| {
                if let Some(id) = &target {
                    s.proto.select_setlist(id);
                }
            })
            .child(canvas(Shape::new().view_box(tw, th).fill(tri, col_tri)).size(tw, th))
            .child(
                text(label)
                    .font(theme.ui_font(10.5, 500.0))
                    .color(if enabled {
                        theme.text_secondary()
                    } else {
                        theme.text_muted()
                    })
                    .truncate(),
            )
    };

    let current_card = if let Some(bank) = active_bank {
        let bid_save = bank.id.clone();
        let bid_save_ent = bank.id.clone();
        let bid_del = bank.id.clone();
        let bname_init = bank.name.clone();
        let bid_edit = bank.id.clone();
        let bname_del = bank.name.clone();
        let filled = bank.slots.iter().filter(|x| !x.trim().is_empty()).count();
        let summary = if builder {
            if filled > 0 {
                tr_args("mixer.presets", &[("count", &filled)])
            } else {
                tr("setlist.dragPresetsOntoThePads").to_string()
            }
        } else if filled > 0 {
            tr_args(
                "setlist.ofPathsVisible",
                &[
                    ("count", &(pad_count.min(bank.slots.len()))),
                    ("total", &bank.slots.len()),
                ],
            )
        } else {
            tr("setlist.noPathsAssigned").to_string()
        };
        let card = col()
            .grow(if builder { 1.0 } else { 1.6 })
            .min_w(0.0)
            .h(strip_h)
            .px(12.0)
            .gap(2.0)
            .center()
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border());

        if s.setlist_editing_bank.as_deref() == Some(bank.id.as_str()) {
            card.gap(6.0)
                .child(
                    row()
                        .w_full()
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.accent())
                        .child(
                            text_input(&s.setlist_bank_name_edit, theme.ui_font(12.0, 600.0))
                                .single_line()
                                .label(tr("setlist.bankName"))
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.setlist_bank_name_edit)
                                .on_submit(move |s: &mut AppState, _tx| {
                                    let name = s.setlist_bank_name_edit.text.trim().to_string();

                                    if !name.is_empty() {
                                        s.proto
                                            .send("updateSetlist", json!({ "setlistId": bid_save_ent, "name": name }));
                                    }

                                    s.setlist_editing_bank = None;
                                })
                                .on_key(|s: &mut AppState, ev, _tx| {
                                    if ev.key == Key::Escape {
                                        s.setlist_editing_bank = None;
                                        true
                                    } else {
                                        false
                                    }
                                }),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .child(skinned_button(
                            "sl/bsave",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            None,
                            Some(tr("common.save")),
                            None,
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                let name = s.setlist_bank_name_edit.text.trim().to_string();

                                if !name.is_empty() {
                                    s.proto
                                        .send("updateSetlist", json!({ "setlistId": bid_save, "name": name }));
                                }

                                s.setlist_editing_bank = None;
                            },
                        ))
                        .child(skinned_button(
                            "sl/bcancel",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("common.cancel")),
                            None,
                            22.0,
                            10.0,
                            false,
                            |s| {
                                s.setlist_editing_bank = None;
                            },
                        ))
                        .child(skinned_button(
                            "sl/bdel",
                            theme,
                            &s.assets,
                            ButtonLook::Unsaved,
                            None,
                            Some(tr("common.delete")),
                            None,
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                s.setlist_editing_bank = None;
                                s.ask_confirm(
                                    tr("setlist.deleteSetlistBank"),
                                    tr_args("setlist.deleteBankAndItsPad", &[("bnameDel", &bname_del)]),
                                    tr("common.delete"),
                                    ConfirmAction::DeleteSetlistBank(bid_del.clone()),
                                );
                            },
                        )),
                )
        } else {
            card.child(
                row()
                    .w_full()
                    .center_y()
                    .child(el().w(44.0))
                    .child(spacer())
                    .child(
                        text(tr_args("setlist.bank2", &[("bankNumber", &bank.bank_number)]))
                            .font(theme.ui_font(10.0, 800.0).tracking(0.8))
                            .color(theme.accent()),
                    )
                    .child(spacer())
                    .child(row().w(44.0).justify_end().child(skinned_button(
                        &format!("sl/bedit/{builder}"),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.edit")),
                        None,
                        20.0,
                        9.5,
                        false,
                        move |s| {
                            s.setlist_editing_bank = Some(bid_edit.clone());
                            s.setlist_bank_name_edit = crate::text_field::TextEdit::new(&bname_init);
                        },
                    ))),
            )
            .child(
                text(bank.name.as_str())
                    .font(theme.title_font(if builder { 13.0 } else { 16.0 }))
                    .color(theme.text())
                    .truncate(),
            )
            .child(
                text(summary)
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_muted())
                    .truncate(),
            )
        }
    } else {
        col()
            .grow(1.6)
            .min_w(0.0)
            .h(strip_h)
            .gap(2.0)
            .center()
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(
                text(tr_upper("common.noBank"))
                    .font(theme.ui_font(10.0, 800.0).tracking(0.8))
                    .color(theme.accent()),
            )
            .child(
                text(tr("setlist.noSetlistSelected"))
                    .font(theme.title_font(15.0))
                    .color(theme.text()),
            )
            .child(
                text(tr("setlist.createABankToStart"))
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_muted()),
            )
    };
    let bank_strip = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(crate::ui::widgets::with_midi_learn(
            nav_btn(format!("sl/prev/{builder}"), true, prev_name, prev_id),
            "setlist.bankDown".to_string(),
            tr("setlist.setlistBankDown").to_string(),
        ))
        .child(crate::ui::widgets::with_midi_learn(
            current_card,
            "setlist.bankSelect".to_string(),
            tr("setlist.setlistSelectBank").to_string(),
        ))
        .child(crate::ui::widgets::with_midi_learn(
            nav_btn(format!("sl/next/{builder}"), false, next_name, next_id),
            "setlist.bankUp".to_string(),
            tr("setlist.setlistBankUp").to_string(),
        ));

    // Pad grid (4 / 6 / 8 pads, filling the stage height).
    let cols = if builder || pad_count <= 4 {
        2
    } else if pad_count == 6 {
        3
    } else {
        4
    };
    let pad_min_h = if builder { 70.0 } else { 104.0 };
    let mut grid = col().w_full().grow(1.0).min_h(0.0).gap(10.0);

    if active_bank.is_some() {
        for row_i in 0..pad_count.div_ceil(cols) {
            let mut r = row().w_full().grow(1.0).min_h(pad_min_h).gap(10.0);

            for col_i in 0..cols {
                let idx = row_i * cols + col_i;

                if idx >= pad_count {
                    r = r.child(el().grow(1.0).min_w(0.0));
                    continue;
                }

                let assigned_id = active_bank.and_then(|b| b.slots.get(idx)).cloned().unwrap_or_default();
                let has_assigned = !assigned_id.trim().is_empty();
                let assigned_name = if has_assigned {
                    s.client
                        .find_preset_summary(&assigned_id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| assigned_id.clone())
                } else {
                    tr("common.emptyPath").to_string()
                };
                let cursor = if sl.cursor_index >= 0 {
                    sl.cursor_index as usize
                } else {
                    0
                };
                let is_active = idx == cursor && !(builder && !has_assigned);
                let sub = if is_active && has_assigned {
                    tr_upper("common.current")
                } else if !has_assigned {
                    if builder {
                        tr_upper("setlist.dropAPreset")
                    } else {
                        tr_upper("setlist.assignInSetlist")
                    }
                } else if builder {
                    tr_upper("setlist.dragToMove")
                } else {
                    tr_upper("setlist.tapToLoad")
                };
                let bid_set = active_bank.map(|b| b.id.clone()).unwrap_or_default();
                let bid_clr = bid_set.clone();
                let bid_drop = bid_set.clone();
                let bid_pad_drop = bid_set.clone();
                let bid_pad_drag = bid_set.clone();
                let drop_ready = s.dragging_preset.is_some() || s.setlist_dragging_pad.is_some();
                let assigned_name_clr = assigned_name.clone();
                let assigned_name_drag = assigned_name.clone();
                let assigned_id_drag = assigned_id.clone();
                let assigned_name_ow = assigned_name.clone();
                let ring = if is_active {
                    theme.success()
                } else if drop_ready {
                    theme.accent()
                } else if has_assigned {
                    theme.border_medium()
                } else {
                    set_alpha(theme.text(), 0.55)
                };

                let mut tile = col()
                    .key(format!("sl/pad/{builder}/{idx}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .min_h(pad_min_h)
                    .padding(if builder { 8.0 } else { 12.0 })
                    .gap(4.0)
                    .radius(10.0)
                    .fill(if is_active {
                        set_alpha(theme.success(), 0.06)
                    } else {
                        theme.card()
                    })
                    .border(if is_active || drop_ready { 2.0 } else { 1.5 }, ring)
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if has_assigned {
                            s.request_preset_action(PendingPresetAction::SelectSetlistCursor(idx));
                        } else if !builder {
                            s.client.set_toast(tr("common.emptyPath"));
                        }
                    })
                    // Accept both preset cards from the browser and pad-to-pad drag moves.
                    .accepts_payload(move |_s: &AppState, payload| {
                        payload.is::<crate::app_state::PresetDrag>() || payload.is::<crate::app_state::SetlistPadDrag>()
                    })
                    .on_payload_drop_as::<AppState, crate::app_state::PresetDrag>(move |s, drag, _pt, _tx| {
                        s.dragging_preset = None;

                        if bid_drop.is_empty() {
                            return;
                        }

                        if has_assigned && assigned_id != drag.preset_id {
                            s.ask_confirm(
                                tr("setlist.replacePadPreset"),
                                tr_args(
                                    "setlist.replaceOnPadWith",
                                    &[
                                        ("assignedNameOw", &assigned_name_ow),
                                        ("idx", &(idx + 1)),
                                        ("name", &drag.name),
                                    ],
                                ),
                                tr("common.replace2"),
                                ConfirmAction::OverwriteSetlistPad(
                                    bid_drop.clone(),
                                    idx,
                                    drag.preset_id.clone(),
                                    drag.name.clone(),
                                ),
                            );
                            return;
                        }

                        s.proto.send(
                            "setSetlistSlot",
                            json!({ "setlistId": bid_drop, "index": idx, "presetId": drag.preset_id }),
                        );

                        // Shown at once, as the web UI does; the engine's `setlists` reply confirms it.
                        if let Some(bank) = s.client.ext.setlists.banks.iter_mut().find(|b| b.id == bid_drop) {
                            if bank.slots.len() <= idx {
                                bank.slots.resize(idx + 1, String::new());
                            }

                            bank.slots[idx] = drag.preset_id.clone();
                        }

                        s.client.set_toast(tr_args(
                            "common.onPad",
                            &[("presetName", &drag.name), ("slotIdx", &(idx + 1))],
                        ));
                    })
                    .on_payload_drop_as::<AppState, crate::app_state::SetlistPadDrag>(move |s, drag, _pt, _tx| {
                        s.setlist_dragging_pad = None;

                        if bid_pad_drop.is_empty() || drag.bank_id != bid_pad_drop || drag.from_index == idx {
                            return;
                        }

                        // Onto a pad with a preset the bank's order changes; onto an empty one (the
                        // engine moves only within the slots it has) the preset goes there and the
                        // pad it left is emptied, as the web UI's planPadMove.
                        let Some(bank) = s.client.ext.setlists.banks.iter_mut().find(|b| b.id == bid_pad_drop) else {
                            return;
                        };

                        if bank.slots.get(idx).is_some_and(|p| !p.trim().is_empty()) {
                            s.proto.move_setlist_slot(&bid_pad_drop, drag.from_index, idx);
                            let item = bank.slots.remove(drag.from_index.min(bank.slots.len() - 1));
                            bank.slots.insert(idx.min(bank.slots.len()), item);
                        } else {
                            s.proto.send(
                                "setSetlistSlot",
                                json!({ "setlistId": bid_pad_drop, "index": idx, "presetId": drag.preset_id }),
                            );
                            s.proto.send(
                                "setSetlistSlot",
                                json!({ "setlistId": bid_pad_drop, "index": drag.from_index, "presetId": "" }),
                            );

                            if bank.slots.len() <= idx {
                                bank.slots.resize(idx + 1, String::new());
                            }

                            bank.slots[idx] = drag.preset_id.clone();

                            if let Some(from) = bank.slots.get_mut(drag.from_index) {
                                from.clear();
                            }
                        }

                        s.client.set_toast(tr_args(
                            "setlist.movedToPad",
                            &[("name", &drag.name), ("idx", &(idx + 1))],
                        ));
                    });

                if builder && has_assigned && !bid_pad_drag.is_empty() {
                    let drag_payload = crate::app_state::SetlistPadDrag {
                        bank_id: bid_pad_drag,
                        from_index: idx,
                        preset_id: assigned_id_drag,
                        name: assigned_name_drag,
                    };
                    tile = tile
                        .drag_payload(drag_payload)
                        .on_drag(move |s: &mut AppState, d, _tx| match d.phase {
                            rune::Phase::Down | rune::Phase::Move => s.setlist_dragging_pad = Some(idx),
                            rune::Phase::Up => {
                                if s.setlist_dragging_pad == Some(idx) {
                                    s.setlist_dragging_pad = None;
                                }
                            }
                        });
                }

                if !has_assigned || drop_ready {
                    tile = tile.border_dash(5.0, 4.0);
                }

                let side = if builder {
                    if has_assigned {
                        skinned_button(
                            &format!("sl/clr/{builder}/{idx}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(22.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("setlist.clearPad4"),
                                    tr_args(
                                        "setlist.unassignFromPad",
                                        &[("assignedNameClr", &assigned_name_clr), ("idx", &(idx + 1))],
                                    ),
                                    tr("common.clear"),
                                    ConfirmAction::ClearSetlistPad(bid_clr.clone(), idx),
                                );
                            },
                        )
                    } else {
                        el()
                    }
                } else {
                    let cur_assigned_for_save = assigned_name.clone();
                    skinned_button(
                        &format!("sl/assign/{builder}/{idx}"),
                        theme,
                        &s.assets,
                        ButtonLook::Soft,
                        Some("ui-save"),
                        None,
                        Some(26.0),
                        26.0,
                        12.0,
                        s.client.active_preset_id.is_empty(),
                        move |s| {
                            let pid = s.client.active_preset_id.clone();
                            let pname = s
                                .client
                                .active_preset
                                .as_ref()
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| tr("setlist.currentPreset").to_string());

                            if has_assigned {
                                s.ask_confirm(
                                    tr("setlist.replacePadPreset"),
                                    tr_args(
                                        "setlist.replaceOnPadWith",
                                        &[
                                            ("assignedNameOw", &cur_assigned_for_save),
                                            ("idx", &(idx + 1)),
                                            ("name", &pname),
                                        ],
                                    ),
                                    tr("common.replace2"),
                                    ConfirmAction::OverwriteSetlistPad(bid_set.clone(), idx, pid, pname),
                                );
                            } else {
                                s.proto.send(
                                    "setSetlistSlot",
                                    json!({ "setlistId": bid_set, "index": idx, "presetId": pid }),
                                );
                                s.client.set_toast(tr("setlist.pathSaved"));
                            }
                        },
                    )
                    .help(tr("setlist.saveCurrentPreset"))
                };
                tile = tile
                    .child(
                        el().size(if builder { 18.0 } else { 22.0 }, if builder { 18.0 } else { 22.0 })
                            .center()
                            .radius(5.0)
                            .fill(set_alpha(theme.text(), 0.10))
                            .child(
                                text(format!("{}", idx + 1))
                                    .font(theme.ui_font(10.0, 800.0))
                                    .color(theme.text_secondary()),
                            ),
                    )
                    .child(spacer())
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .center_y()
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(assigned_name)
                                            .font(theme.ui_font(if builder { 12.0 } else { 17.0 }, 400.0))
                                            .color(theme.text())
                                            .truncate(),
                                    )
                                    .child(
                                        text(sub)
                                            .font(theme.ui_font(if builder { 8.5 } else { 9.5 }, 800.0).tracking(0.6))
                                            .color(if is_active { theme.success() } else { theme.text_muted() }),
                                    ),
                            )
                            .child(side),
                    );

                if idx < 8 {
                    tile = crate::ui::widgets::with_midi_learn(
                        tile,
                        format!("setlist.preset{}", idx + 1),
                        tr_args("setlist.setlistPad", &[("idx", &(idx + 1))]),
                    );
                }

                r = r.child(tile);
            }

            grid = grid.child(r);
        }
    } else {
        grid = grid.child(
            col()
                .w_full()
                .py(28.0)
                .gap(6.0)
                .center()
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(tr("setlist.noSetlistSelected"))
                        .font(theme.ui_font(12.5, 700.0))
                        .color(theme.text()),
                )
                .child(
                    text(if builder {
                        tr("setlist.addABankThenDrag")
                    } else {
                        tr("setlist.createASetlistInThe")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_secondary()),
                ),
        );
    }

    let mut panel = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .child(header)
        .child(bank_strip)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(grid),
        );

    // Panel-level drop fallback in Setlist Builder: dropping a preset anywhere on the panel assigns it to the first empty pad.
    if builder && let Some(bank) = active_bank {
        let bid_fb = bank.id.clone();
        let slots_fb = bank.slots.clone();
        let pcnt_fb = pad_count;
        panel = panel
            .accepts_payload(|_s: &AppState, payload| payload.is::<crate::app_state::PresetDrag>())
            .on_payload_drop_as::<AppState, crate::app_state::PresetDrag>(move |s, drag, _pt, _tx| {
                s.dragging_preset = None;
                let first_empty = (0..pcnt_fb).find(|&i| slots_fb.get(i).map(|x| x.trim().is_empty()).unwrap_or(true));

                if let Some(idx) = first_empty {
                    s.proto.send(
                        "setSetlistSlot",
                        json!({ "setlistId": bid_fb, "index": idx, "presetId": drag.preset_id }),
                    );

                    if let Some(b) = s.client.ext.setlists.banks.iter_mut().find(|b| b.id == bid_fb) {
                        if b.slots.len() <= idx {
                            b.slots.resize(idx + 1, String::new());
                        }

                        b.slots[idx] = drag.preset_id.clone();
                    }

                    s.client.set_toast(tr_args(
                        "setlist.assignedToPad",
                        &[("name", &drag.name), ("idx", &(idx + 1))],
                    ));
                } else {
                    s.client.set_toast(tr("setlist.allPadsInThisBank"));
                }
            });
    }

    panel
}
