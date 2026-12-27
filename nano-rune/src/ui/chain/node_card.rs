use super::*;

/// Skinned signal chain node card (`NodeCard.h` + `NodeSkin` from `ThemeControls.generated.h`).
pub(crate) fn build_node_card(
    s: &AppState,
    theme: &Theme,
    node_id: &str,
    icons_mode: bool,
    ctx: &ChainStripCtx<'_>,
) -> Piece {
    let is_input = node_id == INPUT_NODE_ID;
    let is_output = node_id == OUTPUT_NODE_ID;
    let is_boundary = is_input || is_output;
    let selected = s.selected_node_id == node_id;

    let node = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));

    let enabled = node.map(|n| n.enabled).unwrap_or(true);
    let effect_info = node.and_then(|n| s.client.find_effect_type(&n.node_type));
    let category = effect_info.map(|e| e.category.as_str()).unwrap_or("utility");

    let node_class = if is_input {
        "delay" // green-tinted boundary accent
    } else if is_output {
        "utility"
    } else {
        s.assets.presentation.node_class(category)
    };

    let mut accent = if is_input {
        theme.success()
    } else {
        node_class_accent(node_class)
    };

    if !enabled {
        accent = saturate(accent, 0.25);
    }

    let missing = s.client.missing_node_resources.contains(node_id);

    let title = if is_input {
        tr_upper("common.input").to_string()
    } else if is_output {
        tr_upper("common.output").to_string()
    } else if let Some(n) = node {
        s.client.node_display_name(n).to_uppercase()
    } else {
        node_id.to_uppercase()
    };

    let subtitle = if is_boundary {
        String::new()
    } else if let Some(n) = node {
        s.client.node_subtitle(n)
    } else {
        String::new()
    };

    let arch_badge = node.map(|n| s.client.node_arch_badge(n)).unwrap_or_default();

    let icon_name = if is_input {
        "guitar".to_string()
    } else if is_output {
        "ui-out-speaker".to_string()
    } else if let Some(n) = node {
        node_icon(s, &n.node_type, category)
    } else {
        "gear".to_string()
    };

    // Equipment artwork thumbnail: prefer active custom layout thumbnailDataUrl over stock equipment art
    let equip_img = if !is_boundary {
        node.and_then(|n| {
            let resolved_thumb = resolve_layout_for_node(&s.client, &ctx.pref_rules, n, &s.client.active_preset_id)
                .filter(|e| !e.layout.thumbnail_data_url.is_empty())
                .and_then(|e| {
                    s.assets
                        .image_data_url(&e.layout_id, &e.layout.thumbnail_data_url, 128.0)
                });
            // The loaded model's own photo comes before the stock picture (`getEffectVisualizationEquipmentImage`).
            let photo = || {
                let r = n.resource_at(0)?;
                let lib = s.client.find_library_resource(&r.resource_type, &r.resource_id)?;
                s.assets.remote_image(&lib.image_url, 320.0)
            };
            resolved_thumb
                .or_else(|| module_picture(s, n))
                .or_else(photo)
                .or_else(|| {
                    s.assets
                        .presentation
                        .equipment_image(&n.node_type, category)
                        .and_then(|rel| s.assets.image_sized(&rel, 128.0, 1.5))
                })
        })
    } else {
        None
    };

    let is_protected =
        is_boundary || node.is_some_and(|n| is_splitter_type(&n.node_type) || is_mixer_type(&n.node_type));
    let visual_index = ctx.visual_order.get(node_id).copied().unwrap_or(0);
    let is_being_dragged = s.dragging_node_id.as_deref() == Some(node_id);
    let node_drop_key = format!("node-drop/{node_id}");
    let is_drop_hover = s.drag_hover_target.as_deref() == Some(node_drop_key.as_str());
    let takes_drag = !is_protected && takes_dragged_resource(s, node_id);

    // Telemetry LED state
    let led = |name: &str, clip: Color, on: Color, idle: Color| {
        let id = node_id.to_string();
        let scoped = format!("{}::{node_id}", s.client.active_preset_id);
        s.live_levels
            .color(&format!("{name}/{node_id}"), &s.client.telemetry, move |t| {
                let reading = if is_input {
                    t.input
                } else if is_output {
                    t.output
                } else {
                    t.nodes
                        .get(&scoped)
                        .or_else(|| t.nodes.get(&id))
                        .copied()
                        .unwrap_or_default()
                };

                if reading.clipped {
                    clip
                } else if reading.peak_db > -60.0 {
                    on
                } else {
                    idle
                }
            })
    };
    let led_col = enabled.then(|| led("led", theme.error(), theme.success(), set_alpha(theme.success(), 0.78)));
    let led_glow = enabled.then(|| {
        let lit = |colour| set_alpha(colour, 0.7);
        led("led-glow", lit(theme.error()), lit(theme.success()), Color::TRANSPARENT)
    });

    let node_skin = if selected {
        &theme.skin.nodes.selected
    } else {
        &theme.skin.nodes.plain
    };
    let node_bd = if selected {
        &theme.skin.backdrops.node_selected
    } else {
        &theme.skin.backdrops.node_plain
    };

    // Compact icon-tile mode (42x42)
    if icons_mode {
        let nid = node_id.to_string();
        let mut tile = el()
            .key(format!("node-tile/{node_id}"))
            .role("button")
            .focusable(true)
            .size(ICON_CARD_SZ, ICON_CARD_SZ)
            .center()
            .radius(9.0)
            .fill(theme.card())
            .border(
                if selected || is_drop_hover || takes_drag {
                    2.0
                } else {
                    1.0
                },
                if is_drop_hover || takes_drag {
                    theme.accent()
                } else if missing {
                    theme.error()
                } else if selected {
                    accent
                } else {
                    set_alpha(accent, 0.55)
                },
            )
            .opacity(if is_being_dragged {
                0.35
            } else if enabled {
                1.0
            } else {
                0.45
            })
            .cursor(Cursor::Pointer)
            .help(title.as_str())
            .on_press(move |s: &mut AppState| s.select_node(nid.clone()));

        if s.is_split() {
            tile = tile.press_on_down();
        }

        tile = tile.child(match &equip_img {
            Some(px) => el().size(36.0, 36.0).radius(6.0).pixels_fit(px, SurfaceFit::Fit),
            None => icon_el(&s.assets, &icon_name, 19.0, accent),
        });

        if !is_boundary {
            let ctx_nid = node_id.to_string();
            let bp_nid = node_id.to_string();
            let pwr_rest_op = if !enabled { 0.85 } else { 0.0 };
            tile = tile
                .hover_group()
                .on_secondary_press(move |s: &mut AppState, pt, _tx| {
                    s.close_all_popovers();
                    s.context_menu = Some(ContextMenuState {
                        node_id: ctx_nid.clone(),
                        x: pt.x,
                        y: pt.y,
                    });
                })
                .child(
                    el().key(format!("node-tile/{node_id}/pwr"))
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .center()
                        .absolute(ICON_CARD_SZ - 15.0, 1.0)
                        .fill(if enabled {
                            set_alpha(theme.success(), 0.28)
                        } else {
                            set_alpha(theme.error(), 0.34)
                        })
                        .border(1.0, if enabled { theme.success() } else { theme.error() })
                        .group_opacity(pwr_rest_op, 1.0)
                        .cursor(Cursor::Pointer)
                        .help(if enabled {
                            tr("effects.bypassEffectSpace")
                        } else {
                            tr("effects.enableEffectSpace")
                        })
                        .on_press(move |s: &mut AppState| {
                            s.proto.set_node_bypassed(&mut s.client, &bp_nid, enabled);
                        })
                        .child(icon_el(
                            &s.assets,
                            "ui-out-speaker",
                            8.0,
                            if enabled { theme.success() } else { theme.error() },
                        )),
                );

            if !is_protected {
                let rm_nid = node_id.to_string();
                tile = tile.child(
                    el().key(format!("node-tile/{node_id}/rm"))
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .center()
                        .absolute(1.0, 1.0)
                        .fill(set_alpha(theme.bg(), 0.85))
                        .border(1.0, theme.border())
                        .hover_fill(theme.error())
                        .group_opacity(0.0, 1.0)
                        .cursor(Cursor::Pointer)
                        .help(tr("effects.removeEffectDelete"))
                        .on_press(move |s: &mut AppState| {
                            s.proto.remove_node(&mut s.client, &rm_nid);
                        })
                        .child(icon_el(&s.assets, "ui-close", 7.0, theme.text())),
                );
            }
        }

        if !is_protected {
            let drag_nid = node_id.to_string();
            let drag_lbl = title.clone();
            tile = tile
                .drag_payload(ChainNodeDrag {
                    node_id: drag_nid.clone(),
                    visual_index,
                })
                .drag_preview_label(drag_lbl)
                .on_payload_drag_start(move |s: &mut AppState, _p, tx| {
                    s.dragging_node_id = Some(drag_nid.clone());
                    s.chain_drag_start = tx.active_app_drag().and_then(|d| d.pointer());
                    s.chain_drag_bypass_armed = false;
                })
                .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                    s.dragging_node_id = None;
                    s.drag_hover_target = None;
                    s.chain_drag_start = None;
                    s.chain_drag_bypass_armed = false;
                });
            tile = with_node_drops(tile, node_id, visual_index, &node_drop_key);
        }

        if missing {
            tile = tile.child(
                el().px(3.0)
                    .radius(3.0)
                    .pin(Some(2.0), None, None, Some(2.0))
                    .fill(set_alpha(theme.error(), 0.85))
                    .help(tr("effects.missingModelOrIrFile"))
                    .child(text("⚠").font(theme.ui_font(8.0, 700.0)).color(Color::WHITE)),
            );
        }

        if let (Some(led), Some(glow)) = (&led_col, &led_glow) {
            tile = tile.child(
                el().size(5.0, 5.0)
                    .radius(2.5)
                    .fill(led.get())
                    .live_fill(led)
                    .shadow(0.0, 6.0, glow.get())
                    .live_shadow(glow)
                    .absolute(ICON_CARD_SZ - 9.0, ICON_CARD_SZ - 9.0),
            );
        }

        return Piece {
            el: tile,
            w: ICON_CARD_SZ,
            h: ICON_CARD_SZ,
        };
    }

    let card_w = if is_boundary {
        76.0 * theme.text_hold
    } else {
        card_width_for(&title, &node_skin.name, &subtitle, theme.text_hold)
    };
    let has_thumb = equip_img.is_some();
    let card_h = if has_thumb { THUMB_CARD_H } else { PLAIN_CARD_H };

    // Build card box styled from NodeSkin + category accent border
    let mut card_box = node_skin.face.box_;

    if is_drop_hover {
        card_box.border = 2.0;
        card_box.border_colour = color_to_argb(theme.accent());
        card_box.ring = 3.0;
        card_box.ring_colour = color_to_argb(set_alpha(theme.accent(), 0.35));
    } else if takes_drag {
        card_box.border = 2.0;
        card_box.border_colour = color_to_argb(theme.accent());
        card_box.ring = 2.0;
        card_box.ring_colour = color_to_argb(set_alpha(theme.accent(), 0.24));
    } else if missing {
        card_box.border = 1.5;
        card_box.border_colour = theme.t().error;
    } else if !node_skin.fixed_border {
        let border_col = if selected { accent } else { set_alpha(accent, 0.52) };
        card_box.border = if selected { 1.5 } else { 1.0 };
        card_box.border_colour = color_to_argb(border_col);

        if selected {
            card_box.ring = 2.0;
            card_box.ring_colour = color_to_argb(set_alpha(accent, 0.25));
        }
    }

    let mut card = col()
        .key(format!("node/{node_id}"))
        .w(card_w)
        .h(card_h)
        .items_center()
        .justify_center()
        .px(10.0)
        .pt(if has_thumb { 26.0 } else { 8.0 })
        .pb(8.0)
        .gap(3.0)
        .hover_group()
        .cursor(Cursor::Pointer);

    let card_r = if card_box.radius > 0.0 {
        card_box.radius
    } else {
        theme.corner(10.0)
    };
    card = apply_control_box(card, &card_box, Some(card_r));

    if !selected && !is_drop_hover && !missing && !node_skin.fixed_border {
        card = card.hover_border(accent);
    }

    for layer in backdrop_layers(node_bd, card_r, |rel| s.assets.image(rel)) {
        card = card.child(layer);
    }

    // Subtle category underglow tint along bottom edge when enabled
    if enabled && !theme.is_light() {
        card = card.child(
            el().absolute(0.0, card_h - 22.0)
                .w(card_w)
                .h(22.0)
                .radius(card_r)
                .gradient(
                    Color::TRANSPARENT,
                    set_alpha(accent, if selected { 0.14 } else { 0.07 }),
                ),
        );
    }

    // Either overhanging equipment artwork thumbnail OR circular category icon badge
    if let Some(px) = equip_img {
        let tw = 48.0;
        let th = 32.0;
        card = card.child(
            el().size(tw, th)
                .absolute((card_w - tw) * 0.5, -THUMB_OVERHANG)
                .radius(theme.corner(5.0))
                .shadow(3.0, 8.0, argb(0x77000000))
                .pixels_fit(&px, SurfaceFit::Fit),
        );
    } else {
        let icon_well = el()
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(set_alpha(accent, 0.16))
            .border(1.0, set_alpha(accent, 0.35))
            .child(icon_el(&s.assets, &icon_name, 15.0, accent));
        card = card.child(icon_well);
    }

    // Title & subtitle
    let name_col = argb(node_skin.name.colour);
    let detail_col = argb(node_skin.detail);
    card = card.child(
        text(&title)
            .font(theme.control_text_style(&node_skin.name))
            .color(name_col)
            .truncate()
            .max_w(card_w - 16.0),
    );

    if !subtitle.is_empty() {
        card = card.child(
            text(subtitle)
                .font(theme.ui_font(10.0, 500.0))
                .color(detail_col)
                .truncate()
                .max_w(card_w - 16.0),
        );
    }

    // NAM architecture badge
    if !arch_badge.is_empty() {
        // On a block painted in the accent, green cannot be read: the name's own colour can.
        let badge_col = if selected && node_skin.fixed_border {
            argb(node_skin.name.colour)
        } else if arch_badge == "A2" {
            theme.success()
        } else {
            accent
        };
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .fill(set_alpha(badge_col, 0.22))
                .border(1.0, set_alpha(badge_col, 0.45))
                .child(text(arch_badge).font(theme.ui_font(7.5, 700.0)).color(badge_col)),
        );
    }

    // Status LED dot at bottom-right (green when enabled, red when clipping, grey when bypassed)
    if let (Some(led), Some(glow)) = (&led_col, &led_glow) {
        card = card.child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(led.get())
                .live_fill(led)
                .shadow(0.0, 6.0, glow.get())
                .live_shadow(glow)
                .absolute(card_w - 12.0, card_h - 12.0),
        );
    } else if !enabled {
        card = card.child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(set_alpha(theme.text_muted(), 0.40))
                .absolute(card_w - 12.0, card_h - 12.0),
        );
    }

    // Missing resource warning badge & OFF bypass pill (matches WebView graphRender.ts)
    if missing {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .absolute(6.0, card_h - 17.0)
                .fill(set_alpha(theme.error(), 0.25))
                .border(1.0, theme.error())
                .help(tr("effects.missingModelOrIrFile"))
                .child(text("⚠").font(theme.ui_font(8.5, 700.0)).color(theme.error())),
        );
    }

    if !enabled && !is_boundary {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .pin(None, Some(24.0), Some(3.0), None)
                .fill(set_alpha(theme.error(), 0.2))
                .child(
                    text(tr("common.offCaps"))
                        .font(theme.ui_font(7.5, 600.0))
                        .color(theme.error()),
                ),
        );
    }

    // Hover corner controls for non-boundary cards (top-left × remove/collapse, top-right power bypass)
    if !is_boundary {
        let rest_op = if !enabled { 0.85 } else { 0.0 };
        let rm_rest_op = 0.0;
        let node_opt = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));
        let node_is_splitter = node_opt.is_some_and(|n| is_splitter_type(&n.node_type));
        let node_is_mixer = node_opt.is_some_and(|n| is_mixer_type(&n.node_type));
        let paired_split = if node_is_mixer {
            s.client
                .active_preset
                .as_ref()
                .and_then(|p| find_paired_split_for_node(&p.graph, node_id))
        } else {
            None
        };

        if !node_is_splitter {
            let nid_rm = node_id.to_string();
            let rm_help = if paired_split.is_some() {
                tr("effects.collapseParallelSplit")
            } else {
                tr("effects.removeEffectDelete")
            };
            let remove_btn = el()
                .key(format!("node/{node_id}/rm"))
                .size(16.0, 16.0)
                .radius(8.0)
                .center()
                .absolute(5.0, 5.0)
                .fill(set_alpha(theme.bg(), 0.8))
                .border(1.0, theme.border())
                .hover_fill(theme.error())
                .group_opacity(rm_rest_op, 1.0)
                .cursor(Cursor::Pointer)
                .help(rm_help)
                .on_press(move |s: &mut AppState| {
                    if let Some((sp, mx)) = &paired_split {
                        s.proto.collapse_split(sp, mx);
                    } else {
                        s.proto.remove_node(&mut s.client, &nid_rm);
                    }
                })
                .child(icon_el(&s.assets, "ui-close", 8.0, theme.text()));
            card = card.child(remove_btn);
        }

        let nid_bp = node_id.to_string();
        let power_btn = el()
            .key(format!("node/{node_id}/pwr"))
            .size(16.0, 16.0)
            .radius(8.0)
            .center()
            .absolute(card_w - 21.0, 5.0)
            .fill(if enabled {
                set_alpha(theme.success(), 0.22)
            } else {
                set_alpha(theme.error(), 0.28)
            })
            .border(1.0, if enabled { theme.success() } else { theme.error() })
            .group_opacity(rest_op, 1.0)
            .cursor(Cursor::Pointer)
            .help(if enabled {
                tr("effects.bypassEffectSpace")
            } else {
                tr("effects.enableEffectSpace")
            })
            .on_press(move |s: &mut AppState| {
                s.proto.set_node_bypassed(&mut s.client, &nid_bp, enabled);
            })
            .child(icon_el(
                &s.assets,
                "ui-out-speaker",
                10.0,
                if enabled { theme.success() } else { theme.error() },
            ));

        card = card.child(power_btn);
    }

    if is_being_dragged {
        card = card.opacity(0.35);
    } else if !enabled {
        card = card.opacity(0.48);
    }

    // Wire click (select), double-click (replace), right-click (context menu), and drag-and-drop reorder
    let nid_click = node_id.to_string();
    let nid_dbl = node_id.to_string();
    let nid_ctx = node_id.to_string();
    card = card.role("button").focusable(true).on_press(move |s: &mut AppState| {
        s.select_node(nid_click.clone());
    });

    // In split Play view the chain stays visible, so select immediately on mouse down (matching
    // WebView) without breaking touch scrolling or desktop drag-to-reorder.
    if s.is_split() {
        card = card.press_on_down();
    }

    card = card
        .on_double_press(move |s: &mut AppState| {
            let protected = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid_dbl))
                .is_some_and(|n| {
                    crate::model::is_splitter_type(&n.node_type) || crate::model::is_mixer_type(&n.node_type)
                });

            if !is_boundary && !protected {
                s.open_fx_picker(PickerTarget::ReplaceNode(nid_dbl.clone()));
            }
        })
        .on_secondary_press(move |s: &mut AppState, p, _tx| {
            if !is_boundary {
                s.close_all_popovers();
                s.context_menu = Some(ContextMenuState {
                    node_id: nid_ctx.clone(),
                    x: p.x,
                    y: p.y,
                });
            }
        });

    if !is_protected {
        let drag_nid = node_id.to_string();
        let drag_lbl = title;
        card = card
            .drag_payload(ChainNodeDrag {
                node_id: drag_nid.clone(),
                visual_index,
            })
            .drag_preview_label(drag_lbl)
            .on_payload_drag_start(move |s: &mut AppState, _p, tx| {
                s.dragging_node_id = Some(drag_nid.clone());
                s.chain_drag_start = tx.active_app_drag().and_then(|d| d.pointer());
                s.chain_drag_bypass_armed = false;
            })
            .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                s.dragging_node_id = None;
                s.drag_hover_target = None;
                s.chain_drag_start = None;
                s.chain_drag_bypass_armed = false;
            });
        card = with_node_drops(card, node_id, visual_index, &node_drop_key);
    }

    // The artwork's overhang is counted at both ends, so the cables still meet the card's middle.
    let h = if has_thumb {
        card_h + 2.0 * THUMB_OVERHANG
    } else {
        card_h
    };
    Piece { el: card, w: card_w, h }
}

/// The picture a custom effect's module carries.
pub(super) fn module_picture(s: &AppState, node: &GraphNode) -> Option<rune::Pixels> {
    let id = node.config.get("customEffectId")?;
    let effect = s.client.ext.custom_effects.iter().find(|c| c.id == *id)?;
    s.assets.image_data_url(&effect.id, &effect.thumbnail_data_url, 128.0)
}

/// The icon a block without a picture shows (`renderNode`): a composite's is its category's.
fn node_icon(s: &AppState, node_type: &str, category: &str) -> String {
    if node_type.starts_with("composite:") {
        s.assets.presentation.icon_for("", category)
    } else {
        fx_effect_icon(s, node_type)
    }
}

pub(super) fn apply_node_drop_on_node(
    s: &mut AppState,
    drag_node_id: &str,
    drag_visual_index: usize,
    target_node_id: &str,
    target_visual_index: usize,
) {
    s.dragging_node_id = None;
    s.drag_hover_target = None;

    if drag_node_id == target_node_id {
        return;
    }

    // Mirror core/ui/ts/signalPathDropTargets.ts `resolveNodeDropAction`:
    // If dropping onto an earlier node with a single incoming edge not touching dragged, insert BEFORE it;
    // otherwise insert AFTER the target node.
    if target_visual_index < drag_visual_index {
        let incoming: Vec<GraphEdge> = s
            .client
            .active_preset
            .as_ref()
            .map(|p| {
                p.graph
                    .edges
                    .iter()
                    .filter(|e| e.to == target_node_id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        if incoming.len() == 1 && incoming[0].from != drag_node_id && incoming[0].to != drag_node_id {
            s.proto.reorder_node_to_edge(&mut s.client, drag_node_id, &incoming[0]);
            return;
        }
    }

    s.proto.reorder_node(&mut s.client, drag_node_id, target_node_id);
}
