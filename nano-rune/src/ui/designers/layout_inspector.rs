use super::*;

pub(super) fn build_layout_inspector(s: &AppState, theme: &Theme, align_bar: El, snap_grid: bool) -> El {
    // Context Inspector for selected element (control | overlay | label)
    match (s.layout_designer.selected_kind.as_str(), s.layout_designer.selected_idx) {
        ("overlay", Some(idx)) if idx < s.layout_designer.overlays.len() => {
            let ov = s.layout_designer.overlays[idx].clone();
            let o_len = s.layout_designer.overlays.len();
            fit_row(s, "ld/overlay", || {
                row()
                    .gap(5.0)
                    .center_y()
                    .child(
                        text(tr_args(
                            "app.overlay",
                            &[
                                ("value", &format!("{:.0}", ov.x)),
                                ("value2", &format!("{:.0}", ov.y)),
                                ("width", &format!("{:.0}", ov.width)),
                                ("height", &format!("{:.0}", ov.height)),
                            ],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent()),
                    )
                    .child(skinned_button(
                        "ld/ov-vis",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&tr_args("app.vis", &[("visibilityMode", &ov.visibility_mode)])),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                o.visibility_mode = match o.visibility_mode.as_str() {
                                    "always" => "enabled".to_string(),
                                    "enabled" => "bypassed".to_string(),
                                    _ => "always".to_string(),
                                };
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-bp",
                        theme,
                        &s.assets,
                        if ov.toggle_bypass_on_click {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        narrow_icon("ui-power"),
                        Some(tr("app.clickBypass")),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                o.toggle_bypass_on_click = !o.toggle_bypass_on_click;
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-w+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("W+"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                o.width = (o.width + 16.0).min(4096.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-w-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("W-"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                o.width = (o.width - 16.0).max(16.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-h+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("H+"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                o.height = (o.height + 16.0).min(4096.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-h-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("H-"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                o.height = (o.height - 16.0).max(16.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-up",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↑"),
                        None,
                        20.0,
                        9.0,
                        idx + 1 >= o_len,
                        move |s| {
                            push_ld_undo(s);

                            if idx + 1 < s.layout_designer.overlays.len() {
                                s.layout_designer.overlays.swap(idx, idx + 1);
                                s.layout_designer.selected_idx = Some(idx + 1);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-dn",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↓"),
                        None,
                        20.0,
                        9.0,
                        idx == 0,
                        move |s| {
                            push_ld_undo(s);

                            if idx > 0 {
                                s.layout_designer.overlays.swap(idx, idx - 1);
                                s.layout_designer.selected_idx = Some(idx - 1);
                            }
                        },
                    ))
                    .child(align_bar)
                    .child(spacer())
                    .child(skinned_button(
                        "ld/ov-rm",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.remove")),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if idx < s.layout_designer.overlays.len() {
                                s.layout_designer.overlays.remove(idx);
                            }

                            s.layout_designer.selected_idx = None;
                        },
                    ))
            })
        }
        ("label", Some(idx)) if idx < s.layout_designer.text_labels.len() => {
            let tl = s.layout_designer.text_labels[idx].clone();
            fit_row(s, "ld/label", || {
                row()
                    .gap(5.0)
                    .center_y()
                    .child(
                        text(tr("app.label"))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent()),
                    )
                    .child(
                        row()
                            .w(140.0)
                            .h(24.0)
                            .px(6.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.layout_designer.label_text_edit, theme.ui_font(10.5, 500.0))
                                    .single_line()
                                    .label(tr("app.labelText"))
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.layout_designer.label_text_edit)
                                    .on_submit(move |s: &mut AppState, _| {
                                        commit_label_text(s, idx);
                                    })
                                    .on_focus_lost(move |s: &mut AppState, _| {
                                        commit_label_text(s, idx);
                                    }),
                            ),
                    )
                    .child(skinned_button(
                        "ld/lb-sz-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("A-"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(l) = s.layout_designer.text_labels.get_mut(idx) {
                                l.font_size = (l.font_size - 2.0).max(8.0);
                            }
                        },
                    ))
                    .child(
                        text(format!("{:.0}px", tl.font_size))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.modal_text_secondary()),
                    )
                    .child(skinned_button(
                        "ld/lb-sz+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("A+"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(l) = s.layout_designer.text_labels.get_mut(idx) {
                                l.font_size = (l.font_size + 2.0).min(200.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/lb-b",
                        theme,
                        &s.assets,
                        if tl.bold { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some("B"),
                        None,
                        20.0,
                        9.5,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(l) = s.layout_designer.text_labels.get_mut(idx) {
                                l.bold = !l.bold;
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/lb-al",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&tr_args("app.align2", &[("align", &tl.align)])),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(l) = s.layout_designer.text_labels.get_mut(idx) {
                                l.align = match l.align.as_str() {
                                    "left" => "center".to_string(),
                                    "center" => "right".to_string(),
                                    _ => "left".to_string(),
                                };
                            }
                        },
                    ))
                    .child(align_bar)
                    .child(spacer())
                    .child(skinned_button(
                        "ld/lb-rm",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.remove")),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if idx < s.layout_designer.text_labels.len() {
                                s.layout_designer.text_labels.remove(idx);
                            }

                            s.layout_designer.selected_idx = None;
                        },
                    ))
            })
        }
        (_, Some(idx)) if idx < s.layout_designer.controls.len() => {
            let (pk, x, y, kind) = s.layout_designer.controls[idx].clone();
            let c_len = s.layout_designer.controls.len();
            fit_row(s, "ld/control", || {
                row()
                    .gap(5.0)
                    .center_y()
                    .child(
                        text(format!("{pk} ({:.0}, {:.0})", x, y))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent()),
                    )
                    .child(skinned_button(
                        "ld/type-k",
                        theme,
                        &s.assets,
                        if kind == "knob" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.knob")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer.controls.get_mut(idx) {
                                c.3 = "knob".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/type-s",
                        theme,
                        &s.assets,
                        if kind == "slider" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.slider")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer.controls.get_mut(idx) {
                                c.3 = "slider".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/type-t",
                        theme,
                        &s.assets,
                        if kind == "toggle" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.toggle")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer.controls.get_mut(idx) {
                                c.3 = "toggle".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/type-d",
                        theme,
                        &s.assets,
                        if kind == "dropdown" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.dropdown")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer.controls.get_mut(idx) {
                                c.3 = "dropdown".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/c-zup",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↑"),
                        None,
                        20.0,
                        9.0,
                        idx + 1 >= c_len,
                        move |s| {
                            push_ld_undo(s);

                            if idx + 1 < s.layout_designer.controls.len() {
                                s.layout_designer.controls.swap(idx, idx + 1);
                                s.layout_designer.selected_idx = Some(idx + 1);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/c-zdn",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↓"),
                        None,
                        20.0,
                        9.0,
                        idx == 0,
                        move |s| {
                            push_ld_undo(s);

                            if idx > 0 {
                                s.layout_designer.controls.swap(idx, idx - 1);
                                s.layout_designer.selected_idx = Some(idx - 1);
                            }
                        },
                    ))
                    .child(align_bar)
                    .child(spacer())
                    .child(skinned_button(
                        "ld/rm-ctrl",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.remove")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if idx < s.layout_designer.controls.len() {
                                s.layout_designer.controls.remove(idx);
                            }

                            s.layout_designer.selected_idx = None;
                        },
                    ))
            })
        }
        _ => text(if snap_grid {
            tr("app.dragControlsOverlaysOrLabels")
        } else {
            tr("app.dragElementsFreelyGridSnap")
        })
        .font(theme.ui_font(10.0, 400.0))
        .color(theme.modal_text_muted())
        .w_full()
        .wrap(),
    }
}

/// Gives the label the text typed for it, as one undo step.
fn commit_label_text(s: &mut AppState, idx: usize) {
    let typed = s.layout_designer.label_text_edit.text.clone();

    if s.layout_designer.text_labels.get(idx).is_some_and(|l| l.text != typed) {
        push_ld_undo(s);
        s.layout_designer.text_labels[idx].text = typed;
    }
}
