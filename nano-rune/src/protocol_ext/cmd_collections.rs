use super::*;

fn exposed_param_json(p: &CompositeExposedParam) -> Value {
    let mut o = json!({
        "paramId": p.param_id,
        "displayName": p.display_name,
        "nodeId": p.node_id,
        "nodeParamKey": p.node_param_key,
        "unit": p.unit,
        "curve": if p.curve.is_empty() { "linear" } else { p.curve.as_str() },
    });

    for (key, v) in [
        ("minValue", p.min_value),
        ("maxValue", p.max_value),
        ("defaultValue", p.default_value),
    ] {
        if let Some(v) = v {
            o[key] = json!(v);
        }
    }

    o
}

/// Written over the stored entry: one can also carry the parameter values its model stands for.
fn exposed_resource_json(r: &CompositeExposedResource) -> Value {
    let mut o = if r.raw.is_object() { r.raw.clone() } else { json!({}) };
    o["resourceId"] = json!(r.resource_id);
    o["displayName"] = json!(r.display_name);
    o["nodeId"] = json!(r.node_id);
    o["resourceType"] = json!(r.resource_type);
    o["resourceIndex"] = json!(r.resource_index);
    o["allowBrowseFile"] = json!(r.allow_browse_file);
    o
}

pub(crate) fn composite_spec_json(comp: &CompositeDefinition) -> Value {
    json!({
        "name": comp.name,
        "effectCategory": comp.category,
        "description": comp.description,
        "author": comp.author,
        "tags": comp.tags,
        "exposedParams": comp.exposed_params.iter().map(exposed_param_json).collect::<Vec<_>>(),
        "exposedResources": comp.exposed_resources.iter().map(exposed_resource_json).collect::<Vec<_>>(),
    })
}

/// The composite in a preset opened for editing, with the edits made since.
pub fn composite_of_preset(preset: &Value) -> Option<CompositeDefinition> {
    let spec = preset.get("composite").filter(|c| c.is_object())?;
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();

    let category = match text(spec, "effectCategory") {
        c if c.is_empty() => text(preset, "category"),
        c => c,
    };

    super::settings_sync::parse_composite_library(&[json!({
        "id": text(preset, "id"),
        "name": text(preset, "name"),
        "category": if category.is_empty() { "channel" } else { category.as_str() },
        "description": text(preset, "description"),
        "author": text(preset, "author"),
        "tags": preset.get("tags").cloned().unwrap_or_default(),
        "exposedParams": spec.get("exposedParams").cloned().unwrap_or_default(),
        "exposedResources": spec.get("exposedResources").cloned().unwrap_or_default(),
    })])
    .pop()
}

impl ProtocolClient {
    // ── Collections: Blends, Composites, Custom WASM, Layout Designer ────
    pub fn delete_blend_definition(&self, blend_id: &str) {
        self.send("deleteBlendDefinition", json!({ "blendId": blend_id }));
    }

    pub fn new_composite(&self, name: &str, category: &str) {
        self.send("newComposite", json!({ "name": name, "category": category }));
    }

    pub fn open_composite_for_edit(&self, composite_id: &str) {
        self.send("openCompositeForEdit", json!({ "compositeId": composite_id }));
    }

    pub fn clone_composite(&self, composite_id: &str) {
        self.send("cloneComposite", json!({ "compositeId": composite_id }));
    }

    pub fn delete_composite_definition(&self, id: &str) {
        self.send("deleteCompositeDefinition", json!({ "id": id }));
    }

    // ── Thin-UI shared backend actions (UiBackendService & UiBackendBlendLayoutService) ──
    pub fn validate_preset(&self, preset: Option<Value>) {
        let payload = match preset {
            Some(p) => json!({ "preset": p }),
            None => json!({}),
        };

        self.send("validatePreset", payload);
    }

    pub fn cleanup_preset(&self, preset: Option<Value>) {
        let payload = match preset {
            Some(p) => json!({ "preset": p }),
            None => json!({}),
        };

        self.send("cleanupPreset", payload);
    }

    pub fn duplicate_preset(&self, preset_id: &str, name: Option<&str>, folder_id: Option<&str>) {
        let mut p = json!({ "presetId": preset_id });

        if let Some(n) = name {
            p["name"] = json!(n);
        }

        if let Some(f) = folder_id {
            p["folderId"] = json!(f);
        }

        self.send("duplicatePreset", p);
    }

    pub fn get_resource_tag_facets(&self, resource_type: &str) {
        self.send("getResourceTagFacets", json!({ "resourceType": resource_type }));
    }

    pub fn move_preset_folder(&self, folder_id: &str, new_parent_id: &str) {
        self.send(
            "movePresetFolder",
            json!({ "folderId": folder_id, "parentId": new_parent_id }),
        );
    }

    pub fn get_resource_thumbnails(&self, resource_ids: &[String]) {
        self.send("getResourceThumbnails", json!({ "resourceIds": resource_ids }));
    }

    pub fn save_resource_thumbnail(&self, resource_id: &str, data_url: &str) {
        self.send(
            "saveResourceThumbnail",
            json!({ "resourceId": resource_id, "dataUrl": data_url }),
        );
    }

    pub fn update_library_resource_category(&self, resource_type: &str, resource_id: &str, category: &str) {
        self.send(
            "batchUpdateLibraryResources",
            json!({
                "updates": [{
                    "resourceType": resource_type,
                    "resourceId": resource_id,
                    "category": category,
                }],
            }),
        );
    }

    pub fn delete_resource_group(&self, tone_id: &str, resource_ids: &[String]) {
        self.send(
            "deleteResourceGroup",
            json!({ "toneId": tone_id, "resourceIds": resource_ids }),
        );
    }

    pub fn arm_control_midi_learn(
        &self,
        address: &str,
        scope: &str,
        node_id: Option<&str>,
        label: &str,
        mode: Option<i32>,
    ) {
        let mut p = json!({ "address": address, "scope": scope, "label": label });

        if let Some(nid) = node_id {
            p["nodeId"] = json!(nid);
        }

        if let Some(m) = mode {
            p["mode"] = json!(m);
        }

        self.send("armControlMidiLearn", p);
    }

    pub fn clear_control_midi_learn(&self, address: &str, scope: &str, node_id: Option<&str>) {
        let mut p = json!({ "address": address, "scope": scope });

        if let Some(nid) = node_id {
            p["nodeId"] = json!(nid);
        }

        self.send("clearControlMidiLearn", p);
    }

    pub fn practice_project_action(&self, payload: Value) {
        self.send("practiceProjectAction", payload);
    }

    pub fn scale_guide_progression_action(&self, payload: Value) {
        self.send("scaleGuideProgressionAction", payload);
    }

    pub fn get_collection_usage(&self) {
        self.send("getCollectionUsage", json!({}));
    }

    /// Saves a blend as it is, with whatever fields it has.
    pub fn save_blend_json(&self, blend: &Value) {
        self.send("saveBlendDefinition", json!({ "blend": blend }));
    }

    // ── Thin-UI shared remote backend actions (ToneSharing / Tone3000 / Jam Backing) ──
    pub fn tone_sharing_action(&self, payload: Value) {
        self.send("toneSharingAction", payload);
    }

    pub fn tone3000_action(&self, payload: Value) {
        self.send("tone3000Action", payload);
    }

    pub fn jam_backing_action(&self, payload: Value) {
        self.send("jamBackingAction", payload);
    }

    /// Saves the open chain as a composite. What is not sent, such as its author, stays as the
    /// chain has it.
    #[allow(clippy::too_many_arguments)]
    pub fn save_active_as_composite(
        &self,
        save_as_new: bool,
        id: &str,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
        exposed_params: &[CompositeExposedParam],
        exposed_resources: &[CompositeExposedResource],
    ) {
        let mut payload = json!({
            "saveAsNew": save_as_new,
            "name": name,
            "effectCategory": category,
            "description": description,
            "tags": tags,
            "exposedParams": exposed_params.iter().map(exposed_param_json).collect::<Vec<_>>(),
            "exposedResources": exposed_resources.iter().map(exposed_resource_json).collect::<Vec<_>>(),
        });

        if !id.is_empty() && !save_as_new {
            payload["id"] = json!(id);
        }

        self.send("saveActiveAsComposite", payload);
    }

    /// The same with everything the composite editor shows.
    pub fn save_composite(&self, save_as_new: bool, comp: &CompositeDefinition) {
        let mut payload = composite_spec_json(comp);
        payload["saveAsNew"] = json!(save_as_new);

        if !comp.id.is_empty() && !save_as_new {
            payload["id"] = json!(comp.id);
        }

        self.send("saveActiveAsComposite", payload);
    }

    /// Gives the engine the open composite's properties as they are being edited.
    pub fn update_active_composite_spec(&self, comp: &CompositeDefinition) {
        self.send("updateActiveCompositeSpec", composite_spec_json(comp));
    }

    pub fn cancel_composite_edit(&self) {
        self.send("cancelCompositeEdit", json!({}));
    }

    pub fn save_current_custom_effect(
        &self,
        node_id: &str,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
    ) {
        self.send(
            "saveCurrentCustomEffect",
            json!({
                "nodeId": node_id,
                "applyToNode": true,
                "entry": {
                    "name": name,
                    "category": category,
                    "description": description,
                    "tags": tags,
                }
            }),
        );
    }

    pub fn delete_custom_effect_entry(&self, id: &str) {
        self.send("deleteCustomEffectEntry", json!({ "id": id }));
    }

    pub fn save_effect_layout(&self, effect_type: &str, blend_id: &str, layout_id: &str, layout_json: Value) {
        let mut p = json!({
            "effectType": effect_type,
            "layoutId": layout_id,
            "layout": layout_json,
        });

        if !blend_id.is_empty() {
            p["blendId"] = json!(blend_id);
        }

        self.send("saveEffectLayout", p);
    }

    pub fn export_effect_layout(&self, file_name: &str, layout_json: Value) {
        self.send(
            "exportEffectLayout",
            json!({ "fileName": file_name, "layout": layout_json }),
        );
    }

    pub fn import_effect_layout(&self, layout_id: &str) {
        self.send("importEffectLayout", json!({ "layoutId": layout_id }));
    }

    pub fn browse_layout_image(&self, layout_id: &str, purpose: &str, picker_id: &str) {
        self.send(
            "browseLayoutImage",
            json!({ "layoutId": layout_id, "purpose": purpose, "pickerId": picker_id }),
        );
    }

    pub fn set_layout_image_category(&self, image_id: &str, category: &str) {
        self.send(
            "setLayoutImageCategory",
            json!({ "imageId": image_id, "category": category }),
        );
    }

    pub fn set_layout_image_credit(&self, image_id: &str, license: &str, credit: &str) {
        self.send(
            "setLayoutImageCredit",
            json!({ "imageId": image_id, "license": license, "credit": credit }),
        );
    }

    pub fn save_blend_archive(&self, file_name: &str, zip_bytes: &[u8]) {
        self.send(
            "saveBlendArchive",
            json!({
                "fileName": file_name,
                "data": encode_base64(zip_bytes),
            }),
        );
    }

    pub fn import_generated_custom_effect(&self, node_id: &str) {
        self.send("importGeneratedCustomEffect", json!({ "nodeId": node_id }));
    }

    pub fn export_generated_custom_effect_bundle(&self, file_name: &str, zip_bytes: &[u8]) {
        self.send(
            "exportGeneratedCustomEffectBundle",
            json!({
                "fileName": file_name,
                "data": encode_base64(zip_bytes),
            }),
        );
    }

    pub fn scale_guide_play_note(&self, midi: i32, volume: f64) {
        self.send(
            "scaleGuide",
            json!({ "action": "playNote", "midi": midi, "volume": volume }),
        );
    }
}
