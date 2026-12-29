use super::*;
use crate::ui::scroll_bar::ScrollBar;

/// Right-click context menu on a chain card (Bypass, Replace Effect, Move Left/Right, Remove).
pub fn build_node_context_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(ctx) = &s.context_menu else {
        return el();
    };
    let node_id = ctx.node_id.clone();
    let enabled = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&node_id))
        .map(|n| n.enabled)
        .unwrap_or(true);

    let item = |key: &str, icon_name: &str, label: &str, danger: bool, on_click: Box<dyn Fn(&mut AppState)>| {
        let ink = if danger { theme.error() } else { theme.modal_text() };
        row()
            .key(key)
            .w_full()
            .h(30.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                on_click(s);
                s.context_menu = None;
            })
            .child(icon_el(&s.assets, icon_name, 13.0, ink))
            .child(text(label).font(theme.ui_font(12.0, 500.0)).color(ink))
    };

    let node_obj = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&node_id));
    let is_splitter = node_obj.is_some_and(|n| is_splitter_type(&n.node_type));
    let is_mixer = node_obj.is_some_and(|n| is_mixer_type(&n.node_type));
    let visual_ids: Vec<String> = s
        .client
        .active_preset
        .as_ref()
        .map(|preset| drawn_order(&preset.graph))
        .unwrap_or_default();
    let non_boundary_ids: Vec<String> = visual_ids
        .into_iter()
        .filter(|id| id != INPUT_NODE_ID && id != OUTPUT_NODE_ID)
        .collect();
    let cur_pos = non_boundary_ids.iter().position(|id| id == &node_id);

    let nid1 = node_id.clone();
    let nid2 = node_id.clone();
    let nid3 = node_id.clone();
    let nid_l = node_id.clone();
    let nid_r = node_id.clone();
    let nid_ren = node_id.clone();
    let cur_title = node_obj.map(|n| s.client.node_display_name(n)).unwrap_or_default();

    let mut menu = col()
        .key("ctx-menu/card")
        .w(s.fit_w(200.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(8.0, 24.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item(
            "ctx/bypass",
            "ui-power",
            if enabled {
                tr("effects.bypassEffect")
            } else {
                tr("effects.enableEffect")
            },
            false,
            Box::new(move |s| s.proto.set_node_bypassed(&mut s.client, &nid1, enabled)),
        ));

    let mut menu_rows: usize = 1;

    if !is_splitter && !is_mixer {
        if let Some(pos) = cur_pos {
            if pos > 0 {
                menu_rows += 1;
                // Move earlier = insert onto the incoming edge BEFORE `non_boundary_ids[pos - 1]`
                let prev_id = non_boundary_ids[pos - 1].clone();
                let incoming_edge = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.edges.iter().find(|e| e.to == prev_id).cloned());
                menu = menu.child(item(
                    "ctx/move-left",
                    "ui-prev",
                    tr("common.moveEarlier"),
                    false,
                    Box::new(move |s| {
                        if let Some(edge) = &incoming_edge {
                            s.proto.reorder_node_to_edge(&mut s.client, &nid_l, edge);
                        } else {
                            s.proto.reorder_node(&mut s.client, &nid_l, &prev_id);
                        }
                    }),
                ));
            }

            if pos + 1 < non_boundary_ids.len() {
                menu_rows += 1;
                let target_r = non_boundary_ids[pos + 1].clone();
                let outgoing_edge = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.edges.iter().find(|e| e.from == target_r).cloned());
                menu = menu.child(item(
                    "ctx/move-right",
                    "ui-next",
                    tr("common.moveLater"),
                    false,
                    Box::new(move |s| {
                        if let Some(edge) = &outgoing_edge {
                            s.proto.reorder_node_to_edge(&mut s.client, &nid_r, edge);
                        } else {
                            s.proto.reorder_node(&mut s.client, &nid_r, &target_r);
                        }
                    }),
                ));
            }
        }

        // Discoverable "Split Parallel After This Node" option
        if let Some(out_edge) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.edges.iter().find(|e| e.from == node_id).cloned())
        {
            menu_rows += 1;
            menu = menu.child(item(
                "ctx/split-after",
                "ui-plus",
                tr("effects.splitParallelAfter"),
                false,
                Box::new(move |s| s.proto.split_edge(&out_edge)),
            ));
        }

        menu_rows += 3;
        menu = menu
            .child(item(
                "ctx/rename",
                "ui-pencil",
                tr("effects.renameEffect2"),
                false,
                Box::new(move |s| {
                    s.select_node(nid_ren.clone());
                    s.effect_rename_node_id = Some(nid_ren.clone());
                    s.effect_rename_edit = crate::text_field::TextEdit::new(&cur_title);
                }),
            ))
            .child(item(
                "ctx/replace",
                "ui-swap",
                tr("effects.replaceEffect"),
                false,
                Box::new(move |s| {
                    s.open_fx_picker(PickerTarget::ReplaceNode(nid2.clone()));
                }),
            ))
            .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
            .child(item(
                "ctx/remove",
                "ui-trash",
                tr("common.removeEffect"),
                true,
                Box::new(move |s| s.proto.remove_node(&mut s.client, &nid3)),
            ));
    } else if (is_mixer || is_splitter)
        && let Some((split_id, mix_id)) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| find_paired_split_for_node(&p.graph, &node_id))
    {
        menu_rows += 1;
        menu = menu
            .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
            .child(item(
                "ctx/collapse",
                "ui-trash",
                tr("effects.collapseParallelSplit"),
                true,
                Box::new(move |s| s.proto.collapse_split(&split_id, &mix_id)),
            ));
    }

    let menu_w = s.fit_w(200.0);
    let est_h = ((menu_rows as f32) * 32.0 + 24.0).min(s.dialog_room());
    let mx = ctx.x.clamp(8.0, (s.right_edge() - menu_w - 8.0).max(8.0));
    let my = ctx.y.clamp(8.0, (s.bottom_edge() - est_h - 8.0).max(8.0));

    el().key("ctx-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.context_menu = None)
        .child(menu.absolute(mx, my))
}
