//! What a model or IR dropped on an effect of the chain does (`signalPath/resourceItemDrag.ts`).

use serde_json::json;

use crate::app_state::{AppState, LibraryResourceDrag};
use crate::i18n::{tr, tr_args};

/// Loads what was dropped on a node; false when the node does not take it. A file that is not in
/// the library yet goes into it, and a TONE3000 model is imported first.
pub fn drop_on_node(s: &mut AppState, node_id: &str, d: &LibraryResourceDrag) -> bool {
    s.dragging_library = None;
    s.library_drop_hover = None;
    s.drag_hover_target = None;
    let Some(slot) = s.resource_drop_slot_of(node_id, &d.resource_type) else {
        return false;
    };

    if let Some(remote) = &d.remote {
        let (tone, model) = &**remote;
        crate::ui::tones_t3k::import::load_on_node(s, tone, model.as_ref(), node_id, slot);
        return true;
    }

    if d.library_id.is_empty() {
        let fallback = if d.resource_type == "ir" { "cab" } else { "Local" };
        s.proto.send(
            "saveLocalLibraryResource",
            json!({
                "resourceType": d.resource_type,
                "filePath": d.file_path,
                "name": d.name,
                "category": if d.category.is_empty() { fallback } else { &d.category },
                "metadata": { "provider": "local" },
                "nodeId": node_id,
                "resourceIndex": slot,
            }),
        );
    } else {
        s.proto
            .set_node_resource(&mut s.client, node_id, &d.resource_type, &d.library_id, slot);
        s.request_response_if_needed();
    }

    let label = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(node_id))
        .map(|n| {
            if n.title.is_empty() {
                s.client
                    .find_effect_type(&n.node_type)
                    .map_or_else(|| tr("common.effect").to_string(), |e| e.name.clone())
            } else {
                n.title.clone()
            }
        })
        .unwrap_or_default();
    s.client
        .set_toast(tr_args("tones.loadedOn", &[("name", &d.name), ("labelDrop", &label)]));
    true
}
