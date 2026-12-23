//! What a press on the dialog's TONE3000 tab does with a tone's models: hears, selects, imports
//! or blends them (`resourceBrowser.ts`, `tone3000BulkImport.ts`).

use serde_json::json;

use super::picker_t3k::is_ir;
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model::ResourcePickerState;
use crate::model_ext::{
    PendingBlendImport, PendingResourceAssign, Tone3000Model, Tone3000Tone, tone3000_import_request,
    tone3000_preview_keep_as,
};
use crate::ui::resource_picker::stop_remote_preview;
use crate::ui::tones_t3k::{T3kOwnedIndex, import};

/// What a tone's import is filed under: an IR under the slot it was picked for.
pub(super) fn import_request(
    rp: &ResourcePickerState,
    tone: &Tone3000Tone,
    model: &Tone3000Model,
    id: &str,
) -> serde_json::Value {
    let mut request = tone3000_import_request(tone, model, if is_ir(rp) { "ir" } else { "nam" }, id);

    if is_ir(rp) {
        request["category"] = slot_category(rp).into();
    }

    request
}

fn slot_category(rp: &ResourcePickerState) -> &'static str {
    if rp.category.eq_ignore_ascii_case("reverb") {
        "reverb"
    } else {
        "cab"
    }
}

/// Puts a model in the slot, or matches the cab to it, and closes the dialog. One that is not
/// in the library yet is imported first; the slot is filled when it has arrived.
pub fn select(s: &mut AppState, tone: &Tone3000Tone, model: &Tone3000Model) {
    let Some(rp) = s.resource_picker.clone() else {
        return;
    };
    let for_cab_match = s.resource_picker_for_cab_match;
    // What was there comes back first, so a failed download leaves the slot as it was.
    stop_remote_preview(s);

    if let Some(id) = import::library_id(s, tone, model) {
        if for_cab_match {
            s.lib_ui.cab_pick = Some((id, String::new()));
            super::view::confirm_picker(s);
            return;
        }

        s.proto
            .set_node_resource(&mut s.client, &rp.node_id, &rp.resource_type, &id, rp.resource_index);
        s.request_response_if_needed();
    } else if model.download_url.is_empty() {
        return;
    } else {
        let request_id = format!("rp-t3k-load-{}", model.id);
        s.client.ext.pending_resource_assign = Some(PendingResourceAssign {
            request_id: request_id.clone(),
            node_id: rp.node_id.clone(),
            resource_type: rp.resource_type.clone(),
            resource_index: rp.resource_index,
            for_cab_match,
            preset_id: s.client.active_preset_id.clone(),
        });
        s.proto
            .send("importRemoteResource", import_request(&rp, tone, model, &request_id));
        s.client
            .set_toast(tr_args("effects.downloadingLoading", &[("mnameImp", &model.name)]));
    }

    s.resource_picker = None;
    s.resource_picker_for_cab_match = false;
}

/// OK for Match IR: the model that was clicked.
pub fn confirm_match(s: &mut AppState) {
    if let Some((tone, model)) = s.lib_ui.cab_remote.take() {
        select(s, &tone, &model);
    }
}

pub(super) fn is_heard(s: &AppState, model: &Tone3000Model) -> bool {
    s.client.ext.t3k_preview_active && s.lib_ui.t3k_heard == model.id
}

pub(super) fn hear(s: &mut AppState, rp: &ResourcePickerState, tone: &Tone3000Tone, model: &Tone3000Model) {
    if is_heard(s, model) || model.download_url.is_empty() {
        return;
    }

    let rt = if is_ir(rp) { "ir" } else { "nam" };
    let mut keep_as = tone3000_preview_keep_as(tone, model, rt);

    if is_ir(rp) {
        keep_as["category"] = slot_category(rp).into();
    }

    let ext = &mut s.client.ext;
    ext.t3k_preview_active = true;
    ext.t3k_preview_loading = true;
    ext.t3k_preview_node_id = rp.node_id.clone();
    ext.t3k_preview_name = model.name.clone();
    s.lib_ui.t3k_heard = model.id.clone();
    s.proto.send(
        "previewRemoteResource",
        json!({
            "resourceType": rt,
            "tempResourceId": format!("preview:tone3000:{}:{}", tone.id, model.id),
            "nodeId": rp.node_id,
            "resourceIndex": rp.resource_index,
            "url": model.download_url,
            "name": model.name,
            "source": "tone3000",
            "sourceId": model.id,
            "creator": tone.creator,
            "gear": tone.gear,
            "keepAs": keep_as,
        }),
    );
}

/// A click on a model: it is heard in the effect, or picked for Match IR.
pub(super) fn press_model(s: &mut AppState, rp: &ResourcePickerState, tone: &Tone3000Tone, model: &Tone3000Model) {
    if s.resource_picker_for_cab_match {
        s.lib_ui.cab_remote = Some((tone.clone(), model.clone()));
    } else {
        hear(s, rp, tone, model);
    }
}

/// The models of a tone the library lacks.
pub(super) fn missing<'a>(tone: &'a Tone3000Tone, owned: &T3kOwnedIndex) -> Vec<&'a Tone3000Model> {
    tone.models
        .iter()
        .filter(|m| !owned.provider_keys.contains(&m.id) && !m.download_url.is_empty())
        .collect()
}

pub(super) fn import_missing(s: &mut AppState, rp: &ResourcePickerState, tone: &Tone3000Tone) {
    let owned = T3kOwnedIndex::from_state(s);
    let models = missing(tone, &owned);

    for m in &models {
        s.proto.send(
            "importRemoteResource",
            import_request(rp, tone, m, &format!("rp-t3k-all-{}", m.id)),
        );
    }

    s.client.set_toast(tr_args(
        "tone3000.importingCapturesFrom",
        &[("count", &models.len()), ("title", &tone.title)],
    ));
}

/// Imports what is missing and opens the blend editor with every model of the tone.
pub(super) fn blend_all(s: &mut AppState, rp: &ResourcePickerState, tone: &Tone3000Tone) {
    let owned = T3kOwnedIndex::from_state(s);
    let to_come = missing(tone, &owned);
    let here: Vec<String> = tone
        .models
        .iter()
        .filter_map(|m| import::library_id(s, tone, m))
        .collect();

    if here.len() + to_come.len() < 2 {
        s.client.set_toast(tr("tone3000.aBlendNeedsAtLeast"));
        return;
    }

    let expected: std::collections::HashSet<String> =
        to_come.iter().map(|m| format!("rp-t3k-blend-{}", m.id)).collect();

    for m in &to_come {
        s.proto.send(
            "importRemoteResource",
            import_request(rp, tone, m, &format!("rp-t3k-blend-{}", m.id)),
        );
    }

    if !expected.is_empty() {
        s.client.set_toast(tr_args(
            "tone3000.importingModelsBlendEditorWill",
            &[("imported", &expected.len())],
        ));
    }

    stop_remote_preview(s);
    s.client.ext.pending_blend_import = Some(PendingBlendImport {
        title: tone.title.clone(),
        category: if tone.gear.is_empty() {
            "amp".to_string()
        } else {
            tone.gear.clone()
        },
        ready: expected.is_empty(),
        expected_req_ids: expected,
        imported_model_ids: here,
    });
    s.resource_picker = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone() -> Tone3000Tone {
        Tone3000Tone {
            id: "7".into(),
            models: ["1", "2"]
                .map(|id| Tone3000Model {
                    id: id.into(),
                    download_url: "u".into(),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn only_what_is_missing_is_imported() {
        let owned = T3kOwnedIndex {
            pack_counts: Default::default(),
            provider_keys: ["1".to_string()].into(),
        };
        let tone = tone();
        let left: Vec<&str> = missing(&tone, &owned).iter().map(|m| m.id.as_str()).collect();
        assert_eq!(left, ["2"]);
    }

    #[test]
    fn an_ir_is_filed_under_its_slot() {
        let mut rp = ResourcePickerState {
            resource_type: "ir".into(),
            category: "reverb".into(),
            ..Default::default()
        };
        let tone = tone();
        let request = import_request(&rp, &tone, &tone.models[0], "r");
        assert_eq!(request["category"], "reverb");
        rp.category.clear();
        assert_eq!(import_request(&rp, &tone, &tone.models[0], "r")["category"], "cab");
    }
}
