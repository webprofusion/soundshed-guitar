//! The IR Cabinet's IR list: what one slot's arrows step through, as rows that go into either slot
//! by their A and B buttons or by a drag onto its card (`paramsPanel/irSlotList.ts`).

use super::*;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

/// Rows drawn at once; a filter narrows a longer list.
const MAX_ROWS: usize = 300;

pub(super) fn slot_name(slot: usize) -> &'static str {
    if slot == 0 { tr("common.irA") } else { tr("common.irB") }
}

/// The IRs a slot's arrows step through, by name.
pub(super) fn slot_irs<'a>(s: &'a AppState, node: &GraphNode, slot: usize) -> Vec<&'a LibraryResource> {
    let current = node.resource_at(slot).map_or("", |r| r.resource_id.as_str());
    let all = s.client.resources.get("ir").map_or(&[][..], Vec::as_slice);
    let mut list = resource_slot_nav_list(all, Some("cab"), current);
    list.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));
    list
}

/// Puts an IR of the list in a slot and says so.
pub(super) fn load_into(s: &mut AppState, node_id: &str, ir: &IrListDrag, slot: usize) {
    s.proto
        .set_node_resource(&mut s.client, node_id, "ir", &ir.id, slot as i32);
    s.request_response_if_needed();
    s.client.set_toast(format!("{}: {}", slot_name(slot), ir.name));
}

/// The button that opens the list, at the top of the middle column.
pub(super) fn list_button(s: &AppState, theme: &Theme) -> El {
    skinned_button(
        "ir/slot-drawer",
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some("ui-list"),
        None,
        Some(30.0),
        29.0,
        15.0,
        false,
        |s| s.ir_slot_drawer_open = true,
    )
    .label(tr("effects.showIrList"))
    .help(tr("effects.showTheIrListDrag"))
}

fn matches(ir: &LibraryResource, needle: &str) -> bool {
    needle.is_empty() || ir.name.to_lowercase().contains(needle)
}

pub(super) fn slot_list(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let source = s.ir_list_source.min(1);
    let irs = slot_irs(s, node, source);
    let needle = s.ir_drawer_search.text.trim().to_lowercase();
    let shown: Vec<_> = irs.iter().filter(|ir| matches(ir, &needle)).collect();
    let line = theme.border_medium();

    let tabs = (0..2).map(|slot| {
        let active = slot == source;
        row()
            .key(format!("ir-dl/source{slot}"))
            .role("tab")
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(24.0)
            .px(8.0)
            .center_y()
            .justify_center()
            .radius(theme.corner(4.0))
            .fill(theme.input())
            .border(1.0, if active { theme.accent() } else { line })
            .cursor(Cursor::Pointer)
            .help(tr_args("effects.theListSArrowsStep", &[("slot", &slot_name(slot))]))
            .on_press(move |s: &mut AppState| s.ir_list_source = slot)
            .child(
                text(format!("{} · {}", slot_name(slot), tr("common.library")))
                    .font(theme.ui_font(10.0, 700.0))
                    .color(if active { theme.accent() } else { theme.text_secondary() })
                    .truncate(),
            )
    });
    let close = skinned_button(
        "ir-dl/close",
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some("ui-close"),
        None,
        Some(26.0),
        26.0,
        13.0,
        false,
        |s| s.ir_slot_drawer_open = false,
    )
    .label(tr("effects.hideIrList"))
    .help(tr("effects.hideTheIrList"));
    let note = |words: String| {
        row().px(8.0).py(6.0).child(
            text(words)
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary()),
        )
    };
    let mut rows: Vec<El> = shown
        .iter()
        .take(MAX_ROWS)
        .map(|ir| list_row(s, node, ir, theme))
        .collect();

    if shown.is_empty() {
        rows.push(note(
            if irs.is_empty() {
                tr("effects.noIrsInThisList")
            } else {
                tr("effects.noIrsMatchTheFilter")
            }
            .to_string(),
        ));
    } else if shown.len() > MAX_ROWS {
        rows.push(note(tr_args(
            "effects.showingOfFilterToNarrow",
            &[("shown", &MAX_ROWS), ("count", &shown.len())],
        )));
    }

    let title = row()
        .gap(4.0)
        .child(
            text(tr("common.library"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary()),
        )
        .child(
            text(irs.len().to_string())
                .font(theme.ui_font(11.0, 400.0))
                .color(set_alpha(theme.text_secondary(), 0.7)),
        );
    let search = row()
        .w_full()
        .h(24.0)
        .px(8.0)
        .center_y()
        .radius(theme.corner(4.0))
        .fill(theme.input())
        .border(1.0, line)
        .child(
            text_input(&s.ir_drawer_search, theme.ui_font(11.0, 400.0))
                .single_line()
                .label(tr("effects.filterTheIrList"))
                .help(tr("effects.filterTheIrList"))
                .placeholder(tr("common.filter"), theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.ir_drawer_search),
        );
    let list = col()
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(row().grow(1.0).min_w(0.0).gap(4.0).children(tabs))
                .child(close),
        )
        .child(title)
        .child(search)
        .child(
            col()
                .key(format!("ir-dl/rows{source}"))
                .w_full()
                .max_h(220.0)
                .gap(2.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .label(tr_args("effects.sList", &[("sourceSlot", &slot_name(source))]))
                .children(rows),
        );
    apply_control_box(list, &theme.skin.group, Some(theme.corner(8.0)))
}

fn list_row(s: &AppState, node: &GraphNode, ir: &LibraryResource, theme: &Theme) -> El {
    let loaded = |slot: usize| node.resource_at(slot).is_some_and(|r| r.resource_id == ir.id);
    let payload = IrListDrag {
        id: ir.id.clone(),
        name: ir.name.clone(),
    };
    let badges = (0..2).filter(|&slot| loaded(slot)).map(|slot| {
        row().h(16.0).px(5.0).center_y().radius(8.0).fill(theme.accent()).child(
            text(if slot == 0 { "A" } else { "B" })
                .font(theme.ui_font(9.0, 800.0))
                .color(theme.on_accent()),
        )
    });
    let assign = (0..2).map(|slot| {
        let (nid, ir) = (node.id.clone(), payload.clone());
        let title = tr_args("effects.loadInto", &[("slot", &slot_name(slot))]);
        let letter = if slot == 0 { "A" } else { "B" };
        skinned_button(
            &format!("ir-dl-{}/{}", letter.to_lowercase(), ir.id),
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(letter),
            Some(22.0),
            20.0,
            10.0,
            false,
            move |s| load_into(s, &nid, &ir, slot),
        )
        .label(format!("{title}: {}", payload.name))
        .help(title)
    });
    let rest = if loaded(0) || loaded(1) {
        set_alpha(theme.accent(), 0.14)
    } else {
        Color::TRANSPARENT
    };
    row()
        .key(format!("ir-dl/{}", ir.id))
        .w_full()
        .min_h(26.0)
        .pl(8.0)
        .pr(4.0)
        .py(2.0)
        .gap(4.0)
        .center_y()
        .radius(theme.corner(4.0))
        .fill(rest)
        .hover_fill(set_alpha(theme.accent(), 0.10))
        .cursor(Cursor::Grab)
        .help(tr("effects.dragOntoIrAOr"))
        .drag_payload(payload.clone())
        .drag_preview_label(ir.name.clone())
        .child(
            text(ir.name.as_str())
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(badges)
        .children(assign)
}
