//! The model, IR and other resource slots of an effect, as its panel and its custom layouts show
//! them (`resourceSelector.ts`).

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::layouts::{LayoutResourceSlot, layout_resource_slots};
use crate::model::*;
use crate::theme::Theme;
use crate::ui::resource_rows::build_inline_resource_slot;
use rune::{El, col, text};

/// The slot's picker, with its step buttons. `index` is the slot's place among the effect's slots.
pub fn resource_slot_control(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    resource_type: &str,
    index: i32,
    theme: &Theme,
) -> El {
    let cur_ref = node.resource_at(index.max(0) as usize);
    let cur_id = cur_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let cur_file_path = cur_ref.map(|r| r.file_path.clone()).unwrap_or_default();

    // Prev/next step through the slot's category (pedal, amp, full rig, cab, reverb), as the WebView does.
    let all_list = s
        .client
        .resources
        .get(resource_type)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let hint = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| crate::model_ext::resource_slot_category_hint(&p.graph, node, &info.category, resource_type));
    let slot_category = crate::model_ext::resource_slot_category(all_list, hint, &cur_id);
    let list = crate::model_ext::resource_slot_nav_list(all_list, hint, &cur_id);
    let pos = list.iter().position(|r| r.id == cur_id).unwrap_or(0);
    let step = |by: usize| {
        if list.is_empty() {
            None
        } else {
            list.get((pos + by) % list.len()).map(|r| r.id.clone())
        }
    };
    let prev_id = step(list.len().saturating_sub(1));
    let next_id = step(1);
    build_inline_resource_slot(
        s,
        theme,
        &node.id,
        resource_type,
        index,
        slot_category,
        cur_id,
        cur_file_path,
        // The cabinet's second IR is the one slot an effect can do without.
        index == 1 && node.node_type.eq_ignore_ascii_case(GUID_IR_CAB),
        prev_id,
        next_id,
    )
}

/// The effect's slots in order, the place of each being its index.
fn node_slots(info: &EffectTypeInfo) -> Vec<LayoutResourceSlot> {
    let slots = layout_resource_slots(info);

    if slots.is_empty() && !info.resource_type.is_empty() {
        let own = EffectTypeInfo {
            requires_resource: true,
            resource_type: info.resource_type.clone(),
            ..Default::default()
        };
        return layout_resource_slots(&own);
    }

    slots
}

/// The slot a layout's control stands for, and its index; none when the effect has no such slot.
pub fn layout_slot(info: &EffectTypeInfo, key: &str) -> Option<(i32, LayoutResourceSlot)> {
    (0..).zip(layout_resource_slots(info)).find(|(_, slot)| slot.key == key)
}

/// Every slot of the effect under its name, or nothing for an effect without any.
pub fn build_resource_slots(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> Option<El> {
    let slots = node_slots(info);

    if slots.is_empty() {
        return None;
    }

    let rows = (0..).zip(slots).map(|(index, slot)| {
        col()
            .w_full()
            .gap(5.0)
            .child(
                text(slot.name.to_uppercase())
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(resource_slot_control(s, node, info, &slot.resource_type, index, theme))
    });
    Some(col().w_full().gap(8.0).children(rows))
}

/// What an empty control is called when neither the layout nor the slot names it.
pub fn slot_name(slot: &LayoutResourceSlot) -> String {
    if slot.name.is_empty() {
        tr("common.resource").to_string()
    } else {
        slot.name.clone()
    }
}
