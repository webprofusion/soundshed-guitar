use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem, PendingPresetAction};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{GUID_MIXER, INPUT_NODE_ID, OUTPUT_NODE_ID, is_splitter_type};
use crate::model_ext::{EffectPadAssignment, SETLIST_PAD_COUNTS, SetlistBank};
use crate::theme::{Theme, mix, set_alpha};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::setlist_rows::{BAR_H, PadFace, build_bar_actions, build_setlist_stage};
use crate::ui::widgets::{ButtonLook, dropdown, icon_dropdown, skinned_button};
use rune::{Color, Cursor, El, Key, Shape, canvas, col, el, row, spacer, text, text_input};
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
        .padding(if s.is_wide() { 12.0 } else { 8.0 })
        .child(build_setlist_bank_view(s, theme, false))
}

/// A bank in the builder's list: its number, then its name.
fn bank_label(bank: &SetlistBank) -> String {
    format!(
        "{} · {}",
        tr_args("common.bank", &[("bank", &bank.bank_number)]),
        bank.name
    )
}

/// Adds a bank under the first free number and opens its name editor. The engine takes the id
/// given here and makes the bank current, so the editor opens on it, not on the bank shown now.
pub(super) fn add_bank_and_name_it(s: &mut AppState) {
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
    // Under the list, in a small window, the panel scrolls as a whole: its pads alone would have no room.
    let phone = s.is_phone();
    let whole = close_btn.is_some() || (builder && phone);
    let sl = &s.client.ext.setlists;
    let pad_count = sl.pads_shown();

    // Resolve active bank index
    let bank_idx = sl.banks.iter().position(|b| b.id == sl.active_setlist_id).unwrap_or(0);
    let active_bank: Option<&SetlistBank> = sl.banks.get(bank_idx);

    let fx_pads_enabled = s.client.ext.feature_enabled("effectsPerformancePads");
    let effective_effects_mode = !builder && fx_pads_enabled && sl.effects_mode;

    let pad_counts = || {
        SETLIST_PAD_COUNTS
            .iter()
            .map(|c| DropdownItem::new(format!("{c}"), *c == pad_count))
    };
    let header = if builder {
        // The pad count as the WebView's PADS select.
        let pads_dd = dropdown(
            "sl/pads-dd",
            s,
            theme,
            &format!("{pad_count}"),
            Some(56.0),
            28.0,
            pad_counts().collect(),
            |s, i| {
                if let Some(&count) = SETLIST_PAD_COUNTS.get(i) {
                    s.proto.set_pad_count(&mut s.client, count);
                }
            },
        )
        .help(tr("setlist.pads"));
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
                .map(bank_label)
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
                    .map(|(i, b)| DropdownItem::new(bank_label(b), i == bank_idx))
                    .collect(),
                move |s, i| {
                    if let Some(id) = bank_ids.get(i) {
                        s.proto.select_setlist(id);
                    }
                },
            )
            .help(tr("setlist.selectBank"))
        } else {
            el()
        };
        let title = (!phone).then(|| {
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
                .children(close_btn)
        });
        let hint = (!phone).then(|| {
            text(tr("setlist.dragPresetsFromTheList"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary())
                .wrap()
        });
        // On a phone the panel is one line of these over the setlist: its button in the page's bar
        // names it, and closes it.
        let (beside_title, beside_pads) = if phone {
            (None, Some(add_bank_pill))
        } else {
            (Some(add_bank_pill), None)
        };
        col()
            .w_full()
            .gap(8.0)
            .children(title.map(|t| t.children(beside_title)))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .children(beside_pads)
                    .child(bank_jump_dd)
                    .child(spacer())
                    .children((!phone).then(|| {
                        text(tr_upper("setlist.pads"))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                            .color(theme.text())
                    }))
                    .child(pads_dd),
            )
            .children(hint)
    } else {
        // performancePads.ts renderHeader: the setlist | Setlist/Effects | the options menu.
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
        let mut controls = Vec::new();

        if effective_effects_mode {
            controls.push(skinned_button(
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
            ));
        }

        if fx_pads_enabled {
            controls.push(
                row()
                    .gap(4.0)
                    .child(mode_btn(
                        "sl/mode-sl",
                        tr("common.setlist"),
                        !effective_effects_mode,
                        false,
                    ))
                    .child(mode_btn(
                        "sl/mode-fx",
                        tr("common.effects"),
                        effective_effects_mode,
                        true,
                    )),
            );
        }

        if !effective_effects_mode && !s.setlist_bank_editor_open() {
            controls.extend(build_bar_actions(s, theme));
        }

        // What is set once and then left alone: how many pads a setlist shows. Not while the name is typed.
        if effective_effects_mode || !s.setlist_bank_editor_open() {
            let mut items = vec![DropdownItem::header(tr("setlist.padsPerBank"))];
            items.extend(pad_counts());
            controls.push(
                icon_dropdown("sl/options", s, theme, "ui-more", BAR_H, BAR_H, 14.0, items, |s, i| {
                    // The heading is the first line.
                    if let Some(&count) = i.checked_sub(1).and_then(|i| SETLIST_PAD_COUNTS.get(i)) {
                        s.proto.set_pad_count(&mut s.client, count);
                    }
                })
                .label(tr("common.options"))
                .help(tr("common.options")),
            );
        }

        if !effective_effects_mode {
            return build_setlist_stage(s, theme, controls);
        }

        row().w_full().center_y().gap(8.0).child(spacer()).children(controls)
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
            .pr(SCROLL_BAR_W)
            .scroll_with_bar(theme);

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
    let strip_h = if phone { 50.0 } else { 64.0 };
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
            .w(52.0)
            .min_w(52.0)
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
            .help(label)
    };

    let current_card = if let Some(bank) = active_bank {
        let bid_save = bank.id.clone();
        let bid_del = bank.id.clone();
        let bname_init = bank.name.clone();
        let bid_edit = bank.id.clone();
        let bname_del = bank.name.clone();
        let filled = bank.slots.iter().filter(|x| !x.trim().is_empty()).count();
        let summary = if filled > 0 {
            tr_args("mixer.presets", &[("count", &filled)])
        } else {
            tr("setlist.dragPresetsOntoThePads").to_string()
        };
        let card = col()
            .grow(1.0)
            .min_w(0.0)
            .h(strip_h)
            .px(12.0)
            .gap(2.0)
            .center()
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border());

        if s.setlist_editing_bank.as_deref() == Some(bank.id.as_str()) {
            card.h(strip_h.max(86.0))
                .gap(5.0)
                .child(
                    row().w_full().child(
                        text(tr_upper("common.name"))
                            .font(theme.ui_font(10.0, 800.0).tracking(0.6))
                            .color(theme.text_secondary()),
                    ),
                )
                .child(bank_name_input(s, theme, &bank.id).h(26.0).w_full())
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
                            move |s| rename_bank(s, &bid_save),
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
                                    tr("setlist.deleteSetlist"),
                                    tr_args("common.deleteLayoutThisCannotBe", &[("name", &bname_del)]),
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
                    .font(theme.title_font(13.0))
                    .color(theme.text())
                    .truncate(),
            )
            .children((!phone).then(|| {
                text(summary)
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_muted())
                    .truncate()
            }))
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
                text(tr_upper("common.setlist"))
                    .font(theme.ui_font(10.0, 800.0).tracking(0.8))
                    .color(theme.accent()),
            )
            .child(
                text(tr("setlist.noSetlistSelected"))
                    .font(theme.title_font(15.0))
                    .color(theme.text()),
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

    // The builder's pads, two to a row.
    let cols = 2;
    let face = PadFace { w: 180.0, h: 84.0 };
    // As tall as its pads: free to shrink, it would leave nothing to scroll.
    let mut grid = col().w_full().grow(1.0).gap(10.0);

    if let Some(bank) = active_bank {
        for row_i in 0..pad_count.div_ceil(cols) {
            let tiles = (row_i * cols..(row_i + 1) * cols)
                .map(|idx| pad_tile(s, theme, true, bank, idx, face).grow(1.0).min_w(0.0).h_full());
            let r = row().w_full().gap(10.0).h(face.h).children(tiles);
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
                    text(tr("setlist.addABankThenDrag"))
                        .font(theme.ui_font(11.5, 400.0))
                        .color(theme.text_secondary()),
                ),
        );
    }

    let panel = col().w_full().gap(10.0).child(header).child(bank_strip);
    let panel = if whole {
        panel.child(grid)
    } else {
        panel.grow(1.0).min_h(0.0).child(
            col()
                .key("sl/pads-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .child(grid),
        )
    };

    // A preset dropped beside the pads goes on the first empty one.
    panel
        .accepts_payload(|_s: &AppState, payload| payload.is::<crate::app_state::PresetDrag>())
        .on_payload_drop_as::<AppState, crate::app_state::PresetDrag>(|s, drag, _pt, _tx| {
            s.dragging_preset = None;
            s.add_preset_to_bank(&drag.preset_id);
        })
}

/// One of a setlist's pads: its number and its preset, with a button to clear it in the builder and
/// to put the current preset on it on the Setlist page.
pub(super) fn pad_tile(
    s: &AppState,
    theme: &Theme,
    builder: bool,
    bank: &SetlistBank,
    idx: usize,
    face: PadFace,
) -> El {
    let assigned_id = bank.slots.get(idx).cloned().unwrap_or_default();
    let has_assigned = !assigned_id.trim().is_empty();
    let assigned_name = if has_assigned {
        s.client
            .find_preset_summary(&assigned_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| assigned_id.clone())
    } else {
        tr("common.empty").to_string()
    };
    let cursor = s.client.ext.setlists.cursor_index.max(0) as usize;
    let is_active = idx == cursor && has_assigned;
    let sub = if is_active {
        tr_upper("common.current").to_string()
    } else if !has_assigned {
        s.preset_for_empty_pad()
            .map_or_else(String::new, |p| tr_args("setlist.pressToAdd", &[("preset", &p.name)]))
    } else if builder {
        tr_upper("setlist.dragToMove").to_string()
    } else {
        tr_upper("setlist.tapToLoad").to_string()
    };
    let bid_clr = bank.id.clone();
    let bid_pad_drop = bank.id.clone();
    let bid_pad_drag = bank.id.clone();
    let drop_ready = s.dragging_preset.is_some() || s.setlist_dragging_pad.is_some();
    let hover_key = format!("sl/pad/{builder}/{idx}");
    let drop_here = drop_ready && s.drag_hover_target.as_deref() == Some(hover_key.as_str());
    let assigned_name_drag = assigned_name.clone();
    let assigned_id_drag = assigned_id.clone();
    let ring = if drop_here {
        theme.accent()
    } else if is_active {
        theme.success()
    } else if drop_ready {
        theme.accent()
    } else if has_assigned {
        theme.border_medium()
    } else {
        set_alpha(theme.text(), 0.55)
    };

    let mut tile = col()
        .key(hover_key.clone())
        .padding(8.0)
        .gap(4.0)
        .radius(14.0)
        .clip_rounded(14.0)
        .hover_group()
        .gradient(
            if is_active {
                mix(theme.elevated(), theme.success(), 0.34)
            } else {
                theme.card()
            },
            if is_active {
                mix(theme.card(), theme.success(), 0.16)
            } else {
                theme.card()
            },
        )
        .border(
            if drop_here {
                3.0
            } else if is_active || drop_ready {
                2.0
            } else {
                1.5
            },
            ring,
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            if has_assigned {
                s.request_preset_action(PendingPresetAction::SelectSetlistCursor(idx));
            } else {
                s.play_setlist_pad(idx);
            }
        })
        // Accept both preset cards from the browser and pad-to-pad drag moves.
        .accepts_payload(move |_s: &AppState, payload| {
            payload.is::<crate::app_state::PresetDrag>() || payload.is::<crate::app_state::SetlistPadDrag>()
        })
        .on_payload_hover(move |s: &mut AppState, hover, _tx| {
            if !hover.left() {
                s.drag_hover_target = Some(hover_key.clone());
            } else if s.drag_hover_target.as_ref() == Some(&hover_key) {
                s.drag_hover_target = None;
            }
        })
        .on_payload_drop_as::<AppState, crate::app_state::PresetDrag>(move |s, drag, _pt, _tx| {
            s.drag_hover_target = None;
            s.dragging_preset = None;
            s.assign_preset_to_pad(idx, &drag.preset_id);
        })
        .on_payload_drop_as::<AppState, crate::app_state::SetlistPadDrag>(move |s, drag, _pt, _tx| {
            s.drag_hover_target = None;
            s.setlist_dragging_pad = None;

            if bid_pad_drop.is_empty() || drag.bank_id != bid_pad_drop || drag.from_index == idx {
                return;
            }

            if !builder {
                s.swap_setlist_pads(&bid_pad_drop, drag.from_index, idx);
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
        });

    if has_assigned && !bid_pad_drag.is_empty() {
        let drag_payload = crate::app_state::SetlistPadDrag {
            bank_id: bid_pad_drag,
            from_index: idx,
            preset_id: assigned_id_drag,
            name: assigned_name_drag.clone(),
        };
        tile = tile
            .drag_payload(drag_payload)
            .drag_preview_label(assigned_name_drag)
            .on_payload_drag_start(move |s: &mut AppState, _p, _tx| s.setlist_dragging_pad = Some(idx))
            .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                s.setlist_dragging_pad = None;
                s.drag_hover_target = None;
            });
    }

    if !has_assigned || drop_ready {
        tile = tile.border_dash(5.0, 4.0);
    }

    let side = has_assigned.then(|| {
        if builder {
            el().key(format!("sl/clr/{builder}/{idx}"))
                .role("button")
                .label(tr_args("setlist.clearPad2", &[("padIndex", &(idx + 1))]))
                .focusable(true)
                .size(24.0, 24.0)
                .center()
                .radius(12.0)
                .fill(set_alpha(theme.bg(), 0.8))
                .border(1.0, theme.border_medium())
                .hover_fill(theme.accent())
                .cursor(Cursor::Pointer)
                .group_opacity(0.0, 1.0)
                .help(tr("setlist.clearPad3"))
                .on_press(move |s: &mut AppState| s.clear_pad(&bid_clr, idx))
                .child(crate::ui::widgets::icon_el(&s.assets, "ui-close", 12.0, theme.text()))
        } else {
            // Held, it takes the current preset; a short press plays the pad (`performancePads.ts`).
            el().key(format!("sl/assign/{builder}/{idx}"))
                .role("button")
                .label(tr_args("setlist.applyCurrentPresetToPad", &[("padIndex", &(idx + 1))]))
                .focusable(true)
                .size(28.0, 28.0)
                .center()
                .radius(14.0)
                .fill(crate::theme::mix(theme.bg(), theme.accent(), 0.22))
                .border(1.0, set_alpha(theme.accent(), 0.62))
                .hover_fill(theme.accent())
                .cursor(Cursor::Pointer)
                .help(tr("setlist.applyCurrentPreset"))
                .on_press(move |s: &mut AppState| s.tap_pad_save(idx))
                .on_long_press(move |s: &mut AppState, _p, _tx| s.assign_active_preset_to_pad(idx))
                .child(crate::ui::widgets::icon_el(
                    &s.assets,
                    "ui-pad-save",
                    14.0,
                    theme.text(),
                ))
        }
    });
    let sub_font = if has_assigned {
        theme.ui_font(11.0, 800.0).tracking(0.6)
    } else {
        theme.ui_font(11.5, 500.0)
    };
    let name_size = if builder { 14.5 } else { face.name_size() };
    let number = el()
        .w(28.0)
        .h(20.0)
        .center()
        .radius(10.0)
        .fill(set_alpha(theme.text(), 0.08))
        .child(
            text(format!("{}", idx + 1))
                .font(theme.ui_font(11.0, 900.0))
                .color(theme.text_secondary()),
        );
    let name = text(assigned_name)
        .font(theme.ui_font(name_size, 500.0))
        .color(theme.text());
    let name = if builder {
        name.truncate()
    } else {
        name.wrap().max_lines(face.name_lines())
    };

    // The builder's are always tall enough for two lines.
    if face.one_line() {
        tile = tile.child(
            row()
                .w_full()
                .h_full()
                .center_y()
                .gap(8.0)
                .child(number)
                .child(el().grow(1.0).w(0.0).min_w(0.0).child(name.w_full()))
                .children(side),
        );
    } else {
        tile = tile
            .child(
                row()
                    .w_full()
                    .h(24.0)
                    .center_y()
                    .child(number)
                    .child(spacer())
                    .children(side),
            )
            .child(spacer())
            .child(name.w_full())
            .children((builder || face.has_sub()).then(|| {
                text(sub).truncate().font(sub_font).color(if is_active {
                    mix(theme.success(), Color::WHITE, 0.16)
                } else {
                    theme.text_secondary()
                })
            }));
    }

    if idx < 8 {
        tile = crate::ui::widgets::with_midi_learn(
            tile,
            format!("setlist.preset{}", idx + 1),
            tr_args("setlist.setlistPad", &[("idx", &(idx + 1))]),
        );
    }

    tile
}

/// The field for a setlist's name: Enter keeps it, Escape leaves it as it was.
pub(super) fn bank_name_input(s: &AppState, theme: &Theme, bank_id: &str) -> El {
    let id = bank_id.to_string();
    row()
        .px(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.accent())
        .child(
            text_input(&s.setlist_bank_name_edit, theme.ui_font(12.0, 600.0))
                .single_line()
                .label(tr("setlist.bankName"))
                .help(tr("setlist.bankName"))
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .on_edit(|s: &mut AppState| &mut s.setlist_bank_name_edit)
                .on_submit(move |s: &mut AppState, _tx| rename_bank(s, &id))
                .on_input_key(|s: &mut AppState, ev, _tx| {
                    if ev.key == Key::Escape {
                        s.setlist_editing_bank = None;
                        true
                    } else {
                        false
                    }
                }),
        )
}

/// Keeps the name typed for a setlist, unless it is empty, and closes the field.
pub(super) fn rename_bank(s: &mut AppState, bank_id: &str) {
    let name = s.setlist_bank_name_edit.text.trim().to_string();

    if !name.is_empty() {
        s.proto
            .send("updateSetlist", json!({ "setlistId": bank_id, "name": name }));
    }

    s.setlist_editing_bank = None;
}
