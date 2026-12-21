use super::*;

impl ProtocolClient {
    // ── Collections: Blends, Composites, Custom WASM, Layout Designer ────
    pub fn save_blend_definition(&self, blend: &BlendDefinition) {
        let mappings: Vec<Value> = blend
            .model_mappings
            .iter()
            .map(|m| {
                json!({
                    "id": m.resource_id,
                    "name": m.name,
                    "parameterId": m.parameter_id,
                    "parameterValue": m.parameter_value,
                    "parameters": m.parameters,
                    "levelTrimDb": m.level_trim_db,
                })
            })
            .collect();
        let models: Vec<String> = if !blend.models.is_empty() {
            blend.models.clone()
        } else {
            blend
                .model_mappings
                .iter()
                .map(|m| m.resource_id.clone())
                .filter(|s| !s.is_empty())
                .collect()
        };
        let mut parameters = blend.parameters.clone();

        if parameters.is_empty() {
            for m in &blend.model_mappings {
                for k in m.parameters.keys() {
                    if !parameters.contains(k) {
                        parameters.push(k.clone());
                    }
                }

                if !m.parameter_id.is_empty() && !parameters.contains(&m.parameter_id) {
                    parameters.push(m.parameter_id.clone());
                }
            }
        }

        let blend_mode = if blend.mode.is_empty() {
            "interpolate"
        } else {
            blend.mode.as_str()
        };
        let mut obj = json!({
            "id": blend.id,
            "name": blend.name,
            "blendMode": blend_mode,
            "mode": blend_mode,
            "axis": blend.axis,
            "parameters": parameters,
            "models": models,
            "modelMappings": mappings,
        });

        if !blend.category.is_empty() {
            obj["category"] = json!(blend.category);
        }

        if !blend.tone_group_id.is_empty() {
            obj["toneGroupId"] = json!(blend.tone_group_id);
        }

        if !blend.tone_group_title.is_empty() {
            obj["toneGroupTitle"] = json!(blend.tone_group_title);
        }

        self.send("saveBlendDefinition", json!({ "blend": obj }));
    }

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

    pub fn ts_update_profile(&self, display_name: &str, bio: &str) {
        self.tone_sharing_action(json!({
            "action": "updateProfile",
            "profile": {
                "displayName": display_name,
                "bio": bio,
            },
        }));
    }

    pub fn ts_save_pack(&self, pack_id: &str, title: &str, description: &str) {
        self.ts_save_pack_with_status(pack_id, title, description, false);
    }

    pub fn ts_save_pack_with_status(&self, pack_id: &str, title: &str, description: &str, publish: bool) {
        self.tone_sharing_action(json!({
            "action": if publish { "publishPack" } else { "savePack" },
            "packId": pack_id,
            "pack": {
                "title": title,
                "description": description,
                "status": if publish { "published" } else { "draft" },
            },
        }));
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

    pub fn blend_tool_action(&self, payload: Value) {
        self.send("blendToolAction", payload);
    }

    pub fn layout_preference_action(&self, payload: Value) {
        self.send("layoutPreferenceAction", payload);
    }

    pub fn patch_effect_layout(&self, effect_type: &str, layout_id: &str, blend_id: Option<&str>, layout_patch: Value) {
        let mut p = json!({ "effectType": effect_type, "layoutId": layout_id, "layout": layout_patch });

        if let Some(b) = blend_id
            && !b.is_empty()
        {
            p["blendId"] = json!(b);
        }

        self.send("patchEffectLayout", p);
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
        let ep: Vec<Value> = exposed_params
            .iter()
            .map(|p| {
                let mut o = json!({
                    "paramId": p.param_id,
                    "displayName": p.display_name,
                    "nodeId": p.node_id,
                    "nodeParamKey": p.node_param_key,
                    "unit": p.unit,
                    "curve": if p.curve.is_empty() { "linear" } else { p.curve.as_str() },
                });

                if let Some(v) = p.min_value {
                    o["minValue"] = json!(v);
                }

                if let Some(v) = p.max_value {
                    o["maxValue"] = json!(v);
                }

                if let Some(v) = p.default_value {
                    o["defaultValue"] = json!(v);
                }

                o
            })
            .collect();
        let er: Vec<Value> = exposed_resources
            .iter()
            .map(|r| {
                json!({
                    "resourceId": r.resource_id,
                    "displayName": r.display_name,
                    "nodeId": r.node_id,
                    "resourceType": r.resource_type,
                    "resourceIndex": r.resource_index,
                    "allowBrowseFile": r.allow_browse_file,
                })
            })
            .collect();
        let mut payload = json!({
            "saveAsNew": save_as_new,
            "name": name,
            "effectCategory": category,
            "category": category,
            "description": description,
            "tags": tags,
            "exposedParams": ep,
            "exposedResources": er,
        });

        if !id.is_empty() && !save_as_new {
            payload["id"] = json!(id);
        }

        self.send("saveActiveAsComposite", payload);
    }

    pub fn update_active_composite_spec(
        &self,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
        exposed_params: &[CompositeExposedParam],
        exposed_resources: &[CompositeExposedResource],
    ) {
        let ep: Vec<Value> = exposed_params
            .iter()
            .map(|p| {
                let mut o = json!({
                    "paramId": p.param_id,
                    "displayName": p.display_name,
                    "nodeId": p.node_id,
                    "nodeParamKey": p.node_param_key,
                    "unit": p.unit,
                    "curve": if p.curve.is_empty() { "linear" } else { p.curve.as_str() },
                });

                if let Some(v) = p.min_value {
                    o["minValue"] = json!(v);
                }

                if let Some(v) = p.max_value {
                    o["maxValue"] = json!(v);
                }

                if let Some(v) = p.default_value {
                    o["defaultValue"] = json!(v);
                }

                o
            })
            .collect();
        let er: Vec<Value> = exposed_resources
            .iter()
            .map(|r| {
                json!({
                    "resourceId": r.resource_id,
                    "displayName": r.display_name,
                    "nodeId": r.node_id,
                    "resourceType": r.resource_type,
                    "resourceIndex": r.resource_index,
                    "allowBrowseFile": r.allow_browse_file,
                })
            })
            .collect();
        self.send(
            "updateActiveCompositeSpec",
            json!({
                "name": name,
                "effectCategory": category,
                "category": category,
                "description": description,
                "tags": tags,
                "exposedParams": ep,
                "exposedResources": er,
            }),
        );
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

    pub fn delete_effect_layout(&self, effect_type: &str, layout_id: &str) {
        self.send(
            "deleteLayout",
            json!({ "effectType": effect_type, "layoutId": layout_id }),
        );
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

    pub fn browse_layout_image(&self, layout_id: &str, purpose: &str) {
        self.send(
            "browseLayoutImage",
            json!({ "layoutId": layout_id, "purpose": purpose }),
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
