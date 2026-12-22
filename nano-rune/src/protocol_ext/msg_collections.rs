use super::*;

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        // ── Settings, App Info, Audio Device, OAuth, Diagnostics ─────────
        "appSettingChanged" => {
            if let Some(k) = m.get("key").and_then(|v| v.as_str())
                && let Some(val) = m.get("value")
            {
                if val.is_null() {
                    state.ext.app_settings.remove(k);
                } else {
                    state.ext.app_settings.insert(k.to_string(), val.clone());
                }

                if k == app_config::RESOURCES_FAVORITES
                    && let Some(arr) = val.as_array()
                {
                    state.ext.resource_favorites = arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
                }

                let mut single = serde_json::Map::new();
                single.insert(k.to_string(), val.clone());
                sync_settings_to_ext(&single, state);
            }

            true
        }
        "updateCheckResult" => {
            let ai = &mut state.ext.app_info;
            ai.update_checking = false;
            ai.update_checked = true;
            ai.update_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let avail = m.get("available").and_then(|v| v.as_bool()).unwrap_or(false);
            let force = m.get("force").and_then(|v| v.as_bool()).unwrap_or(false);

            if avail {
                ai.update_available_version = m
                    .get("latestVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ai.update_url = m.get("downloadUrl").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ai.update_notes = m.get("releaseNotes").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let msg = tr_args("app.updateAvailableV", &[("version", &ai.update_available_version)]);
                state.set_toast(msg);
            } else if force {
                if !ai.update_error.is_empty() {
                    let msg = tr_args("app.updateCheckFailed", &[("updateError", &ai.update_error)]);
                    state.set_toast(msg);
                } else {
                    state.set_toast(tr("app.youAreRunningTheLatest").to_string());
                }
            }

            true
        }
        "compositeLibrary" => {
            if let Some(arr) = m.get("definitions").and_then(|v| v.as_array()) {
                state.ext.composites = parse_composite_library(arr);
            }

            true
        }
        "compositeDefinitionAdded" => {
            if let Some(def_v) = m.get("definition") {
                let parsed = parse_composite_library(std::slice::from_ref(def_v));

                if let Some(def) = parsed.into_iter().next() {
                    if let Some(pos) = state.ext.composites.iter().position(|c| c.id == def.id) {
                        state.ext.composites[pos] = def;
                    } else {
                        state.ext.composites.push(def);
                    }

                    state.set_toast(tr("app.compositeEffectSaved").to_string());
                }
            }

            true
        }
        "compositeDefinitionRemoved" => {
            if let Some(id) = m.get("id").and_then(|v| v.as_str()) {
                state.ext.composites.retain(|c| c.id != id);
                state.set_toast(tr("app.compositeEffectDeleted").to_string());
            }

            true
        }
        "customEffectLibrary" => {
            if let Some(arr) = m.get("entries").and_then(|v| v.as_array()) {
                state.ext.custom_effects = parse_custom_effect_library(arr);
            }

            true
        }
        "customEffectSaved" => {
            let name = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.customEffect"));
            state.set_toast(tr_args("app.savedCustomEffect", &[("name", &name)]));
            true
        }
        "layoutImagesLoaded" => {
            if let Some(arr) = m.get("images").and_then(|v| v.as_array()) {
                state.ext.layout_images = arr
                    .iter()
                    .filter_map(|iv| {
                        let id = iv
                            .get("imageId")
                            .or_else(|| iv.get("id"))
                            .and_then(|x| x.as_str())?
                            .to_string();
                        Some(LayoutImageRef {
                            id,
                            file_name: iv.get("fileName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            url: iv.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            category: iv
                                .get("category")
                                .and_then(|x| x.as_str())
                                .unwrap_or("general")
                                .to_string(),
                            factory: iv.get("factory").and_then(|x| x.as_bool()).unwrap_or(false),
                            license: iv.get("license").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            credit: iv.get("credit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        })
                    })
                    .collect();
            }

            true
        }
        "layoutImageSelected" => {
            if let Some(id) = m.get("imageId").and_then(|v| v.as_str()) {
                let img = LayoutImageRef {
                    id: id.to_string(),
                    file_name: m.get("fileName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    url: m.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    category: m
                        .get("category")
                        .and_then(|x| x.as_str())
                        .unwrap_or("general")
                        .to_string(),
                    factory: m.get("factory").and_then(|x| x.as_bool()).unwrap_or(false),
                    license: String::new(),
                    credit: String::new(),
                };

                if !state.ext.layout_images.iter().any(|x| x.id == img.id) {
                    state.ext.layout_images.push(img);
                }

                state.set_toast(tr_args("app.addedLayoutImage", &[("value", &id)]));
            }

            true
        }
        "layoutSaved" => {
            let lid = m.get("layoutId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            state.ext.layout_save_status = Some(Ok(lid));
            state.set_toast(tr("common.layoutSaved").to_string());
            true
        }
        "generatedCustomEffectBundleExported" => {
            let p = m.get("path").and_then(|v| v.as_str()).unwrap_or("bundle");
            state.set_toast(tr_args("app.exportedCustomEffectBundle", &[("value", &p)]));
            true
        }
        "layoutSaveFailed"
        | "layoutImportFailed"
        | "layoutExportFailed"
        | "blendExportFailed"
        | "generatedCustomEffectBundleExportFailed"
        | "resourceImportFailed"
        | "toneSharingPackDeleteFailed"
        | "riffExportFailed"
        | "resourceDeleteFailed" => {
            let msg = m
                .get("detail")
                .or_else(|| m.get("message"))
                .or_else(|| m.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.operationFailed"));

            if msg_type == "layoutSaveFailed" {
                state.ext.layout_save_status = Some(Err(msg.to_string()));
            }

            if msg_type == "resourceImportFailed" {
                let rid = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");

                if !rid.is_empty() {
                    if let Some(pb) = state.ext.pending_blend_import.as_mut() {
                        pb.expected_req_ids.retain(|id| id != rid);

                        if pb.expected_req_ids.is_empty() && pb.imported_model_ids.is_empty() {
                            state.ext.pending_blend_import = None;
                        }
                    }

                    if state
                        .ext
                        .pending_resource_assign
                        .as_ref()
                        .is_some_and(|p| p.request_id == rid)
                    {
                        state.ext.pending_resource_assign = None;
                    }

                    state.ext.missing_importing.remove(rid);
                } else {
                    state.ext.pending_resource_assign = None;
                }
            }

            state.set_toast(msg);
            true
        }
        "presetArchivePreviewFailed" => {
            let msg = m
                .get("detail")
                .or_else(|| m.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.previewFailed"));
            let item = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");

            if !item.is_empty() && item != state.ext.previewing_community_item_id {
                // A preview already stopped or replaced by another: nothing of it is showing.
                if state.ext.preview_cancelled.as_ref().is_some_and(|(id, _)| id == item) {
                    state.ext.preview_cancelled = None;
                }

                return Some(true);
            }

            // Back to the preview still loaded, if any, which Stop still undoes; else nothing
            // changed, and there is nothing to restore.
            match state.ext.previewing_community_confirmed.clone() {
                Some((id, title)) => {
                    state.ext.previewing_community_item_id = id;
                    state.ext.previewing_community_title = title;
                }
                None => {
                    state.ext.previewing_community_title.clear();
                    state.ext.previewing_community_item_id.clear();
                    state.ext.prior_preset_before_preview.clear();
                }
            }

            state.set_toast(msg);
            true
        }
        "riffExported" => {
            let p = m.get("path").and_then(|v| v.as_str()).unwrap_or("WAV");
            state.set_toast(tr_args("app.exportedRiff", &[("value", &p)]));
            true
        }
        "uiBackgroundImageSelected" => {
            if let Some(url) = m.get("url").or_else(|| m.get("path")).and_then(|v| v.as_str()) {
                state.ext.visualizer_bg_image = url.to_string();
                state
                    .ext
                    .app_settings
                    .insert(app_config::UI_VISUALIZER_BACKGROUND_IMAGE.to_string(), json!(url));
                state.set_toast(tr("app.effectPanelBackgroundUpdated"));
            }

            true
        }
        "compositeEditState" => {
            state.ext.composite_edit.active = m.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
            state.ext.composite_edit.composite_id = m
                .get("compositeId")
                .or_else(|| m.get("id"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            state.ext.composite_edit.name = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.compositeEffect2"))
                .to_string();
            state.ext.composite_edit.dirty = m.get("dirty").and_then(|v| v.as_bool()).unwrap_or(false);
            true
        }
        "compositeEditModeExited" => {
            state.ext.composite_edit = CompositeEditState::default();
            true
        }
        // The engine's catch-up after a shared change: `appSettings`, `uiSettings`, `blendLibrary`
        // and `customEffectLibrary` (PluginControllerSharedSync.cpp). `sharedSyncUpdated` (a list
        // of changed domains) is answered in protocol.rs, which can send the re-requests.
        "sharedSyncState" => {
            if let Some(settings) = m.get("appSettings").and_then(|v| v.as_object()) {
                for (k, v) in settings {
                    state.ext.app_settings.insert(k.clone(), v.clone());
                }

                sync_settings_to_ext(settings, state);
            }

            if let Some(ui) = m.get("uiSettings").and_then(|v| v.as_object()) {
                apply_ui_settings_obj(ui, state);
            }

            if let Some(blends) = m.get("blendLibrary").and_then(|v| v.as_array()) {
                state.ext.blends = parse_blend_library(blends, &state.resources);
            }

            if let Some(ce) = m.get("customEffectLibrary").and_then(|v| v.as_array()) {
                state.ext.custom_effects = parse_custom_effect_library(ce);
            }

            true
        }
        "resourceRemoved" => {
            if let Some(rid) = m.get("resourceId").or_else(|| m.get("id")).and_then(|v| v.as_str()) {
                for list in state.resources.values_mut() {
                    list.retain(|r| r.id != rid);
                }

                state.set_toast(tr("app.resourceRemoved"));
            }

            true
        }
        "resourceCleanupResult" => {
            // Engine reply: `removed`, `skipped` (not the app's, or not found) and `skippedUsed`
            // (PluginControllerResourceUsage.cpp, HandleCleanupResourceLibraryRequest).
            let removed = m.get("removed").and_then(|v| v.as_u64()).unwrap_or(0);
            let used = m.get("skippedUsed").and_then(|v| v.as_u64()).unwrap_or(0);
            let mut msg = if removed == 0 {
                tr("app.nothingWasRemoved").to_string()
            } else {
                tr_args("app.removedUnusedModelSAnd", &[("removed", &removed)])
            };

            if used > 0 {
                msg.push_str(&tr_args("app.keptInUse", &[("used", &used)]));
            }

            state.ext.resource_cleanup_summary = msg.clone();
            state.set_toast(msg);
            true
        }
        "resourceUsageInfo" => {
            // Engine sends the uses as `uses: [{kind, id, name, effectType?}]`, keyed by `id`.
            let uses: Vec<(String, String)> = m
                .get("uses")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .map(|u| {
                            (
                                u.get("kind").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                                u.get("name").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            state.ext.resource_usage_id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            state.ext.resource_usage_text = if uses.is_empty() {
                tr("app.notUsedByAnySaved").to_string()
            } else {
                let names: Vec<String> = uses
                    .iter()
                    .take(6)
                    .map(|(kind, name)| {
                        let n = if name.is_empty() { "(unnamed)" } else { name.as_str() };

                        if kind.is_empty() || kind == "preset" {
                            n.to_string()
                        } else {
                            format!("{n} ({kind})")
                        }
                    })
                    .collect();
                let more = if uses.len() > 6 {
                    tr_args("app.andMore", &[("count", &(uses.len() - 6))])
                } else {
                    String::new()
                };
                tr_args(
                    "app.usedBy",
                    &[("count", &uses.len()), ("names", &names.join(", ")), ("more", &more)],
                )
            };
            true
        }
        "resourceFolderListing" => {
            if let Some(path) = m.get("path").and_then(|v| v.as_str()) {
                state.ext.folder_browser_path = path.to_string();
            }

            state.ext.folder_browser_dirs = m
                .get("directories")
                .or_else(|| m.get("folders"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|d| {
                            let name = d.get("name").and_then(|x| x.as_str())?.to_string();
                            let p = d.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            Some((name, p))
                        })
                        .collect()
                })
                .unwrap_or_default();
            true
        }
        "layoutImported" => {
            if let Some(lv) = m.get("layout").filter(|v| v.is_object()) {
                let et = m
                    .get("effectType")
                    .or_else(|| lv.get("effectType"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let lid = m
                    .get("layoutId")
                    .or_else(|| lv.get("layoutId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                state.ext.pending_imported_layout = Some((et, lid, lv.clone()));
            }

            state.set_toast(tr("common.layoutImported"));
            true
        }
        "presetValidationResult" => {
            let valid = m.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
            let errors = m
                .get("errors")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let pretty = m
                .get("json")
                .and_then(|v| serde_json::to_string_pretty(v).ok())
                .unwrap_or_default();
            state.ext.preset_validation = Some((valid, errors, pretty));
            true
        }
        "presetCleanupResult" => {
            state.ext.preset_cleanup_report = m
                .get("report")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default();
            state.ext.preset_cleanup_cleaned = m.get("cleaned").cloned();

            if let Some(pretty) = m.get("cleaned").and_then(|v| serde_json::to_string_pretty(v).ok()) {
                state.ext.preset_validation = Some((true, Vec::new(), pretty));
            }

            if let Some(first) = state.ext.preset_cleanup_report.first() {
                state.set_toast(first.clone());
            }

            true
        }
        "presetDuplicated" => {
            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or(tr("common.preset"));
            state.set_toast(tr_args("app.duplicated", &[("name", &name)]));
            true
        }
        "resourceTagFacets" => {
            state.ext.resource_tag_facets = m
                .get("tags")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| {
                            Some((
                                x.get("tag")?.as_str()?.to_string(),
                                x.get("count").and_then(|c| c.as_i64()).unwrap_or(0),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            state.ext.resource_tag_merges = m
                .get("mergeSuggestions")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| {
                            let canonical = x.get("canonical")?.as_str()?.to_string();
                            let variants = x
                                .get("variants")?
                                .as_array()?
                                .iter()
                                .filter_map(|v| {
                                    Some((
                                        v.get("tag")?.as_str()?.to_string(),
                                        v.get("count").and_then(|c| c.as_i64()).unwrap_or(0),
                                    ))
                                })
                                .collect();
                            Some((canonical, variants))
                        })
                        .collect()
                })
                .unwrap_or_default();
            true
        }
        "resourceGroupDeleted" => {
            let del = m.get("deletedCount").and_then(|v| v.as_i64()).unwrap_or(0);
            let skipped = m.get("skippedInUseCount").and_then(|v| v.as_i64()).unwrap_or(0);

            if skipped > 0 {
                state.set_toast(format!("Deleted {del} unused resource(s); {skipped} in use kept"));
            } else {
                state.set_toast(tr_args("app.deletedUnusedResourceS", &[("del", &del)]));
            }

            true
        }
        "midiLearnArmed" => {
            if let Some(sid) = m.get("slotId").and_then(|v| v.as_str()) {
                state.ext.automation.midi_learn_slot_id = sid.to_string();
            }

            true
        }
        "collectionUsage" => {
            state.ext.collection_usage.clear();
            state.ext.collection_usage_checked = true;
            let mut in_use_items: usize = 0;

            for (kind, key) in [("blend", "blends"), ("composite", "composites"), ("layout", "layouts")] {
                if let Some(obj) = m.get(key).and_then(|v| v.as_object()) {
                    for (id, u) in obj {
                        let in_use = u.get("inUse").and_then(|v| v.as_bool()).unwrap_or(false);
                        let count = u.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
                        let used_by = u
                            .get("usedBy")
                            .and_then(|v| v.as_array())
                            .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                            .unwrap_or_default();

                        if in_use {
                            in_use_items += 1;
                        }

                        state
                            .ext
                            .collection_usage
                            .insert(format!("{kind}:{id}"), (in_use, count, used_by));
                    }
                }
            }

            if in_use_items > 0 {
                state.set_toast(tr_args("settings.usageCheckedInUse", &[("count", &in_use_items)]));
            } else {
                state.set_toast(tr("settings.usageCheckedNone"));
            }

            true
        }
        "blendToolResult" => {
            state.ext.blend_tool_result = Some(m.clone());
            true
        }
        "layoutPreferenceResult" => false,
        _ => return None,
    })
}
