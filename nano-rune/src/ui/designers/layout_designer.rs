use super::*;

pub fn build_layout_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.layout_designer.open {
        return el();
    }

    let zoom = s.layout_designer.zoom.clamp(0.5, 1.5);
    let raw_w = s.layout_designer.w.clamp(280.0, 900.0);
    let cw = (raw_w * zoom).clamp(200.0, 680.0);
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
            "ld/h-undo",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-undo"),
            None,
            Some(24.0),
            24.0,
            11.0,
            s.layout_designer.undo.is_empty(),
            |s| {
                if let Some(prev) = s.layout_designer.undo.pop() {
                    s.layout_designer.redo.push(s.layout_designer.controls.clone());
                    s.layout_designer.controls = prev;
                }
            },
        ))
        .child(skinned_button(
            "ld/h-redo",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-redo"),
            None,
            Some(24.0),
            24.0,
            11.0,
            s.layout_designer.redo.is_empty(),
            |s| {
                if let Some(next) = s.layout_designer.redo.pop() {
                    s.layout_designer.undo.push(s.layout_designer.controls.clone());
                    s.layout_designer.controls = next;
                }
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
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(1);
                s.layout_designer.id = format!("layout-{ts}");
                s.layout_designer.name = TextEdit::new(tr_args(
                    "common.copy",
                    &[("forkedFrom", &s.layout_designer.name.text.trim())],
                ));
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
    let card = col()
        .key("ld/card")
        .w(s.fit_w(820.0))
        .max_h(s.fit_h((s.viewport[1] - 32.0).max(480.0)))
        .scroll(ScrollSpec::default())
        .padding(16.0)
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
                    Some("8px"),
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
                    s.layout_designer.w <= 280.0,
                    |s| s.layout_designer.w = (s.layout_designer.w - 40.0).max(280.0),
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
                    s.layout_designer.w >= 880.0,
                    |s| s.layout_designer.w = (s.layout_designer.w + 40.0).min(880.0),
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
                    s.layout_designer.h <= 180.0,
                    |s| s.layout_designer.h = (s.layout_designer.h - 20.0).max(180.0),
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
                    s.layout_designer.h >= 520.0,
                    |s| s.layout_designer.h = (s.layout_designer.h + 20.0).min(520.0),
                )),
        )
        .child(img_picker)
        .child(if cw > s.fit_w(820.0) - 32.0 {
            // Wider than the dialog: it scrolls sideways in place of being cut off.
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
                        let lj = build_designer_layout_json(s);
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
                        let lid = s.layout_designer.id.clone();
                        s.proto.import_effect_layout(&lid);
                    },
                ))
                .child({
                    let del_et = s.layout_designer.effect_type.clone();
                    let del_lid = s.layout_designer.id.clone();
                    let del_bid = s.layout_designer.blend_id.clone();
                    let del_nm = s.layout_designer.name.text.clone();
                    let exists_saved = !del_lid.is_empty()
                        && s.client
                            .ext
                            .layout_library
                            .by_effect_type
                            .values()
                            .any(|entries| entries.iter().any(|e| !e.is_factory && e.layout.layout_id == del_lid));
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
                        let lj = build_designer_layout_json(s);
                        let bid_opt = if s.layout_designer.blend_id.is_empty() {
                            None
                        } else {
                            Some(s.layout_designer.blend_id.as_str())
                        };
                        s.layout_designer.save_error.clear();
                        s.layout_designer.saving = true;
                        s.client.ext.layout_save_status = None;
                        s.proto
                            .patch_effect_layout(&s.layout_designer.effect_type, &s.layout_designer.id, bid_opt, lj);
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
