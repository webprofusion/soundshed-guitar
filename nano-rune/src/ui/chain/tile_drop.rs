//! What a chain block takes when something is dropped on it: another block (it moves there), an
//! effect from the FX library (it replaces this one), a model or IR from the library, or a file.

use super::*;
use crate::app_state::LibraryResourceDrag;

fn takes(s: &AppState, node_id: &str, payload: &dyn std::any::Any) -> bool {
    if let Some(d) = payload.downcast_ref::<ChainNodeDrag>() {
        return d.node_id != node_id;
    }

    if let Some(d) = payload.downcast_ref::<LibraryResourceDrag>() {
        return s.resource_drop_slot_of(node_id, &d.resource_type).is_some();
    }

    payload.is::<FxLibraryDrag>()
}

/// Whether the model or IR being dragged could be dropped on this block, which is marked while it is.
pub(super) fn takes_dragged_resource(s: &AppState, node_id: &str) -> bool {
    s.dragging_library
        .as_ref()
        .is_some_and(|d| s.resource_drop_slot_of(node_id, &d.resource_type).is_some())
}

/// Makes a block's tile or card take drops. `hover_key` is what it is called in `drag_hover_target`.
pub(super) fn with_node_drops(tile: El, node_id: &str, visual_index: usize, hover_key: &str) -> El {
    let (id_accepts, id_node, id_fx, id_resource) = (
        node_id.to_string(),
        node_id.to_string(),
        node_id.to_string(),
        node_id.to_string(),
    );
    let (id_files, id_drop) = (node_id.to_string(), node_id.to_string());
    let (key_payload, key_file) = (hover_key.to_string(), hover_key.to_string());
    let set_hover = |s: &mut AppState, key: &str, over: bool| {
        if over {
            s.drag_hover_target = Some(key.to_string());
        } else if s.drag_hover_target.as_deref() == Some(key) {
            s.drag_hover_target = None;
        }
    };

    tile.accepts_payload(move |s: &AppState, payload| takes(s, &id_accepts, payload))
        .on_payload_hover(move |s: &mut AppState, hover, _tx| set_hover(s, &key_payload, !hover.left()))
        .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
            node_card::apply_node_drop_on_node(s, &drag.node_id, drag.visual_index, &id_node, visual_index);
        })
        .on_payload_drop_as::<AppState, FxLibraryDrag>(move |s, drag, _pt, _tx| {
            s.drag_hover_target = None;
            apply_fx_picker_entry_keep_open(s, &PickerTarget::ReplaceNode(id_fx.clone()), &drag.entry);
        })
        .on_payload_drop_as::<AppState, LibraryResourceDrag>(move |s, drag, _pt, _tx| {
            crate::ui::library::drop::drop_on_node(s, &id_resource, drag);
        })
        .on_drop_files(move |s: &mut AppState, files, _tx| {
            if let Some(file) = files.first() {
                s.drop_file_on_node(file, &id_drop, None);
            }
        })
        .accepts_drag(move |s: &AppState, files| s.node_takes_files(&id_files, files))
        .on_drop_hover(move |s: &mut AppState, over, _tx| set_hover(s, &key_file, over))
}
