use super::*;
use crate::app_state::LayoutDesignerState;
use crate::ui::layout_art;

/// The scale the canvas is drawn at: all of it in view, times the zoom.
pub(super) fn stage_scale(ld: &LayoutDesignerState) -> f32 {
    (680.0 / ld.w).min(340.0 / ld.h).min(1.0) * ld.zoom.clamp(0.5, 1.5)
}

pub(super) fn build_layout_stage_and_align(s: &AppState, theme: &Theme) -> (El, El) {
    let (raw_w, raw_h) = (s.layout_designer.w, s.layout_designer.h);
    let eff_scale = stage_scale(&s.layout_designer);
    let (cw, ch) = (raw_w * eff_scale, raw_h * eff_scale);
    let draft = crate::layout_parse::parse_layout(&designer_layout_json(&s.layout_designer), &s.layout_designer.id);
    let snap_grid = s.layout_designer.snap_grid;

    let stage_box = if s.layout_designer.preview {
        // The draft as the effect panel draws it, with controls that play the effect.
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

        if let (Some(node), Some(info)) = (target_node, s.client.find_effect_type(&s.layout_designer.effect_type)) {
            crate::ui::layout_view::scaled_canvas(s, node, info, &draft, eff_scale, theme, true)
        } else {
            el().size(cw, ch)
                .center()
                .radius(10.0)
                .fill(theme.surface())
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
            .border(1.5, theme.modal_border())
            .child(
                el().absolute(0.0, 0.0)
                    .size(raw_w, raw_h)
                    .origin(0.0, 0.0)
                    .scale_xy(eff_scale, eff_scale)
                    .children(layout_art::background_layers(s, &draft, eff_scale)),
            );

        // Visible 16 px alignment grid overlay on the canvas (A2-63)
        {
            let grid_step = 16.0 * eff_scale * if eff_scale < 0.5 { 4.0 } else { 1.0 };
            let mut gsh = rune::Shape::new().view_box(cw, ch);
            let gcol = set_alpha(theme.text(), if snap_grid { 0.12 } else { 0.06 });
            let mut gx = grid_step;

            while gx < cw {
                gsh = gsh.line([gx, 0.0], [gx, ch], 1.0, rune::LineCap::Butt, gcol);
                gx += grid_step;
            }

            let mut gy = grid_step;

            while gy < ch {
                gsh = gsh.line([0.0, gy], [cw, gy], 1.0, rune::LineCap::Butt, gcol);
                gy += grid_step;
            }

            stage = stage.child(rune::canvas(gsh).absolute(0.0, 0.0).size(cw, ch));
        }

        // Overlays (draggable)
        for (oi, ov) in s.layout_designer.overlays.iter().enumerate() {
            let sel = s.layout_designer.selected_kind == "overlay" && s.layout_designer.selected_idx == Some(oi);
            let orig_x = ov.x;
            let orig_y = ov.y;
            let ow = (ov.width * eff_scale).max(8.0);
            let oh = (ov.height * eff_scale).max(8.0);
            let placed = el()
                .key(format!("ld/ov/{oi}"))
                .absolute(ov.x * eff_scale, ov.y * eff_scale)
                .size(ow, oh);
            // What it looks like, then a frame to find it by even when it has no colour.
            let look = el()
                .absolute(0.0, 0.0)
                .size(ov.width, ov.height)
                .origin(0.0, 0.0)
                .scale_xy(eff_scale, eff_scale);
            let mut ov_el = placed
                .child(crate::ui::layout_view::overlay_look(s, look, ov, eff_scale))
                .radius(ov.border_radius * eff_scale)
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
                        push_ld_undo(s);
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
            let eff_info = s.client.find_effect_type(&s.layout_designer.effect_type);

            for (idx, (pk, x, y, kind)) in s.layout_designer.controls.iter().enumerate() {
                let sel = s.layout_designer.selected_kind == "control" && s.layout_designer.selected_idx == Some(idx);
                let orig_x = *x;
                let orig_y = *y;
                let max_x = (raw_w - 16.0).max(0.0);
                let max_y = (raw_h - 16.0).max(0.0);
                let p_meta = eff_info.and_then(|e| e.find_param(pk));
                let disp_lbl = control_title(s, pk);
                let def_val_txt = p_meta
                    .map(|p| crate::model::format_param_value(p, p.default_value))
                    .unwrap_or_else(|| kind.clone());
                let dial_d = (30.0 * eff_scale).clamp(22.0, 38.0);

                let visual_ctrl = match kind.as_str() {
                    "toggle" => el()
                        .w(30.0)
                        .h(16.0)
                        .radius(8.0)
                        .fill(set_alpha(theme.accent(), 0.35))
                        .border(1.0, theme.accent())
                        .child(
                            el().absolute(15.0, 2.0)
                                .size(12.0, 12.0)
                                .radius(6.0)
                                .fill(theme.accent()),
                        ),
                    "slider" => el()
                        .w(44.0)
                        .h(14.0)
                        .center_y()
                        .child(
                            el().absolute(0.0, 5.0)
                                .w(44.0)
                                .h(4.0)
                                .radius(2.0)
                                .fill(set_alpha(Color::WHITE, 0.22)),
                        )
                        .child(el().absolute(0.0, 5.0).w(24.0).h(4.0).radius(2.0).fill(theme.accent()))
                        .child(
                            el().absolute(19.0, 2.0)
                                .size(10.0, 10.0)
                                .radius(5.0)
                                .fill(Color::WHITE)
                                .border(1.0, theme.accent()),
                        ),
                    "dropdown" => row()
                        .w(54.0)
                        .h(18.0)
                        .px(4.0)
                        .center_y()
                        .radius(4.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text(def_val_txt.as_str())
                                .font(theme.ui_font(7.5, 500.0))
                                .color(theme.text())
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 7.0, theme.text_muted())),
                    _ => {
                        // Draw realistic rotary knob with value arc + pointer indicator (A2-63)
                        let r = dial_d * 0.5;
                        let mut ksh = rune::Shape::new().view_box(dial_d, dial_d);
                        let arc_r = r - 2.5;
                        let steps = 18;
                        let start_a = 135.0_f32.to_radians();
                        let end_a = 405.0_f32.to_radians();
                        let val_a = 270.0_f32.to_radians();
                        let mut track = rune::Path::new();
                        let mut arc = rune::Path::new();

                        for si in 0..=steps {
                            let t = si as f32 / steps as f32;
                            let a = start_a + t * (end_a - start_a);
                            let pt = [r + arc_r * a.cos(), r + arc_r * a.sin()];

                            if si == 0 {
                                track = track.move_to(pt);
                            } else {
                                track = track.line_to(pt);
                            }
                        }

                        for si in 0..=steps / 2 {
                            let t = si as f32 / (steps / 2) as f32;
                            let a = start_a + t * (val_a - start_a);
                            let pt = [r + arc_r * a.cos(), r + arc_r * a.sin()];

                            if si == 0 {
                                arc = arc.move_to(pt);
                            } else {
                                arc = arc.line_to(pt);
                            }
                        }

                        ksh = ksh
                            .stroke_path(&track, 2.2, rune::LineCap::Round, set_alpha(Color::WHITE, 0.22))
                            .stroke_path(&arc, 2.2, rune::LineCap::Round, theme.accent())
                            .line(
                                [r, r],
                                [r + (arc_r - 3.0) * val_a.cos(), r + (arc_r - 3.0) * val_a.sin()],
                                2.0,
                                rune::LineCap::Round,
                                Color::WHITE,
                            );
                        el().size(dial_d, dial_d)
                            .radius(r)
                            .fill(argb(0xFF1C2029))
                            .border(1.0, set_alpha(Color::WHITE, 0.25))
                            .child(rune::canvas(ksh).size(dial_d, dial_d))
                    }
                };

                let tile = col()
                    .key(format!("ld/ctrl/{idx}"))
                    .absolute(*x * eff_scale, *y * eff_scale)
                    .min_w((64.0 * eff_scale).max(52.0))
                    .max_w((96.0 * eff_scale).max(76.0))
                    .px(4.0)
                    .py(3.0)
                    .center()
                    .gap(2.0)
                    .radius(8.0)
                    .fill(if sel {
                        set_alpha(theme.accent(), 0.22)
                    } else {
                        set_alpha(Color::BLACK, 0.35)
                    })
                    .border(
                        if sel { 2.0 } else { 1.0 },
                        if sel {
                            theme.accent()
                        } else {
                            set_alpha(Color::WHITE, 0.16)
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
                                c.1 = nx.clamp(0.0, max_x);
                                c.2 = ny.clamp(0.0, max_y);
                            }
                        }
                        Phase::Up => {}
                    })
                    .child(
                        text(disp_lbl)
                            .font(theme.ui_font(8.5, 600.0))
                            .color(Color::WHITE)
                            .truncate(),
                    )
                    .child(visual_ctrl)
                    .child(
                        text(def_val_txt)
                            .font(theme.ui_font(7.5, 500.0))
                            .color(theme.modal_text_secondary())
                            .truncate(),
                    );
                stage = stage.child(tile);
            }
        }

        // Text Labels (draggable)
        for (li, tl) in s.layout_designer.text_labels.iter().enumerate() {
            let sel = s.layout_designer.selected_kind == "label" && s.layout_designer.selected_idx == Some(li);
            let orig_x = tl.x;
            let orig_y = tl.y;
            let ink = crate::ui::layout_view::parse_css_color(&tl.color).unwrap_or(theme.text());
            let t_copy = tl.text.clone();
            stage = stage.child(
                el().key(format!("ld/lbl/{li}"))
                    .absolute(tl.x * eff_scale, tl.y * eff_scale)
                    .radius(4.0)
                    .border(if sel { 1.5 } else { 0.0 }, theme.accent())
                    .cursor(Cursor::Grab)
                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            s.layout_designer.selected_kind = "label".to_string();
                            s.layout_designer.selected_idx = Some(li);
                            s.layout_designer.label_text_edit = TextEdit::new(&t_copy);
                            d.set_data_xy([orig_x, orig_y]);
                            push_ld_undo(s);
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
                                .clamp(0.0, (raw_w - 20.0).max(0.0));
                                l.y = if snap_grid {
                                    (ry / 8.0).round() * 8.0
                                } else {
                                    ry.round()
                                }
                                .clamp(0.0, (raw_h - 16.0).max(0.0));
                            }
                        }
                        Phase::Up => {}
                    })
                    .child(
                        text(tl.text.as_str())
                            .font(layout_art::with_font_family(
                                theme.ui_font((tl.font_size * eff_scale).max(4.0), if tl.bold { 700.0 } else { 400.0 }),
                                &tl.font_family,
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
                    push_ld_undo(s);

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
