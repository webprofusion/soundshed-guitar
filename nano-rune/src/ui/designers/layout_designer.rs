use super::*;
use crate::layouts::{LAYOUT_HEIGHT_RANGE, LAYOUT_WIDTH_RANGE};

pub fn build_layout_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.layout_designer.open {
        return el();
    }

    let zoom = s.layout_designer.zoom.clamp(0.5, 1.5);
    let cw = s.layout_designer.w * layout_stage::stage_scale(&s.layout_designer);
    let snap_grid = s.layout_designer.snap_grid;
    let (stage_box, align_bar) = layout_stage::build_layout_stage_and_align(s, theme);
    let inspector = layout_inspector::build_layout_inspector(s, theme, align_bar, snap_grid);
    let (add_bar, img_picker) = layout_picker::build_layout_add_and_img_picker(s, theme);
    let title = text(tr("app.customEffectLayoutDesigner"))
        .font(theme.title_font(15.0))
        .color(theme.modal_text());
    let tools = |head: El| {
        head.child(skinned_button(
            "ld/mode-prev",
            theme,
            &s.assets,
            if s.layout_designer.preview {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-play"),
            Some(if s.layout_designer.preview {
                tr("app.livePreview")
            } else {
                tr("common.preview")
            }),
            None,
            24.0,
            9.5,
            false,
            |s| {
                s.layout_designer.preview = !s.layout_designer.preview;
            },
        ))
        .child(skinned_button(
            "ld/z-",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("-"),
            Some(20.0),
            22.0,
            9.5,
            zoom <= 0.5,
            |s| s.layout_designer.zoom = (s.layout_designer.zoom - 0.25).max(0.5),
        ))
        .child(
            text(format!("{:.0}%", zoom * 100.0))
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.modal_text_secondary()),
        )
        .child(skinned_button(
            "ld/z+",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("+"),
            Some(20.0),
            22.0,
            9.5,
            zoom >= 1.5,
            |s| s.layout_designer.zoom = (s.layout_designer.zoom + 0.25).min(1.5),
        ))
        .child(skinned_button(
            "ld/z1",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("1:1"),
            None,
            22.0,
            9.5,
            (zoom - 1.0).abs() < 0.01,
            |s| s.layout_designer.zoom = 1.0,
        ))
        .child(skinned_button(
            "ld/h-undo",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-undo"),
            Some(tr("common.undo")),
            None,
            24.0,
            9.5,
            s.layout_designer.undo.is_empty(),
            |s| {
                step_ld_undo(&mut s.layout_designer, false);
            },
        ))
        .child(skinned_button(
            "ld/h-redo",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-redo"),
            Some(tr("common.redo")),
            None,
            24.0,
            9.5,
            s.layout_designer.redo.is_empty(),
            |s| {
                step_ld_undo(&mut s.layout_designer, true);
            },
        ))
        .child(spacer())
        .child(skinned_button(
            "ld/dup",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-copy"),
            Some(tr("common.duplicate")),
            None,
            24.0,
            9.5,
            false,
            |s| {
                // Named and numbered as new, so saving it cannot replace the layout it came from.
                s.layout_designer.name = TextEdit::new(draft_copy_name(s));
                s.layout_designer.id = crate::layout_rules::new_id("layout");
                s.client.set_toast(tr("app.duplicatedDraftAsNewLayout").to_string());
            },
        ))
        .child(skinned_button(
            "ld/reset",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr("common.reset")),
            None,
            24.0,
            9.5,
            false,
            |s| {
                s.ask_confirm(
                    tr("common.reset"),
                    tr("common.discardUnsavedChanges"),
                    tr("common.reset"),
                    crate::app_state::ConfirmAction::ResetLayoutDesigner,
                );
            },
        ))
    };
    let close = skinned_button(
        "ld/x",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(24.0),
        24.0,
        12.0,
        false,
        request_close_layout_designer,
    );
    let header = if s.is_narrow() {
        let tools = fit_row(s, "ld/head", || tools(row().gap(6.0).center_y()));
        col()
            .w_full()
            .gap(8.0)
            .child(row().w_full().center_y().child(title).child(spacer()).child(close))
            .child(tools)
    } else {
        tools(row().w_full().center_y().gap(6.0).child(title)).child(close)
    };
    let modal_w = s.fit_w(1160.0);
    let three_pane = modal_w >= 860.0;
    // Right pane: Layers list (every control, overlay, and label) + Properties inspector (A2-62)
    let mut layers_list = col().w_full().gap(3.0);

    for (idx, (pk, _, _, kind)) in s.layout_designer.controls.iter().enumerate() {
        let sel = s.layout_designer.selected_kind == "control" && s.layout_designer.selected_idx == Some(idx);
        let disp = control_title(s, pk);
        layers_list = layers_list.child(
            row()
                .key(format!("ld/layer/c/{idx}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(if sel { theme.accent_tint() } else { theme.input() })
                .border(1.0, if sel { theme.accent() } else { theme.modal_border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.layout_designer.selected_kind = "control".to_string();
                    s.layout_designer.selected_idx = Some(idx);
                })
                .child(
                    text(disp)
                        .font(theme.ui_font(10.0, if sel { 700.0 } else { 500.0 }))
                        .color(if sel { theme.accent() } else { theme.modal_text() })
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(kind.as_str())
                        .font(theme.ui_font(8.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
        );
    }

    for (oi, ov) in s.layout_designer.overlays.iter().enumerate() {
        let sel = s.layout_designer.selected_kind == "overlay" && s.layout_designer.selected_idx == Some(oi);
        layers_list = layers_list.child(
            row()
                .key(format!("ld/layer/o/{oi}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(if sel { theme.accent_tint() } else { theme.input() })
                .border(1.0, if sel { theme.accent() } else { theme.modal_border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.layout_designer.selected_kind = "overlay".to_string();
                    s.layout_designer.selected_idx = Some(oi);
                })
                .child(
                    text(format!("{} {}", tr("app.rectOverlay"), oi + 1))
                        .font(theme.ui_font(10.0, if sel { 700.0 } else { 500.0 }))
                        .color(if sel { theme.accent() } else { theme.modal_text() })
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(format!("{:.0}×{:.0}", ov.width, ov.height))
                        .font(theme.ui_font(8.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
        );
    }

    for (li, tl) in s.layout_designer.text_labels.iter().enumerate() {
        let sel = s.layout_designer.selected_kind == "label" && s.layout_designer.selected_idx == Some(li);
        layers_list = layers_list.child(
            row()
                .key(format!("ld/layer/l/{li}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(if sel { theme.accent_tint() } else { theme.input() })
                .border(1.0, if sel { theme.accent() } else { theme.modal_border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.layout_designer.selected_kind = "label".to_string();
                    s.layout_designer.selected_idx = Some(li);

                    if let Some(l) = s.layout_designer.text_labels.get(li) {
                        s.layout_designer.label_text_edit = TextEdit::new(&l.text);
                    }
                })
                .child(
                    text(tl.text.as_str())
                        .font(theme.ui_font(10.0, if sel { 700.0 } else { 500.0 }))
                        .color(if sel { theme.accent() } else { theme.modal_text() })
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }

    let card =
        col()
            .key("ld/card")
            .w(modal_w)
            .h(s.fit_h((s.viewport[1] - 32.0).clamp(520.0, 760.0)))
            .padding(14.0)
            .gap(8.0)
            .radius(12.0)
            .fill(theme.modal_bg())
            .border(1.0, theme.modal_border())
            .shadow(14.0, 36.0, argb(0x99000000))
            .on_press(|_: &mut AppState| {})
            .child(header)
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .flex_wrap()
                    .gap(6.0)
                    .center_y()
                    .child(
                        row()
                            .w(150.0)
                            .h(26.0)
                            .px(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.layout_designer.name, theme.ui_font(11.0, 600.0))
                                    .single_line()
                                    .label(tr("common.layoutName"))
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.layout_designer.name),
                            ),
                    )
                    .child(
                        row()
                            .w(78.0)
                            .h(26.0)
                            .px(6.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.layout_designer.bg_hex, theme.ui_font(10.5, 500.0))
                                    .single_line()
                                    .label(tr("app.bgHex"))
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.layout_designer.bg_hex),
                            ),
                    )
                    .child(
                        row()
                            .w(120.0)
                            .h(26.0)
                            .px(6.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.layout_designer.bg_grad, theme.ui_font(10.0, 400.0))
                                    .single_line()
                                    .label(tr("common.gradient"))
                                    .placeholder(tr("app.gradient111333"), theme.modal_text_muted())
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.layout_designer.bg_grad),
                            ),
                    )
                    .child(skinned_button(
                        "ld/img-lib",
                        theme,
                        &s.assets,
                        if s.layout_designer.img_picker_open {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        Some("ui-folder"),
                        Some(tr("app.images")),
                        None,
                        24.0,
                        9.5,
                        false,
                        |s| {
                            s.layout_designer.img_picker_open = !s.layout_designer.img_picker_open;
                            s.proto.request_layout_images();
                        },
                    ))
                    .child(skinned_button(
                        "ld/shadow",
                        theme,
                        &s.assets,
                        if s.layout_designer.shadow_enabled {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.shadow")),
                        None,
                        24.0,
                        9.5,
                        false,
                        |s| {
                            push_ld_undo(s);
                            s.layout_designer.shadow_enabled = !s.layout_designer.shadow_enabled;
                        },
                    ))
                    .child(skinned_button(
                        "ld/scale-m",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&s.layout_designer.scaling_mode),
                        None,
                        24.0,
                        9.0,
                        false,
                        |s| {
                            push_ld_undo(s);
                            s.layout_designer.scaling_mode = match s.layout_designer.scaling_mode.as_str() {
                                "fit-width" => "fit".to_string(),
                                "fit" => "fixed".to_string(),
                                _ => "fit-width".to_string(),
                            };
                        },
                    ))
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(toggle_switch(
                                "ld/def-ctrl",
                                theme,
                                s.layout_designer.use_default,
                                false,
                                |s| {
                                    push_ld_undo(s);
                                    s.layout_designer.use_default = !s.layout_designer.use_default;
                                },
                            ))
                            .child(
                                text(tr("app.defaultCtrls"))
                                    .font(theme.ui_font(9.5, 500.0))
                                    .color(theme.modal_text_secondary()),
                            ),
                    )
                    .child(skinned_button(
                        "ld/snap",
                        theme,
                        &s.assets,
                        if snap_grid {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("layouts.grid")),
                        None,
                        24.0,
                        9.0,
                        false,
                        |s| {
                            s.layout_designer.snap_grid = !s.layout_designer.snap_grid;
                        },
                    ))
                    .child(
                        text(format!("{:.0}×{:.0}", s.layout_designer.w, s.layout_designer.h))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.modal_text_muted()),
                    )
                    .child(skinned_button(
                        "ld/w-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("W-"),
                        None,
                        20.0,
                        8.5,
                        s.layout_designer.w <= LAYOUT_WIDTH_RANGE.0,
                        |s| {
                            push_ld_undo(s);
                            s.layout_designer.w = (s.layout_designer.w - 40.0).max(LAYOUT_WIDTH_RANGE.0);
                        },
                    ))
                    .child(skinned_button(
                        "ld/w+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("W+"),
                        None,
                        20.0,
                        8.5,
                        s.layout_designer.w >= LAYOUT_WIDTH_RANGE.1,
                        |s| {
                            push_ld_undo(s);
                            s.layout_designer.w = (s.layout_designer.w + 40.0).min(LAYOUT_WIDTH_RANGE.1);
                        },
                    ))
                    .child(skinned_button(
                        "ld/h-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("H-"),
                        None,
                        20.0,
                        8.5,
                        s.layout_designer.h <= LAYOUT_HEIGHT_RANGE.0,
                        |s| {
                            push_ld_undo(s);
                            s.layout_designer.h = (s.layout_designer.h - 20.0).max(LAYOUT_HEIGHT_RANGE.0);
                        },
                    ))
                    .child(skinned_button(
                        "ld/h+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("H+"),
                        None,
                        20.0,
                        8.5,
                        s.layout_designer.h >= LAYOUT_HEIGHT_RANGE.1,
                        |s| {
                            push_ld_undo(s);
                            s.layout_designer.h = (s.layout_designer.h + 20.0).min(LAYOUT_HEIGHT_RANGE.1);
                        },
                    )),
            )
            .child(img_picker)
            .child(if three_pane {
                let left_rail = col()
                    .w(164.0)
                    .h_full()
                    .min_h(0.0)
                    .padding(8.0)
                    .gap(6.0)
                    .radius(8.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .scroll(ScrollSpec::default())
                    .child(
                        text(tr_upper("layouts.add"))
                            .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                            .color(theme.modal_text_muted()),
                    )
                    .child(add_bar);
                let center_canvas = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .min_h(0.0)
                    .center()
                    .radius(8.0)
                    .fill(theme.surface())
                    .border(1.0, theme.modal_border())
                    .scroll(ScrollSpec::default())
                    .child(if cw > modal_w - 460.0 {
                        row()
                            .key("ld/stage-wide")
                            .w_full()
                            .min_w(0.0)
                            .scroll_x()
                            .child(stage_box)
                    } else {
                        stage_box
                    });
                let right_panel = col()
                    .w(260.0)
                    .h_full()
                    .min_h(0.0)
                    .padding(8.0)
                    .gap(8.0)
                    .radius(8.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(tr_upper("common.layers"))
                            .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                            .color(theme.modal_text_muted()),
                    )
                    .child(
                        col()
                            .w_full()
                            .grow(1.0)
                            .min_h(90.0)
                            .scroll(ScrollSpec::default())
                            .child(layers_list),
                    )
                    .child(el().w_full().h(1.0).fill(theme.modal_border()))
                    .child(
                        text(tr_upper("common.properties"))
                            .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                            .color(theme.modal_text_muted()),
                    )
                    .child(
                        col()
                            .w_full()
                            .max_h(210.0)
                            .scroll(ScrollSpec::default())
                            .child(inspector),
                    );
                row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(10.0)
                    .child(left_rail)
                    .child(center_canvas)
                    .child(right_panel)
            } else {
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(8.0)
                    .scroll(ScrollSpec::default())
                    .child(if cw > modal_w - 32.0 {
                        row()
                            .key("ld/stage-scroll")
                            .w_full()
                            .min_w(0.0)
                            .scroll_x()
                            .child(stage_box)
                    } else {
                        el().w_full().center().child(stage_box)
                    })
                    .child(inspector)
                    .child(add_bar)
            })
            .child(if !s.layout_designer.save_error.is_empty() {
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(set_alpha(theme.error(), 0.14))
                    .border(1.0, theme.error())
                    .child(
                        text(tr_args(
                            "common.saveFailed",
                            &[("message", &s.layout_designer.save_error)],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.error()),
                    )
            } else {
                el()
            })
            .child(fit_row(s, "ld/foot", || {
                row()
                    .gap(8.0)
                    .child(skinned_button(
                        "ld/export",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-save"),
                        Some(tr("app.exportZip")),
                        None,
                        28.0,
                        10.5,
                        false,
                        |s| {
                            let lj = designer_layout_json(&s.layout_designer);
                            let safe: String = s
                                .layout_designer
                                .name
                                .text
                                .trim()
                                .chars()
                                .map(|c| {
                                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                        c
                                    } else {
                                        '_'
                                    }
                                })
                                .collect();
                            let stem = if safe.is_empty() { "layout" } else { safe.as_str() };
                            let fname = format!("{stem}.sgfxlayout.zip");
                            s.proto.export_effect_layout(&fname, lj);
                        },
                    ))
                    .child(skinned_button(
                        "ld/import",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("common.import")),
                        None,
                        28.0,
                        10.5,
                        false,
                        |s| {
                            // A new id: the import must not replace the layout being edited.
                            s.proto.import_effect_layout(&crate::layout_rules::new_id("layout"));
                        },
                    ))
                    .child({
                        let del_et = s.layout_designer.effect_type.clone();
                        let del_lid = s.layout_designer.id.clone();
                        let del_bid = s.layout_designer.blend_id.clone();
                        let del_nm = s.layout_designer.name.text.clone();
                        let exists_saved =
                            !del_lid.is_empty()
                                && s.client.ext.layout_library.by_effect_type.values().any(|entries| {
                                    entries.iter().any(|e| !e.is_factory && e.layout.layout_id == del_lid)
                                });
                        skinned_button(
                            "ld/del-lay",
                            theme,
                            &s.assets,
                            ButtonLook::Danger,
                            Some("ui-trash"),
                            Some(tr("common.delete")),
                            None,
                            28.0,
                            10.5,
                            !exists_saved,
                            move |s| {
                                s.layout_designer.open = false;
                                s.ask_confirm(
                                    tr("app.deleteCustomLayout"),
                                    tr_args("common.deleteLayout2", &[("name", &del_nm)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteLayout(
                                        del_et.clone(),
                                        del_lid.clone(),
                                        del_bid.clone(),
                                    ),
                                );
                            },
                        )
                    })
                    .child(spacer())
                    .child(skinned_button(
                        "ld/cancel",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.close")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            request_close_layout_designer(s);
                        },
                    ))
                    .child(skinned_button(
                        "ld/save",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-save"),
                        Some(if s.layout_designer.saving {
                            tr("common.saving")
                        } else {
                            tr("common.saveLayout")
                        }),
                        None,
                        28.0,
                        11.0,
                        s.layout_designer.saving || s.layout_designer.name.text.trim().is_empty(),
                        |s| {
                            let lj = stamped(designer_layout_json(&s.layout_designer), &iso_now());
                            s.layout_designer.save_error.clear();
                            s.layout_designer.saving = true;
                            s.client.ext.layout_save_status = None;
                            // Saved whole: a patch would keep what was removed from the layout.
                            s.proto.save_effect_layout(
                                &s.layout_designer.effect_type,
                                &s.layout_designer.blend_id,
                                &s.layout_designer.id,
                                lj,
                            );
                        },
                    ))
            }));

    el().key("ld/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            request_close_layout_designer(s);
        })
        .child(card)
}

// ── 4. Custom WASM Effect Save / Designer Modal ────────────────────────────────
