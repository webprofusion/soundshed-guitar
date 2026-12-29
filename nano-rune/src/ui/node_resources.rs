//! The model, IR and other resource slots of an effect, as its panel and its custom layouts show
//! them (`resourceSelector.ts`).

use crate::app_state::{AppState, DropdownItem, dropped_resource_type};
use crate::i18n::{tr, tr_args};
use crate::layouts::{LayoutResourceSlot, layout_resource_slots};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb};
use crate::ui::resource_rows::build_inline_resource_slot;
use crate::ui::widgets::{ButtonLook, dropdown, skinned_button};
use rune::{El, col, row, text};
use std::rc::Rc;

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

    if !matches!(resource_type, "nam" | "ir") {
        return file_slot(s, node, resource_type, index, &cur_id, &cur_file_path, theme);
    }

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
    let is_cab = node.node_type.eq_ignore_ascii_case(GUID_IR_CAB);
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
    let control = build_inline_resource_slot(
        s,
        theme,
        &node.id,
        resource_type,
        index,
        slot_category,
        cur_id,
        cur_file_path,
        // The cabinet's second IR is the one slot an effect can do without.
        index == 1 && is_cab,
        // A composite's slots are its inner effects', which have no list of their own to step in.
        is_cab || info.exposed_resources.is_empty(),
        prev_id,
        next_id,
    );

    // A file dropped here goes into this slot, whichever the effect's others hold.
    let (kind, node_id) = (resource_type.to_string(), node.id.clone());
    control
        .accepts_files(move |path| dropped_resource_type(path) == Some(kind.as_str()))
        .on_drop_files(move |s: &mut AppState, files, _tx| {
            if let Some(file) = files.first() {
                s.drop_file_on_node(file, &node_id, Some(index));
            }
        })
}

/// A slot for something with no browser of its own, such as a Custom Effect's module: the library's
/// entries in a list, with Clear and Browse for a file.
fn file_slot(
    s: &AppState,
    node: &GraphNode,
    resource_type: &str,
    index: i32,
    cur_id: &str,
    cur_file_path: &str,
    theme: &Theme,
) -> El {
    let empty = tr("layouts.noResourceSelected");
    let file_name = cur_file_path.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut items = vec![DropdownItem::new(empty, cur_id.is_empty() && cur_file_path.is_empty())];
    let mut ids = vec![Some(String::new())];
    let mut shown = empty.to_string();

    for r in s.client.resources.get(resource_type).into_iter().flatten() {
        let selected = r.id == cur_id && cur_file_path.is_empty();

        if selected {
            shown.clone_from(&r.name);
        }

        items.push(DropdownItem::new(r.name.as_str(), selected));
        ids.push(Some(r.id.clone()));
    }

    if !cur_file_path.is_empty() {
        shown = tr_args("library.custom", &[("pop", &file_name)]);
        items.push(DropdownItem::new(shown.as_str(), true));
        ids.push(None);
    } else if !cur_id.is_empty() && shown == empty {
        shown = tr_args("effects.fileMissing", &[("name", &cur_id)]);
    }

    let has_resource = !cur_id.is_empty() || !cur_file_path.is_empty();
    let button =
        |name: &str, icon: &'static str, help: &'static str, disabled: bool, press: Rc<dyn Fn(&mut AppState)>| {
            skinned_button(
                &format!("res/{name}/{}/{index}", node.id),
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some(icon),
                None,
                Some(28.0),
                28.0,
                12.0,
                disabled,
                move |s| press(s),
            )
            .help(help)
        };
    let set = {
        let (nid, rt) = (node.id.clone(), resource_type.to_string());
        Rc::new(move |s: &mut AppState, id: &str| {
            s.proto.set_node_resource(&mut s.client, &nid, &rt, id, index);
        })
    };
    let clear = {
        let set = set.clone();
        Rc::new(move |s: &mut AppState| set(s, ""))
    };
    let browse = {
        let (nid, rt) = (node.id.clone(), resource_type.to_string());
        Rc::new(move |s: &mut AppState| s.proto.browse_node_resource(&nid, &rt, index))
    };
    row()
        .w_full()
        .gap(5.0)
        .center_y()
        .child(
            dropdown(
                &format!("res/pick/{}/{index}", node.id),
                s,
                theme,
                &shown,
                None,
                28.0,
                items,
                move |s, i| {
                    if let Some(Some(id)) = ids.get(i) {
                        set(s, id);
                    }
                },
            )
            .grow(1.0)
            .min_w(0.0)
            .help(if s.client.is_preview_file(cur_file_path) {
                String::new()
            } else {
                cur_file_path.to_string()
            }),
        )
        .child(button(
            "clear",
            "ui-close",
            tr("library.clearSelectedResource"),
            !has_resource,
            clear,
        ))
        .child(button("browse", "ui-folder", tr("common.browseForFile"), false, browse))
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
/// `compact`: each no wider than what it holds, in the middle, as over a layout; else as wide as the panel.
pub fn build_resource_slots(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    compact: bool,
    theme: &Theme,
) -> Option<El> {
    let slots = node_slots(info);

    if slots.is_empty() {
        return None;
    }

    // The only one there is names itself by what is in it, where a phone on its side needs the line.
    let named = slots.len() > 1 || !s.is_phone() || s.is_narrow();
    let rows = (0..).zip(slots).map(|(index, slot)| {
        let card = col()
            .min_w(if s.is_wide() { 260.0 } else { 0.0 })
            .padding(match (s.is_wide(), named) {
                (true, _) => 14.0,
                (_, true) => 8.0,
                _ => 5.0,
            })
            .gap(8.0)
            .children(named.then(|| {
                text(slot.name.to_uppercase())
                    .font(theme.control_text_style(&theme.skin.group_title))
                    .color(argb(theme.skin.group_title.colour))
            }))
            .child(resource_slot_control(s, node, info, &slot.resource_type, index, theme));
        let card = if compact { card } else { card.w_full() };
        let card = apply_control_box(card, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)));
        row().w_full().justify_center().child(card)
    });
    Some(col().w_full().gap(10.0).children(rows))
}

/// What an empty control is called when neither the layout nor the slot names it.
pub fn slot_name(slot: &LayoutResourceSlot) -> String {
    if slot.name.is_empty() {
        tr("common.resource").to_string()
    } else {
        slot.name.clone()
    }
}
