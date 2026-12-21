use super::*;

pub(super) fn build_layout_stage_and_align(s: &AppState, theme: &Theme) -> (El, El) {
    let bg_col = crate::ui::layout_view::parse_css_color(s.layout_designer.bg_hex.text.trim())
        .unwrap_or_else(|| theme.surface());
    let zoom = s.layout_designer.zoom.clamp(0.5, 1.5);
    let raw_w = s.layout_designer.w.clamp(280.0, 900.0);
    let raw_h = s.layout_designer.h.clamp(180.0, 520.0);
    let cw = (raw_w * zoom).clamp(200.0, 680.0);
    let ch = (raw_h * zoom).clamp(130.0, 340.0);
    let eff_scale = (cw / raw_w).min(ch / raw_h);
    let snap_grid = s.layout_designer.snap_grid;

    let stage_box = if s.layout_designer.preview {
        // Live Control Preview: render real interactive layout view using the current draft JSON
        let draft_json = build_designer_layout_json(s);
        let parsed = crate::layouts::parse_layout_library(&json!({
            "byEffectType": {
                "preview": [{ "layoutId": s.layout_designer.id, "layout": draft_json }]
            }
        }));
        let preview_layout = parsed
            .by_effect_type
            .get("preview")
            .and_then(|v| v.first())
            .map(|e| e.layout.clone());
        let target_node = s.client.active_preset.as_ref().and_then(|p| {
            p.graph
                .find_node(&s.selected_node_id)
                .filter(|n| n.node_type.eq_ignore_ascii_case(&s.layout_designer.effect_type))
                .or_else(|| {
                    p.graph
                        .nodes
                        .iter()
                        .find(|n| n.node_type.eq_ignore_ascii_case(&s.layout_designer.effect_type))
                })
        });

        if let (Some(lay), Some(node), Some(info)) = (
            preview_layout,
            target_node,
            s.client.find_effect_type(&s.layout_designer.effect_type),
        ) {
            crate::ui::layout_view::build_custom_layout_view(s, node, info, &lay, cw, theme, None)
        } else {
            el().size(cw, ch)
                .center()
                .radius(10.0)
                .fill(bg_col)
                .border(1.5, theme.modal_border())
                .child(
                    text(tr("app.addThisEffectToThe"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_muted()),
                )
        }
    } else {
        let mut stage = el()
            .key("ld/canvas")
            .size(cw, ch)
            .radius(10.0)
            .clip_rounded(10.0)
            .fill(bg_col)
            .border(1.5, theme.modal_border());

        // Optional gradient layer preview
        let grad_raw = s.layout_designer.bg_grad.text.trim();

        if !grad_raw.is_empty() {
            let mut found = Vec::new();

            for tok in grad_raw.split([',', '(', ')', ' ']) {
                if let Some(c) = crate::ui::layout_view::parse_css_color(tok) {
                    found.push(c);
                }
            }

            if found.len() >= 2 {
                stage = stage.child(
                    el().absolute(0.0, 0.0)
                        .size(cw, ch)
                        .gradient(set_alpha(found[0], 0.85), set_alpha(found[1], 0.85)),
                );
            }
        }

        if !s.layout_designer.bg_image_id.is_empty()
            && let Some(path) = s.proto.resolve_layout_image(&s.layout_designer.bg_image_id)
            && let Some(px) = s.assets.image_abs_sized(&path, cw.max(ch))
        {
            stage = stage.child(el().absolute(0.0, 0.0).size(cw, ch).pixels_fit(&px, SurfaceFit::Fill));
        }

        // Overlays (draggable)
        for (oi, ov) in s.layout_designer.overlays.iter().enumerate() {
            let sel = s.layout_designer.selected_kind == "overlay" && s.layout_designer.selected_idx == Some(oi);
            let orig_x = ov.x;
            let orig_y = ov.y;
            let ow = (ov.width * eff_scale).max(16.0);
            let oh = (ov.height * eff_scale).max(16.0);
            let fill_c = crate::ui::layout_view::parse_css_color(&ov.background_color)
                .map(|c| set_alpha(c, ov.background_opacity.clamp(0.12, 1.0)))
                .unwrap_or_else(|| set_alpha(theme.info_col(), 0.25));
            let mut ov_el = el()
                .key(format!("ld/ov/{oi}"))
                .absolute(
                    (ov.x * eff_scale).clamp(0.0, (cw - ow).max(0.0)),
                    (ov.y * eff_scale).clamp(0.0, (ch - oh).max(0.0)),
                )
                .size(ow, oh)
                .radius(ov.border_radius * eff_scale)
                .fill(fill_c)
                .border(
                    if sel { 2.0 } else { 1.0 },
                    if sel {
                        theme.accent()
                    } else {
                        set_alpha(Color::WHITE, 0.4)
                    },
                )
                .cursor(Cursor::Grab)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        s.layout_designer.selected_kind = "overlay".to_string();
                        s.layout_designer.selected_idx = Some(oi);
                        d.set_data_xy([orig_x, orig_y]);
                    }
                    Phase::Move => {
                        let [sx, sy] = d.data_xy();

                        if let Some(o) = s.layout_designer.overlays.get_mut(oi) {
                            let rx = sx + d.dx / eff_scale.max(0.1);
                            let ry = sy + d.dy / eff_scale.max(0.1);
                            o.x = if snap_grid {
                                (rx / 8.0).round() * 8.0
                            } else {
                                rx.round()
                            }
                            .clamp(0.0, (raw_w - o.width).max(0.0));
                            o.y = if snap_grid {
                                (ry / 8.0).round() * 8.0
                            } else {
                                ry.round()
                            }
                            .clamp(0.0, (raw_h - o.height).max(0.0));
                        }
                    }
                    Phase::Up => {}
                });

            if ov.toggle_bypass_on_click {
                ov_el = ov_el.center().child(
                    text(tr_upper("common.bypass"))
                        .font(theme.ui_font(8.0, 700.0))
                        .color(Color::WHITE),
                );
            }

            stage = stage.child(ov_el);
        }

        if s.layout_designer.use_default {
            stage = stage.child(
                el().absolute(0.0, 0.0).size(cw, ch).center().child(
                    el().px(14.0).py(8.0).radius(6.0).fill(argb(0xBB10131A)).child(
                        text(tr("app.defaultControlsBackdropMode"))
                            .font(theme.ui_font(12.0, 600.0))
                            .color(Color::WHITE),
                    ),
                ),
            );
        } else {
            for (idx, (pk, x, y, kind)) in s.layout_designer.controls.iter().enumerate() {
                let sel = s.layout_designer.selected_kind == "control" && s.layout_designer.selected_idx == Some(idx);
                let orig_x = *x;
                let orig_y = *y;
                let max_x = (raw_w - 64.0).max(8.0);
                let max_y = (raw_h - 56.0).max(8.0);
                let tile = col()
                    .key(format!("ld/ctrl/{idx}"))
                    .absolute(
                        (*x * eff_scale).clamp(2.0, (cw - 56.0).max(2.0)),
                        (*y * eff_scale).clamp(2.0, (ch - 48.0).max(2.0)),
                    )
                    .size((64.0 * eff_scale).max(46.0), (54.0 * eff_scale).max(40.0))
                    .center()
                    .gap(2.0)
                    .radius(8.0)
                    .fill(if sel {
                        set_alpha(theme.accent(), 0.28)
                    } else {
                        argb(0xCC161A22)
                    })
                    .border(
                        if sel { 2.0 } else { 1.0 },
                        if sel {
                            theme.accent()
                        } else {
                            set_alpha(Color::WHITE, 0.3)
                        },
                    )
                    .cursor(Cursor::Grab)
                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            s.layout_designer.selected_kind = "control".to_string();
                            s.layout_designer.selected_idx = Some(idx);
                            d.set_data_xy([orig_x, orig_y]);
                            push_ld_undo(s);
                        }
                        Phase::Move => {
                            let [sx, sy] = d.data_xy();

                            if let Some(c) = s.layout_designer.controls.get_mut(idx) {
                                let raw_x = sx + d.dx / eff_scale.max(0.1);
                                let raw_y = sy + d.dy / eff_scale.max(0.1);
                                let nx = if snap_grid {
                                    (raw_x / 8.0).round() * 8.0
                                } else {
                                    raw_x.round()
                                };
                                let ny = if snap_grid {
                                    (raw_y / 8.0).round() * 8.0
                                } else {
                                    raw_y.round()
                                };
                                c.1 = nx.clamp(4.0, max_x);
                                c.2 = ny.clamp(4.0, max_y);
                            }
                        }
                        Phase::Up => {}
                    })
                    .child(
                        text(pk.trim_start_matches("__resource__:").to_string())
                            .font(theme.ui_font(9.0, 700.0))
                            .color(Color::WHITE)
                            .truncate(),
                    )
                    .child(
                        text(kind.as_str())
                            .font(theme.ui_font(7.5, 500.0))
                            .color(theme.accent()),
                    );
                stage = stage.child(tile);
            }
        }

        // Text Labels (draggable)
        for (li, tl) in s.layout_designer.text_labels.iter().enumerate() {
            let sel = s.layout_designer.selected_kind == "label" && s.layout_designer.selected_idx == Some(li);
            let orig_x = tl.x;
            let orig_y = tl.y;
            let ink = crate::ui::layout_view::parse_css_color(&tl.color).unwrap_or(Color::WHITE);
            let t_copy = tl.text.clone();
            stage = stage.child(
                el().key(format!("ld/lbl/{li}"))
                    .absolute(
                        (tl.x * eff_scale).clamp(2.0, (cw - 24.0).max(2.0)),
                        (tl.y * eff_scale).clamp(2.0, (ch - 18.0).max(2.0)),
                    )
                    .px(4.0)
                    .py(2.0)
                    .radius(4.0)
                    .border(if sel { 1.5 } else { 0.0 }, theme.accent())
                    .cursor(Cursor::Grab)
                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            s.layout_designer.selected_kind = "label".to_string();
                            s.layout_designer.selected_idx = Some(li);
                            s.layout_designer.label_text_edit = TextEdit::new(&t_copy);
                            d.set_data_xy([orig_x, orig_y]);
                        }
                        Phase::Move => {
                            let [sx, sy] = d.data_xy();

                            if let Some(l) = s.layout_designer.text_labels.get_mut(li) {
                                let rx = sx + d.dx / eff_scale.max(0.1);
                                let ry = sy + d.dy / eff_scale.max(0.1);
                                l.x = if snap_grid {
                                    (rx / 8.0).round() * 8.0
                                } else {
                                    rx.round()
                                }
                                .clamp(0.0, raw_w - 20.0);
                                l.y = if snap_grid {
                                    (ry / 8.0).round() * 8.0
                                } else {
                                    ry.round()
                                }
                                .clamp(0.0, raw_h - 16.0);
                            }
                        }
                        Phase::Up => {}
                    })
                    .child(
                        text(tl.text.as_str())
                            .font(theme.ui_font(
                                (tl.font_size * eff_scale).clamp(8.0, 36.0),
                                if tl.bold { 700.0 } else { 500.0 },
                            ))
                            .color(ink),
                    ),
            );
        }

        stage
    };

    // Alignment toolbar (Left / Center / Right / Top / Middle / Bottom) for selected element
    let align_bar = if s.layout_designer.selected_idx.is_some() {
        let align_btn = |key: &str, lbl: &str, op: &'static str| {
            skinned_button(
                key,
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(lbl),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    let Some(idx) = s.layout_designer.selected_idx else {
                        return;
                    };
                    let w = s.layout_designer.w;
                    let h = s.layout_designer.h;

                    match s.layout_designer.selected_kind.as_str() {
                        "overlay" => {
                            if let Some(o) = s.layout_designer.overlays.get_mut(idx) {
                                match op {
                                    "l" => o.x = 12.0,
                                    "c" => o.x = ((w - o.width) * 0.5).max(0.0),
                                    "r" => o.x = (w - o.width - 12.0).max(0.0),
                                    "t" => o.y = 12.0,
                                    "m" => o.y = ((h - o.height) * 0.5).max(0.0),
                                    _ => o.y = (h - o.height - 12.0).max(0.0),
                                }
                            }
                        }
                        "label" => {
                            if let Some(l) = s.layout_designer.text_labels.get_mut(idx) {
                                match op {
                                    "l" => l.x = 16.0,
                                    "c" => l.x = w * 0.5,
                                    "r" => l.x = (w - 60.0).max(0.0),
                                    "t" => l.y = 14.0,
                                    "m" => l.y = h * 0.5,
                                    _ => l.y = (h - 28.0).max(0.0),
                                }
                            }
                        }
                        _ => {
                            if idx < s.layout_designer.controls.len() {
                                push_ld_undo(s);

                                if let Some(c) = s.layout_designer.controls.get_mut(idx) {
                                    match op {
                                        "l" => c.1 = 16.0,
                                        "c" => c.1 = ((w - 64.0) * 0.5).max(4.0),
                                        "r" => c.1 = (w - 80.0).max(4.0),
                                        "t" => c.2 = 16.0,
                                        "m" => c.2 = ((h - 56.0) * 0.5).max(4.0),
                                        _ => c.2 = (h - 72.0).max(4.0),
                                    }
                                }
                            }
                        }
                    }
                },
            )
        };
        row()
            .gap(3.0)
            .center_y()
            .child(
                text(tr("app.align"))
                    .font(theme.ui_font(8.5, 700.0))
                    .color(theme.modal_text_muted()),
            )
            .child(align_btn("ld/al-l", "L", "l"))
            .child(align_btn("ld/al-c", "C", "c"))
            .child(align_btn("ld/al-r", "R", "r"))
            .child(align_btn("ld/al-t", "T", "t"))
            .child(align_btn("ld/al-m", "M", "m"))
            .child(align_btn("ld/al-b", "B", "b"))
    } else {
        el()
    };

    (stage_box, align_bar)
}
