//! Custom rendering island: Signal Chain DAG canvas (wrapped multi-row cables with live RMS glow,
//! arrowheads, `+` insert dots, parallel split/join rails, skinned node cards with equipment
//! artwork overhang, telemetry LEDs, and drag-and-drop reordering).

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::chain_layout::{ChainBranch, ChainItem, build_chain_layout};
use crate::custom::widgets::icon_el;
use crate::layouts::{parse_preference_rules, resolve_layout_for_node};
use crate::model::*;
use crate::theme::{
    Theme, apply_control_box, argb, backdrop_layers, branch_colour, color_to_argb,
    node_class_accent, saturate, set_alpha,
};
use rune::{
    Color, Cursor, El, LineCap, Path, ScrollSpec, Shape, SurfaceFit, canvas, col, el, row, text,
};

#[derive(Clone, Debug)]
struct ChainNodeDrag {
    node_id: String,
    visual_index: usize,
}

pub fn find_paired_split_for_node(graph: &SignalGraph, node_id: &str) -> Option<(String, String)> {
    let layout = build_chain_layout(graph);
    fn walk(items: &[ChainItem], target: &str) -> Option<(String, String)> {
        for it in items {
            if let ChainItem::Parallel {
                split_node_id,
                join_node_id,
                branches,
                ..
            } = it
            {
                if split_node_id == target || join_node_id == target {
                    return Some((split_node_id.clone(), join_node_id.clone()));
                }
                for b in branches {
                    if let Some(found) = walk(&b.items, target) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }
    walk(&layout.items, node_id)
}

fn node_visual_order(preset: &Preset) -> Vec<String> {
    let layout = build_chain_layout(&preset.graph);
    fn collect(items: &[ChainItem], out: &mut Vec<String>) {
        for it in items {
            match it {
                ChainItem::Node { node_id } => out.push(node_id.clone()),
                ChainItem::Parallel {
                    split_node_id,
                    join_node_id,
                    branches,
                    ..
                } => {
                    out.push(split_node_id.clone());
                    for b in branches {
                        collect(&b.items, out);
                    }
                    out.push(join_node_id.clone());
                }
            }
        }
    }
    let mut out = Vec::new();
    collect(&layout.items, &mut out);
    out
}

const PLAIN_CARD_H: f32 = 72.0;
const THUMB_CARD_H: f32 = 86.0;
const ROW_H: f32 = 94.0;
const CONNECTOR_W: f32 = 36.0;
const ICON_CARD_SZ: f32 = 42.0;

fn visible_color(c: Color) -> bool {
    c.a > 0.004
}

fn card_width_for(name: &str, detail: &str, icons_mode: bool) -> f32 {
    if icons_mode {
        return ICON_CARD_SZ;
    }
    let nc = name.chars().count() as f32;
    let dc = detail.chars().count() as f32;
    let wanted = (nc * 7.8).max(dc * 5.0).min(164.0) + 28.0;
    wanted.clamp(82.0, 192.0)
}

fn estimate_item_width(s: &AppState, item: &ChainItem, icons_mode: bool) -> f32 {
    match item {
        ChainItem::Node { node_id } => {
            if icons_mode {
                return ICON_CARD_SZ;
            }
            if node_id == INPUT_NODE_ID || node_id == OUTPUT_NODE_ID {
                return 76.0;
            }
            if let Some(node) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id)) {
                let name = s.client.node_display_name(node);
                let sub = s.client.node_subtitle(node);
                card_width_for(&name, &sub, false)
            } else {
                92.0
            }
        }
        ChainItem::Parallel { branches, .. } => {
            let max_branch_w = branches
                .iter()
                .map(|b| {
                    let items_w: f32 = b.items.iter().map(|it| estimate_item_width(s, it, icons_mode)).sum();
                    let cables_w = b.edges.len().max(1) as f32 * CONNECTOR_W;
                    items_w + cables_w + 24.0
                })
                .fold(80.0_f32, f32::max);
            let end_w = if icons_mode { ICON_CARD_SZ } else { 82.0 };
            end_w * 2.0 + 64.0 + max_branch_w
        }
    }
}

pub fn build_chain_rows(s: &AppState, theme: &Theme) -> El {
    let Some(preset) = &s.client.active_preset else {
        return el().w_full().h_full();
    };
    let layout = build_chain_layout(&preset.graph);
    let icons_mode = s.chain_icons_mode;
    let avail_w = if s.is_wide() {
        (s.viewport[0] - 72.0).max(320.0)
    } else {
        (s.viewport[0] - 116.0).min(800.0).max(320.0)
    };

    let mut rows_spec: Vec<(Vec<(Option<GraphEdge>, ChainItem)>, f32)> = Vec::new();
    let mut cur_row: Vec<(Option<GraphEdge>, ChainItem)> = Vec::new();
    let mut cur_w = 0.0_f32;
    let wrap_limit = (avail_w - 36.0).max(260.0);

    for (idx, item) in layout.items.iter().enumerate() {
        let edge = if idx > 0 {
            layout.edges.get(idx - 1).cloned()
        } else {
            None
        };
        let item_w = estimate_item_width(s, item, icons_mode) + 4.0;
        let seg_w = item_w + if edge.is_some() { CONNECTOR_W } else { 0.0 };

        if s.chain_wrap && !cur_row.is_empty() && cur_w + seg_w > wrap_limit {
            rows_spec.push((cur_row, cur_w));
            cur_row = vec![(edge, item.clone())];
            cur_w = seg_w;
        } else {
            cur_row.push((edge, item.clone()));
            cur_w += seg_w;
        }
    }
    if !cur_row.is_empty() {
        rows_spec.push((cur_row, cur_w));
    }

    let cable_col = theme.cable_colour();
    let row_count = rows_spec.len();
    let max_row_w = rows_spec.iter().map(|(_, w)| *w).fold(0.0_f32, f32::max);
    let fits_centered = max_row_w <= avail_w;
    let mut stack = col()
        .role("region")
        .label("Signal chain")
        .w_full()
        .px(18.0)
        .py(4.0)
        .gap(0.0);
    if fits_centered {
        stack = stack.items_center();
    } else {
        stack = stack.items_start();
    }

    for (r_idx, (segments, row_w)) in rows_spec.into_iter().enumerate() {
        let has_next_row = r_idx + 1 < row_count;
        let has_prev_row = r_idx > 0;

        let mut row_el = row().center_y().gap(0.0);
        if has_prev_row {
            row_el = row_el.child(build_wrap_left_in(cable_col, icons_mode));
        }

        for (seg_idx, (edge_opt, item)) in segments.into_iter().enumerate() {
            if let Some(edge) = edge_opt {
                row_el = row_el.child(build_connector(
                    s,
                    theme,
                    &edge,
                    cable_col,
                    icons_mode,
                    format!("edge/{r_idx}/{seg_idx}/{}->{}", edge.from, edge.to),
                ));
            }
            row_el = row_el.child(build_chain_item(s, theme, &item, icons_mode));
        }

        if has_next_row {
            row_el = row_el.child(build_wrap_right_out(cable_col, icons_mode));
        }
        stack = stack.child(row_el);

        if has_next_row {
            let span_w = (row_w + 32.0).min(avail_w).max(200.0);
            stack = stack.child(build_wrap_return_bar(span_w, cable_col));
        }
    }

    if s.chain_wrap {
        col().w_full().h_full().min_h(0.0).scroll(ScrollSpec::default()).child(stack)
    } else {
        row().w_full().h_full().min_w(0.0).scroll_x().center_y().child(stack)
    }
}

fn build_wrap_right_out(cable_col: Color, icons_mode: bool) -> El {
    let h = if icons_mode { ICON_CARD_SZ + 12.0 } else { ROW_H };
    let w = 18.0;
    let mid = h * 0.5;
    let p = Path::new()
        .move_to([0.0, mid])
        .line_to([8.0, mid])
        .quad_to([16.0, mid], [16.0, mid + 8.0])
        .line_to([16.0, h]);
    let sh = Shape::new().view_box(w, h).stroke_path(&p, 2.0, LineCap::Round, cable_col);
    canvas(sh).size(w, h)
}

fn build_wrap_left_in(cable_col: Color, icons_mode: bool) -> El {
    let h = if icons_mode { ICON_CARD_SZ + 12.0 } else { ROW_H };
    let w = 18.0;
    let mid = h * 0.5;
    let p = Path::new()
        .move_to([2.0, 0.0])
        .line_to([2.0, mid - 8.0])
        .quad_to([2.0, mid], [10.0, mid])
        .line_to([w, mid]);
    let sh = Shape::new().view_box(w, h).stroke_path(&p, 2.0, LineCap::Round, cable_col);
    canvas(sh).size(w, h)
}

fn build_wrap_return_bar(width: f32, cable_col: Color) -> El {
    let h = 18.0;
    let p = Path::new()
        .move_to([width - 2.0, 0.0])
        .line_to([width - 2.0, 3.0])
        .quad_to([width - 2.0, 9.0], [width - 10.0, 9.0])
        .line_to([10.0, 9.0])
        .quad_to([2.0, 9.0], [2.0, 15.0])
        .line_to([2.0, h]);
    let sh = Shape::new()
        .view_box(width, h)
        .stroke_path(&p, 2.0, LineCap::Round, cable_col);
    canvas(sh).size(width, h)
}

fn build_connector(
    s: &AppState,
    theme: &Theme,
    edge: &GraphEdge,
    cable_col: Color,
    icons_mode: bool,
    key: String,
) -> El {
    let w = if icons_mode { 26.0 } else { CONNECTOR_W };
    let h = if icons_mode { ICON_CARD_SZ } else { PLAIN_CARD_H };
    let mid = h * 0.5;

    let is_drop_hover = s.drag_hover_target.as_deref() == Some(key.as_str());
    let upstream_rms = if edge.from == INPUT_NODE_ID {
        s.client.telemetry.input.rms_db
    } else {
        s.client
            .telemetry
            .nodes
            .get(&edge.from)
            .map(|r| r.rms_db)
            .unwrap_or(-120.0)
    };
    let flow_energy = (((upstream_rms + 54.0) / 48.0).clamp(0.0, 1.0)) as f32;
    let draw_col = if is_drop_hover {
        theme.accent()
    } else if flow_energy > 0.04 {
        crate::theme::mix(cable_col, theme.accent(), (flow_energy * 0.85).clamp(0.0, 0.85))
    } else {
        cable_col
    };
    let stroke_w = if is_drop_hover {
        3.0
    } else if flow_energy > 0.04 {
        1.8 + flow_energy * 1.1
    } else {
        1.8
    };
    let arrow = Path::new()
        .move_to([w - 6.0, mid - 4.0])
        .line_to([w - 1.5, mid])
        .line_to([w - 6.0, mid + 4.0]);

    let sh = Shape::new()
        .view_box(w, h)
        .line([0.0, mid], [w - 2.0, mid], stroke_w, LineCap::Butt, draw_col)
        .stroke_path(&arrow, stroke_w, LineCap::Round, draw_col);

    let edge_clone = edge.clone();
    let edge_accept = edge.clone();
    let edge_drop = edge.clone();
    let hover_key = key.clone();
    let plus_dot = el()
        .key(format!("{key}/plus"))
        .role("button")
        .label("Insert effect on cable")
        .focusable(true)
        .size(16.0, 16.0)
        .radius(8.0)
        .center()
        .absolute((w - 16.0) * 0.5 - 2.0, mid - 8.0)
        .fill(if is_drop_hover { theme.accent() } else { theme.bar() })
        .border(1.0, if is_drop_hover { theme.accent() } else { set_alpha(cable_col, 0.65) })
        .hover_fill(theme.accent())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help("Click to insert effect · Right-click to split parallel")
        .on_press(move |s: &mut AppState| {
            s.close_all_popovers();
            s.effect_picker = Some(PickerTarget::InsertOnEdge(edge_clone.clone()));
        })
        .on_secondary_press({
            let edge_sp = edge.clone();
            move |s: &mut AppState, _ev, _tx| {
                s.proto.split_edge(&edge_sp);
            }
        })
        .child(icon_el(
            &s.assets,
            "ui-plus",
            9.0,
            if is_drop_hover { theme.on_accent() } else { theme.text_secondary() },
        ));

    let mut conn = el()
        .key(key)
        .size(w, h)
        .accepts_payload(move |_s: &AppState, payload| {
            payload
                .downcast_ref::<ChainNodeDrag>()
                .is_some_and(|d| d.node_id != edge_accept.from && d.node_id != edge_accept.to)
        })
        .on_payload_hover(move |s: &mut AppState, hover, _tx| {
            if hover.left() {
                if s.drag_hover_target.as_deref() == Some(hover_key.as_str()) {
                    s.drag_hover_target = None;
                }
            } else {
                s.drag_hover_target = Some(hover_key.clone());
            }
        })
        .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
            s.dragging_node_id = None;
            s.drag_hover_target = None;
            s.proto.reorder_node_to_edge(&mut s.client, &drag.node_id, &edge_drop);
        })
        .child(canvas(sh).size(w, h))
        .child(plus_dot);

    if is_drop_hover {
        conn = conn.child(
            el().w(3.0)
                .h(h * 0.72)
                .radius(1.5)
                .absolute((w - 3.0) * 0.5 - 2.0, h * 0.14)
                .fill(theme.accent()),
        );
    }
    conn
}

fn build_chain_item(s: &AppState, theme: &Theme, item: &ChainItem, icons_mode: bool) -> El {
    match item {
        ChainItem::Node { node_id } => build_node_card(s, theme, node_id, icons_mode),
        ChainItem::Parallel {
            split_node_id,
            join_node_id,
            branches,
            ..
        } => build_parallel_block(s, theme, split_node_id, join_node_id, branches, icons_mode),
    }
}

fn build_parallel_block(
    s: &AppState,
    theme: &Theme,
    split_id: &str,
    join_id: &str,
    branches: &[ChainBranch],
    icons_mode: bool,
) -> El {
    let mut branch_col = col().gap(8.0).padding(6.0);
    for (b_idx, branch) in branches.iter().enumerate() {
        let bcol = branch_colour(b_idx);
        let branch_key = format!("branch/{split_id}/{b_idx}");
        let is_branch_hover = s.drag_hover_target.as_deref() == Some(branch_key.as_str());
        let drop_edge = branch.edges.last().or_else(|| branch.edges.first()).cloned();
        let mut brow = row()
            .key(branch_key.clone())
            .px(8.0)
            .py(4.0)
            .min_w(72.0)
            .center_y()
            .radius(8.0)
            .fill(set_alpha(
                if is_branch_hover { theme.accent() } else { bcol },
                if is_branch_hover { 0.2 } else { 0.08 },
            ))
            .border(
                if is_branch_hover { 1.5 } else { 1.0 },
                if is_branch_hover { theme.accent() } else { set_alpha(bcol, 0.35) },
            );

        if let Some(edge) = drop_edge {
            let e_acc = edge.clone();
            let e_drop = edge;
            let bkey = branch_key;
            brow = brow
                .accepts_payload(move |_s: &AppState, payload| {
                    payload
                        .downcast_ref::<ChainNodeDrag>()
                        .is_some_and(|d| d.node_id != e_acc.from && d.node_id != e_acc.to)
                })
                .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                    if hover.left() {
                        if s.drag_hover_target.as_deref() == Some(bkey.as_str()) {
                            s.drag_hover_target = None;
                        }
                    } else {
                        s.drag_hover_target = Some(bkey.clone());
                    }
                })
                .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
                    s.dragging_node_id = None;
                    s.drag_hover_target = None;
                    s.proto.reorder_node_to_edge(&mut s.client, &drag.node_id, &e_drop);
                });
        }

        for (idx, it) in branch.items.iter().enumerate() {
            if let Some(edge) = branch.edges.get(idx) {
                brow = brow.child(build_connector(
                    s,
                    theme,
                    edge,
                    bcol,
                    icons_mode,
                    format!("bedge/{split_id}/{b_idx}/{idx}"),
                ));
            }
            brow = brow.child(build_chain_item(s, theme, it, icons_mode));
        }
        if let Some(last_edge) = branch.edges.last() {
            if branch.items.is_empty() || branch.edges.len() > branch.items.len() {
                brow = brow.child(build_connector(
                    s,
                    theme,
                    last_edge,
                    bcol,
                    icons_mode,
                    format!("bedge/{split_id}/{b_idx}/tail"),
                ));
            }
        }
        branch_col = branch_col.child(brow);
    }

    let branch_box = el()
        .radius(10.0)
        .border(1.0, set_alpha(theme.text_muted(), 0.45))
        .border_dash(4.0, 4.0)
        .child(branch_col);

    let branch_n = branches.len().max(2);
    let rail_h = (branch_n as f32) * (if icons_mode { 56.0 } else { 96.0 });
    let make_rail = |is_split: bool| {
        let mut sh = Shape::new().view_box(24.0, rail_h);
        let mid_y = rail_h * 0.5;
        for i in 0..branch_n {
            let y = rail_h * ((i as f32 + 0.5) / branch_n as f32);
            let col = branch_colour(i);
            let p = if is_split {
                Path::new()
                    .move_to([0.0, mid_y])
                    .cubic_to([12.0, mid_y], [12.0, y], [24.0, y])
            } else {
                Path::new()
                    .move_to([0.0, y])
                    .cubic_to([12.0, y], [12.0, mid_y], [24.0, mid_y])
            };
            sh = sh.stroke_path(&p, 2.0, LineCap::Round, col);
        }
        canvas(sh).size(24.0, rail_h)
    };

    row()
        .center_y()
        .gap(0.0)
        .child(build_node_card(s, theme, split_id, icons_mode))
        .child(make_rail(true))
        .child(branch_box)
        .child(make_rail(false))
        .child(build_node_card(s, theme, join_id, icons_mode))
}

fn build_node_card(s: &AppState, theme: &Theme, node_id: &str, icons_mode: bool) -> El {
    let is_input = node_id == INPUT_NODE_ID;
    let is_output = node_id == OUTPUT_NODE_ID;
    let is_boundary = is_input || is_output;
    let selected = s.selected_node_id == node_id;

    let node = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(node_id));

    let enabled = node.map(|n| n.enabled).unwrap_or(true);
    let effect_info = node.and_then(|n| s.client.find_effect_type(&n.node_type));
    let category = effect_info.map(|e| e.category.as_str()).unwrap_or("utility");

    let node_class = if is_input {
        "delay"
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
        "INPUT".to_string()
    } else if is_output {
        "OUTPUT".to_string()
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
        s.assets.presentation.icon_for(&n.node_type, category)
    } else {
        "gear".to_string()
    };

    let equip_img = if !is_boundary && !icons_mode {
        node.and_then(|n| {
            let rules = parse_preference_rules(s.client.ext.app_settings.get("ui.effectLayoutPreferences"));
            let disp = s.client.node_display_name(n);
            let resolved_thumb = resolve_layout_for_node(
                &s.client.ext.layout_library,
                &rules,
                n,
                effect_info,
                &disp,
                &s.client.active_preset_id,
            )
            .filter(|e| !e.layout.thumbnail_data_url.is_empty())
            .and_then(|e| s.assets.image_data_url(&e.layout_id, &e.layout.thumbnail_data_url, 128.0));
            resolved_thumb.or_else(|| {
                s.assets
                    .presentation
                    .equipment_image(&n.node_type, category)
                    .and_then(|rel| s.assets.image_sized(&rel, 128.0, 1.5))
            })
        })
    } else {
        None
    };

    let is_protected = is_boundary
        || node.is_some_and(|n| is_splitter_type(&n.node_type) || n.node_type.eq_ignore_ascii_case(GUID_MIXER));
    let visual_index = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| node_visual_order(p).iter().position(|id| id == node_id))
        .unwrap_or(0);
    let is_being_dragged = s.dragging_node_id.as_deref() == Some(node_id);
    let node_drop_key = format!("node-drop/{node_id}");
    let is_drop_hover = s.drag_hover_target.as_deref() == Some(node_drop_key.as_str());

    let reading = if is_input {
        s.client.telemetry.input
    } else if is_output {
        s.client.telemetry.output
    } else {
        s.client.telemetry.nodes.get(node_id).copied().unwrap_or_default()
    };
    let led_col = if !enabled {
        Color::TRANSPARENT
    } else if reading.clipped {
        theme.error()
    } else if reading.peak_db > -60.0 {
        theme.success()
    } else {
        set_alpha(theme.text_muted(), 0.45)
    };

    let a11y_name = if enabled {
        format!("{title} effect")
    } else {
        format!("{title} effect (bypassed)")
    };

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

    if icons_mode {
        let nid = node_id.to_string();
        let mut tile = el()
            .key(format!("node-tile/{node_id}"))
            .role("button")
            .label(a11y_name)
            .checked(selected)
            .focusable(true)
            .size(ICON_CARD_SZ, ICON_CARD_SZ)
            .center()
            .radius(9.0)
            .fill(theme.card())
            .border(
                if selected || is_drop_hover { 2.0 } else { 1.0 },
                if is_drop_hover {
                    theme.accent()
                } else if missing {
                    theme.error()
                } else if selected {
                    accent
                } else {
                    set_alpha(accent, 0.55)
                },
            )
            .opacity(if is_being_dragged { 0.35 } else if enabled { 1.0 } else { 0.45 })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.select_node(nid.clone()))
            .child(icon_el(&s.assets, &icon_name, 19.0, accent));
        if !is_protected {
            let drag_nid = node_id.to_string();
            let drag_lbl = title.clone();
            let acc_nid = node_id.to_string();
            let drop_nid = node_id.to_string();
            let hkey = node_drop_key.clone();
            tile = tile
                .drag_payload(ChainNodeDrag { node_id: drag_nid.clone(), visual_index })
                .drag_preview_label(drag_lbl)
                .on_payload_drag_start(move |s: &mut AppState, _p, _tx| {
                    s.dragging_node_id = Some(drag_nid.clone());
                })
                .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                    s.dragging_node_id = None;
                    s.drag_hover_target = None;
                })
                .accepts_payload(move |_s: &AppState, payload| {
                    payload.downcast_ref::<ChainNodeDrag>().is_some_and(|d| d.node_id != acc_nid)
                })
                .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                    if hover.left() {
                        if s.drag_hover_target.as_deref() == Some(hkey.as_str()) {
                            s.drag_hover_target = None;
                        }
                    } else {
                        s.drag_hover_target = Some(hkey.clone());
                    }
                })
                .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
                    apply_node_drop_on_node(s, &drag.node_id, drag.visual_index, &drop_nid, visual_index);
                });
        }
        if visible_color(led_col) {
            tile = tile.child(
                el().size(5.0, 5.0)
                    .radius(2.5)
                    .fill(led_col)
                    .absolute(ICON_CARD_SZ - 9.0, ICON_CARD_SZ - 9.0),
            );
        }
        return tile;
    }

    let card_w = if is_boundary {
        76.0
    } else {
        card_width_for(&title, &subtitle, false)
    };
    let has_thumb = equip_img.is_some();
    let card_h = if has_thumb { THUMB_CARD_H } else { PLAIN_CARD_H };

    let mut card_box = node_skin.face.box_;
    if is_drop_hover {
        card_box.border = 2.0;
        card_box.border_colour = color_to_argb(theme.accent());
        card_box.ring = 3.0;
        card_box.ring_colour = color_to_argb(set_alpha(theme.accent(), 0.35));
    } else if missing {
        card_box.border = 1.5;
        card_box.border_colour = theme.t().error;
    } else if !node_skin.fixed_border {
        let border_col = if selected {
            accent
        } else {
            set_alpha(accent, 0.52)
        };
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

    card = apply_control_box(card, &card_box, Some(10.0));
    for layer in backdrop_layers(node_bd, 10.0, |rel| s.assets.image(rel)) {
        card = card.child(layer);
    }

    if enabled && !theme.is_light() {
        card = card.child(
            el().absolute(0.0, card_h - 22.0)
                .w(card_w)
                .h(22.0)
                .radius(10.0)
                .gradient(Color::TRANSPARENT, set_alpha(accent, if selected { 0.14 } else { 0.07 })),
        );
    }

    if let Some(px) = equip_img {
        let tw = 48.0;
        let th = 32.0;
        card = card.child(
            el().size(tw, th)
                .absolute((card_w - tw) * 0.5, -5.0)
                .radius(5.0)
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

    let name_col = argb(node_skin.name.colour);
    let detail_col = argb(node_skin.detail);
    card = card.child(
        text(&title)
            .font(theme.control_text_style(&node_skin.name))
            .color(name_col)
            .truncate()
            .max_w(card_w - 18.0),
    );

    if !subtitle.is_empty() {
        card = card.child(
            text(subtitle)
                .font(theme.ui_font(8.5, 500.0))
                .color(detail_col)
                .truncate()
                .max_w(card_w - 18.0),
        );
    }

    if !arch_badge.is_empty() {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .fill(set_alpha(accent, 0.22))
                .border(1.0, set_alpha(accent, 0.45))
                .child(text(arch_badge).font(theme.ui_font(7.5, 700.0)).color(accent)),
        );
    }

    if visible_color(led_col) {
        card = card.child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(led_col)
                .absolute(card_w - 12.0, card_h - 12.0),
        );
    }

    if missing {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .absolute(6.0, card_h - 17.0)
                .fill(set_alpha(theme.error(), 0.25))
                .border(1.0, theme.error())
                .help("Missing model or IR file — click node to reload or replace")
                .child(text("⚠").font(theme.ui_font(8.5, 700.0)).color(theme.error())),
        );
    } else if !enabled && !is_boundary {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .absolute(6.0, card_h - 17.0)
                .fill(set_alpha(theme.bg(), 0.85))
                .border(1.0, set_alpha(theme.text_muted(), 0.45))
                .child(text("OFF").font(theme.ui_font(7.5, 700.0)).color(theme.text_muted())),
        );
    }

    if !is_boundary {
        let rest_op = if selected || !enabled { 0.9 } else { 0.0 };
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
                "Collapse parallel split"
            } else {
                "Remove effect (Delete)"
            };
            let remove_btn = el()
                .key(format!("node/{node_id}/rm"))
                .role("button")
                .label(format!("Remove {title}"))
                .size(16.0, 16.0)
                .radius(8.0)
                .center()
                .absolute(5.0, 5.0)
                .fill(set_alpha(theme.bg(), 0.8))
                .border(1.0, theme.border())
                .hover_fill(theme.error())
                .group_opacity(if selected { 0.85 } else { 0.0 }, 1.0)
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
            .role("switch")
            .label(format!("Power {title}"))
            .checked(enabled)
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
            .help(if enabled { "Bypass effect (Space)" } else { "Enable effect (Space)" })
            .on_press(move |s: &mut AppState| {
                s.proto.set_node_bypassed(&mut s.client, &nid_bp, enabled);
            })
            .child(icon_el(
                &s.assets,
                "ui-power",
                9.0,
                if enabled { theme.success() } else { theme.error() },
            ));

        card = card.child(power_btn);
    }

    if is_being_dragged {
        card = card.opacity(0.35);
    } else if !enabled {
        card = card.opacity(0.48);
    }

    let nid_click = node_id.to_string();
    let nid_dbl = node_id.to_string();
    let nid_ctx = node_id.to_string();
    card = card
        .role("button")
        .label(a11y_name)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut AppState| {
            s.select_node(nid_click.clone());
        })
        .on_double_press(move |s: &mut AppState| {
            let protected = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid_dbl))
                .is_some_and(|n| {
                    crate::model::is_splitter_type(&n.node_type)
                        || crate::model::is_mixer_type(&n.node_type)
                });
            if !is_boundary && !protected {
                s.close_all_popovers();
                s.effect_picker = Some(PickerTarget::ReplaceNode(nid_dbl.clone()));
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
        let acc_nid = node_id.to_string();
        let drop_nid = node_id.to_string();
        let hkey = node_drop_key;
        card = card
            .drag_payload(ChainNodeDrag { node_id: drag_nid.clone(), visual_index })
            .drag_preview_label(drag_lbl)
            .on_payload_drag_start(move |s: &mut AppState, _p, _tx| {
                s.dragging_node_id = Some(drag_nid.clone());
            })
            .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                s.dragging_node_id = None;
                s.drag_hover_target = None;
            })
            .accepts_payload(move |_s: &AppState, payload| {
                payload.downcast_ref::<ChainNodeDrag>().is_some_and(|d| d.node_id != acc_nid)
            })
            .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                if hover.left() {
                    if s.drag_hover_target.as_deref() == Some(hkey.as_str()) {
                        s.drag_hover_target = None;
                    }
                } else {
                    s.drag_hover_target = Some(hkey.clone());
                }
            })
            .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
                apply_node_drop_on_node(s, &drag.node_id, drag.visual_index, &drop_nid, visual_index);
            });
    }

    el().h(ROW_H).center_y().child(card)
}

fn apply_node_drop_on_node(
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
    if target_visual_index < drag_visual_index {
        let incoming: Vec<GraphEdge> = s
            .client
            .active_preset
            .as_ref()
            .map(|p| p.graph.edges.iter().filter(|e| e.to == target_node_id).cloned().collect())
            .unwrap_or_default();
        if incoming.len() == 1 && incoming[0].from != drag_node_id && incoming[0].to != drag_node_id {
            s.proto.reorder_node_to_edge(&mut s.client, drag_node_id, &incoming[0]);
            return;
        }
    }
    s.proto.reorder_node(&mut s.client, drag_node_id, target_node_id);
}
