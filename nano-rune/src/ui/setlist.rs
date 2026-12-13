#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model::{GUID_MIXER, INPUT_NODE_ID, OUTPUT_NODE_ID, is_splitter_type};
use crate::model_ext::{EffectPadAssignment, SetlistBank};
use crate::theme::{Theme, set_alpha};
use crate::ui::widgets::{ButtonLook, skinned_button};
use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};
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
        "performancePads.assignments",
        serde_json::Value::Object(map),
    );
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

/// Shared Setlist Bank View reused by both Play → Performance Pads (`builder = false`)
/// and Tones → Your Presets → Setlist Builder sidebar (`builder = true`).
pub fn build_setlist_bank_view(s: &AppState, theme: &Theme, builder: bool) -> El {
    let sl = &s.client.ext.setlists;
    let pad_count = sl.pad_count.clamp(4, 8);

    // Resolve active bank index
    let bank_idx = sl
        .banks
        .iter()
        .position(|b| b.id == sl.active_setlist_id)
        .unwrap_or(0);
    let active_bank: Option<&SetlistBank> = sl.banks.get(bank_idx);

    let fx_pads_enabled = s.client.ext.feature_enabled("effectsPerformancePads");
    let effective_effects_mode = !builder && fx_pads_enabled && sl.effects_mode;

    let pad_btn = |cnt: usize| {
        skinned_button(
            &format!("sl/pads/{builder}/{cnt}"),
            theme,
            &s.assets,
            if pad_count == cnt { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(&format!("{cnt}")),
            Some(28.0),
            24.0,
            10.5,
            false,
            move |s| {
                s.client.ext.setlists.pad_count = cnt;
                s.proto.set_app_setting(&mut s.client, "performancePads.padCount", json!(cnt));
            },
        )
    };

    let header = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(text(if builder { "SETLIST BUILDER" } else { "PERFORMANCE PADS" }).font(theme.title_font(if builder { 12.5 } else { 15.0 })).color(theme.text()))
        .child(spacer())
        .child(if !builder && fx_pads_enabled {
            row()
                .gap(4.0)
                .child(skinned_button("sl/mode-sl", theme, &s.assets, if !effective_effects_mode { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Setlist"), None, 24.0, 10.5, false, |s| {
                    s.client.ext.setlists.effects_mode = false;
                    s.proto.set_app_setting(&mut s.client, "performancePads.mode", json!("setlist"));
                }))
                .child(skinned_button("sl/mode-fx", theme, &s.assets, if effective_effects_mode { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Effects"), None, 24.0, 10.5, false, |s| {
                    s.client.ext.setlists.effects_mode = true;
                    s.proto.set_app_setting(&mut s.client, "performancePads.mode", json!("effects"));
                }))
        } else {
            el()
        })
        .child(text("PADS").font(theme.ui_font(9.0, 700.0).tracking(0.6)).color(theme.text_muted()))
        .child(pad_btn(4))
        .child(pad_btn(6))
        .child(pad_btn(8))
        .child(if effective_effects_mode {
            el()
        } else {
            skinned_button(
                &format!("sl/add-bank/{builder}"),
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-plus"),
                Some("Add Bank"),
                None,
                24.0,
                10.5,
                false,
                |s| {
                    let used: std::collections::HashSet<i32> = s
                        .client
                        .ext
                        .setlists
                        .banks
                        .iter()
                        .map(|b| b.bank_number)
                        .collect();
                    let n = (1..).find(|k| !used.contains(k)).unwrap_or(1);
                    s.proto.send("createSetlist", json!({ "name": format!("Bank {n}"), "bank": n }));
                },
            )
        });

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
                    .map(|n| (n.id.clone(), n.node_type.clone(), s.client.node_display_name(n), n.enabled))
                    .collect()
            })
            .unwrap_or_default();

        let saved_for_preset = sl.effect_assignments.get(&active_pid);
        let selected_assign_pad = s.setlist_assign_pad.min(pad_count.saturating_sub(1));

        let cols = if pad_count <= 4 { 2 } else if pad_count == 6 { 3 } else { 4 };
        let mut grid = col().w_full().grow(1.0).gap(10.0);
        for row_i in 0..((pad_count + cols - 1) / cols) {
            let mut r = row().w_full().grow(1.0).gap(10.0);
            for col_i in 0..cols {
                let idx = row_i * cols + col_i;
                if idx >= pad_count {
                    r = r.child(el().grow(1.0).min_w(0.0));
                    continue;
                }
                // Resolve pad target: explicit saved assignment if preset has any saved mappings, else fallback by index
                let resolved: Option<(String, String, bool)> = if let Some(list) = saved_for_preset {
                    list.iter().find(|a| a.pad_index == idx).and_then(|a| {
                        toggleable_nodes
                            .iter()
                            .find(|(nid, _, _, _)| *nid == a.node_id)
                            .or_else(|| {
                                toggleable_nodes
                                    .iter()
                                    .find(|(_, et, _, _)| !a.effect_type.is_empty() && et.eq_ignore_ascii_case(&a.effect_type))
                            })
                            .map(|(nid, _, name, en)| {
                                let lbl = if !a.label.is_empty() { a.label.clone() } else { name.clone() };
                                (nid.clone(), lbl, *en)
                            })
                    })
                } else {
                    toggleable_nodes
                        .get(idx)
                        .map(|(nid, _, name, en)| (nid.clone(), name.clone(), *en))
                };

                let (nid, name, enabled) = resolved
                    .unwrap_or_else(|| (String::new(), "Empty Pad".to_string(), false));
                let has = !nid.is_empty();
                let nid_click = nid.clone();
                let is_target_pad = selected_assign_pad == idx;
                let pid_clr = active_pid.clone();

                r = r.child(
                    col()
                        .key(format!("sl/fxpad/{idx}"))
                        .grow(1.0)
                        .min_w(0.0)
                        .h(120.0)
                        .padding(14.0)
                        .gap(6.0)
                        .justify_between()
                        .radius(12.0)
                        .fill(if has && enabled { theme.accent_tint() } else { theme.card() })
                        .border(
                            if is_target_pad || (has && enabled) { 2.0 } else { 1.0 },
                            if has && enabled {
                                theme.accent()
                            } else if is_target_pad {
                                set_alpha(theme.accent(), 0.65)
                            } else {
                                theme.border()
                            },
                        )
                        .cursor(if has { Cursor::Pointer } else { Cursor::Default })
                        .on_press(move |s: &mut AppState| {
                            s.setlist_assign_pad = idx;
                            if !nid_click.is_empty() {
                                s.proto.set_node_bypassed(&mut s.client, &nid_click, enabled);
                            }
                        })
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(6.0)
                                .child(text(format!("PAD {}", idx + 1)).font(theme.ui_font(10.0, 800.0).tracking(0.8)).color(if is_target_pad { theme.accent() } else { theme.text_muted() }))
                                .child(spacer())
                                .child(text(if !has { "—" } else if enabled { "ON" } else { "BYPASSED" }).font(theme.ui_font(10.0, 700.0)).color(if !has { theme.text_muted() } else if enabled { theme.success() } else { theme.error() }))
                                .child(skinned_button(
                                    &format!("sl/fxpad-sel/{idx}"),
                                    theme,
                                    &s.assets,
                                    if is_target_pad { ButtonLook::Active } else { ButtonLook::Tool },
                                    Some("ui-pencil"),
                                    None,
                                    Some(22.0),
                                    22.0,
                                    10.0,
                                    false,
                                    move |s| s.setlist_assign_pad = idx,
                                ))
                                .child(skinned_button(
                                    &format!("sl/fxpad-clr/{idx}"),
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    Some("ui-close"),
                                    None,
                                    Some(22.0),
                                    22.0,
                                    10.0,
                                    !has,
                                    move |s| {
                                        if pid_clr.is_empty() {
                                            return;
                                        }
                                        // Materialize defaults first if no explicit map yet
                                        if !s.client.ext.setlists.effect_assignments.contains_key(&pid_clr) {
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
                                            s.client.ext.setlists.effect_assignments.insert(pid_clr.clone(), defaults);
                                        }
                                        if let Some(list) = s.client.ext.setlists.effect_assignments.get_mut(&pid_clr) {
                                            list.retain(|a| a.pad_index != idx);
                                        }
                                        persist_effect_assignments(s);
                                    },
                                )),
                        )
                        .child(text(name).font(theme.title_font(16.0)).color(if has { theme.text() } else { theme.text_muted() }).truncate()),
                );
            }
            grid = grid.child(r);
        }

        // Effect Assignment Bar for the selected pad (persisted per preset in performancePads.assignments)
        let mut node_chips = row().gap(6.0).wrap().grow(1.0);
        for (nid, etype, nname, _) in &toggleable_nodes {
            let nid_c = nid.clone();
            let et_c = etype.clone();
            let nm_c = nname.clone();
            let pid_c = active_pid.clone();
            let assigned_here = saved_for_preset
                .and_then(|l| l.iter().find(|a| a.pad_index == selected_assign_pad))
                .is_some_and(|a| a.node_id == *nid);
            node_chips = node_chips.child(skinned_button(
                &format!("sl/fxassign/{selected_assign_pad}/{nid}"),
                theme,
                &s.assets,
                if assigned_here { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(nname.as_str()),
                None,
                24.0,
                10.5,
                pid_c.is_empty(),
                move |s| {
                    let list = s
                        .client
                        .ext
                        .setlists
                        .effect_assignments
                        .entry(pid_c.clone())
                        .or_default();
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
                        text(format!("ASSIGN EFFECT TO PAD {} (FOR CURRENT PRESET)", selected_assign_pad + 1))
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
                        Some("Auto-Fill from Chain"),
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
                text("No toggleable effects in the active preset.").font(theme.ui_font(11.0, 500.0)).color(theme.text_muted())
            } else {
                node_chips
            });

        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(12.0)
            .child(header)
            .child(assign_bar)
            .child(grid);
    }

    // Bank Strip (Prev | Current + inline Edit/Delete | Next)
    let bank_strip = if let Some(bank) = active_bank {
        let prev_id = if bank_idx > 0 { Some(sl.banks[bank_idx - 1].id.clone()) } else { None };
        let next_id = sl.banks.get(bank_idx + 1).map(|b| b.id.clone());
        let bid_save = bank.id.clone();
        let bid_del = bank.id.clone();
        let bname_init = bank.name.clone();

        row()
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(skinned_button(&format!("sl/prev/{builder}"), theme, &s.assets, ButtonLook::Soft, Some("ui-prev"), None, Some(28.0), 28.0, 14.0, prev_id.is_none(), move |s| {
                if let Some(id) = &prev_id {
                    s.proto.send("selectSetlist", json!({ "setlistId": id }));
                }
            }))
            .child(if s.setlist_editing_bank {
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(6.0)
                    .center_y()
                    .child(
                        row()
                            .grow(1.0)
                            .h(26.0)
                            .px(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.accent())
                            .child(
                                text_input(&s.setlist_bank_name_edit, theme.ui_font(12.0, 600.0))
                                    .label("Bank name")
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.setlist_bank_name_edit),
                            ),
                    )
                    .child(skinned_button("sl/bsave", theme, &s.assets, ButtonLook::Primary, Some("ui-check"), None, Some(24.0), 24.0, 11.0, false, move |s| {
                        let name = s.setlist_bank_name_edit.text.trim().to_string();
                        if !name.is_empty() {
                            s.proto.send("updateSetlist", json!({ "setlistId": bid_save, "name": name }));
                        }
                        s.setlist_editing_bank = false;
                    }))
                    .child(skinned_button("sl/bdel", theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 11.0, false, move |s| {
                        s.proto.send("deleteSetlist", json!({ "setlistId": bid_del }));
                        s.setlist_editing_bank = false;
                    }))
            } else {
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .center_y()
                    .gap(8.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(text(format!("BANK {} · {}", bank_idx + 1, bank.name)).font(theme.title_font(13.5)).color(theme.text()).truncate())
                            .child(text(format!("{} / {} banks", bank_idx + 1, sl.banks.len())).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
                    )
                    .child(skinned_button(&format!("sl/bedit/{builder}"), theme, &s.assets, ButtonLook::Tool, Some("ui-pencil"), None, Some(24.0), 24.0, 11.0, false, move |s| {
                        s.setlist_editing_bank = true;
                        s.setlist_bank_name_edit = rune::TextEdit::new(&bname_init);
                    }))
            })
            .child(skinned_button(&format!("sl/next/{builder}"), theme, &s.assets, ButtonLook::Soft, Some("ui-next"), None, Some(28.0), 28.0, 14.0, next_id.is_none(), move |s| {
                if let Some(id) = &next_id {
                    s.proto.send("selectSetlist", json!({ "setlistId": id }));
                }
            }))
    } else {
        row()
            .w_full()
            .padding(12.0)
            .center_y()
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(text("No setlist banks yet. Click '+ Add Bank' to create your first stage bank.").font(theme.ui_font(11.5, 500.0)).color(theme.text_muted()))
    };

    // Pad Grid (4 / 6 / 8 stage pads)
    let cols = if builder { 2 } else if pad_count <= 4 { 2 } else if pad_count == 6 { 3 } else { 4 };
    let pad_h = if builder { 74.0 } else { 132.0 };
    let mut grid = col().w_full().grow(1.0).min_h(0.0).gap(10.0);
    for row_i in 0..((pad_count + cols - 1) / cols) {
        let mut r = row().w_full().gap(10.0);
        for col_i in 0..cols {
            let idx = row_i * cols + col_i;
            if idx >= pad_count {
                r = r.child(el().grow(1.0).min_w(0.0));
                continue;
            }
            let assigned_id = active_bank
                .and_then(|b| b.slots.get(idx))
                .cloned()
                .unwrap_or_default();
            let assigned_name = if assigned_id.is_empty() {
                "Empty Pad".to_string()
            } else {
                s.client
                    .find_preset_summary(&assigned_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| assigned_id.clone())
            };
            let is_active = (sl.cursor_index >= 0 && sl.cursor_index as usize == idx)
                || (!assigned_id.is_empty() && assigned_id == s.client.active_preset_id);
            let bid_set = active_bank.map(|b| b.id.clone()).unwrap_or_default();
            let bid_clr = bid_set.clone();
            let has_bank = active_bank.is_some();

            r = r.child(
                col()
                    .key(format!("sl/pad/{builder}/{idx}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(pad_h)
                    .padding(if builder { 8.0 } else { 14.0 })
                    .gap(6.0)
                    .justify_between()
                    .radius(10.0)
                    .fill(if is_active { theme.accent_tint() } else { theme.card() })
                    .border(if is_active { 2.0 } else { 1.0 }, if is_active { theme.accent() } else { theme.border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if !assigned_id.is_empty() {
                            s.client.ext.setlists.cursor_index = idx as i32;
                            s.proto.send("setSetlistCursor", json!({ "cursorIndex": idx }));
                        }
                    })
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(4.0)
                            .child(
                                el().px(6.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .fill(if is_active { theme.accent() } else { set_alpha(theme.text(), 0.08) })
                                    .child(text(format!("{}", idx + 1)).font(theme.ui_font(10.0, 800.0)).color(if is_active { theme.on_accent() } else { theme.text_secondary() })),
                            )
                            .child(spacer())
                            .child(skinned_button(&format!("sl/assign/{builder}/{idx}"), theme, &s.assets, ButtonLook::Tool, Some("ui-save"), if builder { None } else { Some("Assign") }, if builder { Some(22.0) } else { None }, 22.0, 10.0, !has_bank || s.client.active_preset_id.is_empty(), move |s| {
                                let pid = s.client.active_preset_id.clone();
                                s.proto.send("setSetlistSlot", json!({ "setlistId": bid_set, "index": idx, "presetId": pid }));
                            }))
                            .child(skinned_button(&format!("sl/clr/{builder}/{idx}"), theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(22.0), 22.0, 10.0, !has_bank, move |s| {
                                s.proto.send("setSetlistSlot", json!({ "setlistId": bid_clr, "index": idx, "presetId": "" }));
                            })),
                    )
                    .child(
                        text(assigned_name)
                            .font(theme.title_font(if builder { 12.0 } else { 16.0 }))
                            .color(if is_active { theme.accent() } else { theme.text() })
                            .truncate(),
                    ),
            );
        }
        grid = grid.child(r);
    }

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .child(header)
        .child(bank_strip)
        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(grid))
}
