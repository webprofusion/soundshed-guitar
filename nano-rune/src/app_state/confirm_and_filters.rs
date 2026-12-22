use super::*;

impl AppState {
    pub fn has_active_text_input(&self) -> bool {
        self.editing_knob.is_some()
            || self.effect_rename_node_id.is_some()
            || self.scene_rename_id.is_some()
            || self.save_preset_modal_open
            || self.preset_chooser_open
            || self.effect_picker.is_some()
            || self.resource_picker.is_some()
            || self.enum_menu.is_some()
            || self.command_palette_open
            || self.ts_auth_modal_open
            || self.ts_publish_modal_open
            || self.ts_pack_modal_open
            || self.ts_profile_modal_open
            || self.jam_riff_capture_open
            || self.blend_editor.open
            || self.composite_editor.open
            || self.layout_designer.open
            || self.wasm_designer.open
            || self.input_levelling_modal_open
            || self.setlist_bank_editor_open()
            || self.looper_layer_rename_id.is_some()
            || self.tones_local_renaming_folder.is_some()
            || self.tones_lib_editing_id.is_some()
            || self.tones_lib_saved_filter_name.focused
            || self.t3k_audio_file_path.focused
            || self.pt_editing_loop_idx.is_some()
            || self.rp_editing_meta_id.is_some()
            || self.ir_drawer_search.focused
            || self.tuner_ref_editing
            || self.metronome_bpm_editing
            || self.bpm_popover_open
            || self.midi_add_target_open
            || self.midi_edit_slot_id.is_some()
            || self.pickup_guitar_name.focused
            || self.multi_rig_save_desc.focused
            || self.multi_rig_save_tags.focused
            || self.preset_details_id.is_some()
            || self.looper_projects_open
            || self.confirm_modal.as_ref().is_some_and(|c| c.prompt.is_some())
            || self.looper_title_edit.focused
            || self.tones_community_search.focused
            || self.tones_local_search.focused
            || self.tones_local_new_folder.focused
            || self.tones_t3k_search.focused
            || self.tones_lib_search.focused
            || self.tones_lib_bulk_tag.focused
            || self.jam_backing_search.focused
            || self.jam_practice_link_title.focused
            || self.jam_practice_link_url.focused
            || self.jam_riff_search.focused
            || self.youtube_api_key_edit.focused
            || self.hosted_plugin_search.focused
            || self.sg_custom_prog_name.focused
            || self.sg_custom_prog_chords.focused
            || self.practice_loop_name.focused
            || self.pt_project_name.focused
            || self.riff_library_path_edit.focused
            || self.settings_col_search.focused
            || self.settings_col_namz_path.focused
            || self.composite_editor.author.focused
            || self.composite_editor.tags.focused
            || self.layout_designer.bg_grad.focused
            || self.layout_designer.label_text_edit.focused
            || self.wasm_designer.tags.focused
            || self.effect_preset_save_name.focused
            || self.layout_picker_keyword.focused
            || self.multi_rig_save_name.focused
    }

    /// Tells the user about models and IRs the active preset needs and the library lacks, once each,
    /// and offers to download the TONE3000 ones again (WebView presets/missingResources.ts). Also
    /// sends the imports whose download links have arrived, and reloads the slots once one lands.
    pub(super) fn check_missing_resources(&mut self) -> bool {
        let mut changed = false;

        for (m, url) in std::mem::take(&mut self.client.ext.missing_imports_ready) {
            let ext = if m.resource_type == "ir" { ".wav" } else { ".nam" };
            let safe: String = m
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || " -_".contains(c) {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            self.proto.send("importRemoteResource", serde_json::json!({
                "requestId": format!("missing-{}", m.id),
                "provider": "tone3000",
                "resourceType": m.resource_type,
                "resourceId": m.id,
                "url": url,
                "name": m.name,
                "category": m.category,
                "subfolder": "preset-imports",
                "fileName": format!("{}{ext}", safe.trim()),
                "source": "tone3000",
                "sourceId": m.model_id,
                "metadata": {
                    "provider": "tone3000",
                    "providerKey": if m.provider_key.is_empty() { m.model_id.clone() } else { m.provider_key.clone() },
                    "creatorName": m.creator,
                    "toneId": m.tone_id,
                    "modelId": m.model_id,
                },
            }));
            self.client.ext.missing_importing.insert(m.id.clone());
        }

        if let Some(restore) = self.client.ext.preview_restore_now.take() {
            self.proto.load_preset(&restore);
            changed = true;
        }

        if self.client.ext.missing_reload_pending {
            self.client.ext.missing_reload_pending = false;
            self.proto.reload_preset_resources();
            changed = true;
        }

        if let Some(scene_id) = self.client.ext.preview_play_demo_now.take() {
            if !scene_id.is_empty() && scene_id != self.client.active_scene_id {
                self.proto.select_scene(&mut self.client, &scene_id);
            }

            self.client.demo_playing = true;
            self.proto.play_demo_source(&mut self.client);
            changed = true;
        }

        if let Some(done) = self.client.ext.completed_resource_assign.take() {
            let same_preset = done.preset_id.is_empty() || done.preset_id == self.client.active_preset_id;

            if same_preset {
                if done.for_cab_match {
                    self.client.ext.simple_cab_match_preset_id = self.client.active_preset_id.clone();
                    self.proto.match_simple_cab_to_ir(&done.resource_id);
                    self.resource_picker_for_cab_match = false;
                } else {
                    self.proto.set_node_resource(
                        &mut self.client,
                        &done.node_id,
                        &done.resource_type,
                        &done.resource_id,
                        done.resource_index,
                    );
                    self.request_response_if_needed();
                }
            }

            changed = true;
        }

        if !self.missing_check_due {
            return changed;
        }

        // Before the library arrives every reference looks missing.
        if self.client.resources.values().all(|v| v.is_empty()) || self.confirm_modal.is_some() {
            return changed;
        }

        let Some(raw) = self.client.active_preset.as_ref().and_then(|p| p.raw.as_ref()) else {
            return changed;
        };
        self.missing_check_due = false;
        let missing: Vec<_> = crate::model_ext::find_missing_resources(raw, &self.client.resources)
            .into_iter()
            .filter(|m| {
                !self
                    .client
                    .ext
                    .missing_reported
                    .contains(&format!("{}:{}", m.resource_type, m.id))
            })
            .collect();

        if missing.is_empty() {
            return changed;
        }

        for m in &missing {
            self.client
                .ext
                .missing_reported
                .insert(format!("{}:{}", m.resource_type, m.id));
        }

        let t3k_on = self.client.ext.feature_enabled("tone3000");
        let (fetchable, unfetchable): (Vec<_>, Vec<_>) = missing.into_iter().partition(|m| t3k_on && m.fetchable());

        if !unfetchable.is_empty() {
            let names: Vec<_> = unfetchable.iter().map(|m| m.name.clone()).collect();
            let title = if names.len() == 1 {
                tr("common.aModelIsMissing").to_string()
            } else {
                tr_args("common.modelsAreMissing", &[("count", &names.len())])
            };
            self.client.set_toast(format!("{title}: {}", names.join(", ")));
        }

        if !fetchable.is_empty() {
            let n = fetchable.len();
            let mut list: Vec<String> = fetchable.iter().take(6).map(|m| format!("• {}", m.name)).collect();

            if n > 6 {
                list.push(tr_args("common.andMore", &[("count", &(n - 6))]));
            }

            let msg = tr_args(
                "library.thatAreNoLongerIn",
                &[
                    (
                        "total",
                        &(if n == 1 {
                            tr("library.thisToneUsesATone3000").to_string()
                        } else {
                            tr_args("library.thisToneUsesTone3000Models", &[("count", &n)])
                        }),
                    ),
                    ("names", &list.join("\n")),
                    ("count", &n),
                ],
            );
            self.ask_confirm(
                tr("common.missingTone3000Models"),
                msg,
                tr("common.download"),
                ConfirmAction::DownloadMissingModels(fetchable),
            );
        }

        true
    }

    /// A view's preset filter with the shared source filter applied: Favourites is the view's own,
    /// All/User/Factory come from presets.sourceFilter.
    pub fn effective_preset_filter(&self, view_filter: PresetFilter) -> PresetFilter {
        if view_filter == PresetFilter::Favorites {
            return PresetFilter::Favorites;
        }

        match self.client.preset_source_filter() {
            "user" => PresetFilter::User,
            "factory" => PresetFilter::Factory,
            _ => PresetFilter::All,
        }
    }

    /// Picks a filter chip: Favourites stays with the view, a source choice is saved for every view.
    pub fn choose_preset_filter(&mut self, f: PresetFilter) -> PresetFilter {
        if f == PresetFilter::Favorites {
            return f;
        }

        let v = match f {
            PresetFilter::User => "user",
            PresetFilter::Factory => "factory",
            _ => "all",
        };

        self.proto.set_app_setting(
            &mut self.client,
            app_config::PRESETS_SOURCE_FILTER,
            serde_json::json!(v),
        );
        PresetFilter::All
    }

    pub fn ask_confirm(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        confirm_label: impl Into<String>,
        action: ConfirmAction,
    ) {
        let danger = action.is_destructive();
        self.confirm_modal = Some(ConfirmModalState {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            action,
            danger,
            alert_only: false,
            prompt: None,
        });
    }

    pub fn ask_prompt(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        placeholder: impl Into<String>,
        initial: &str,
        confirm_label: impl Into<String>,
        action: ConfirmAction,
    ) {
        self.confirm_modal = Some(ConfirmModalState {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            action,
            danger: false,
            alert_only: false,
            prompt: Some((placeholder.into(), TextEdit::new(initial))),
        });
        self.pending_focus_key = Some("confirm/prompt-input".to_string());
    }

    /// "Remove unused…": confirms, then asks the engine to remove the models and IRs the app
    /// stores. Like the WebView, only entries the engine marks `inAppData` are offered; the engine
    /// itself keeps anything a preset or blend uses and answers `resourceCleanupResult`.
    pub fn ask_cleanup_unused_resources(&mut self) {
        let mut items: Vec<(String, String)> = Vec::new();
        let mut bytes: u64 = 0;

        for rtype in ["nam", "ir"] {
            if let Some(list) = self.client.resources.get(rtype) {
                for r in list.iter().filter(|r| r.in_app_data == Some(true)) {
                    items.push((rtype.to_string(), r.id.clone()));
                    bytes += r.size_bytes;
                }
            }
        }

        if items.is_empty() {
            self.client.set_toast(tr("app.nothingToRemoveTheApp"));
            return;
        }

        let size = if bytes > 0 {
            tr_args(
                "app.upToMb",
                &[("bytes", &format!("{:.1}", bytes as f64 / (1024.0 * 1024.0)))],
            )
        } else {
            String::new()
        };
        self.ask_confirm(
            tr("app.removeUnusedModelsAndIrs"),
            tr_args("app.removeTheModelsAndIrs", &[("size", &size)]),
            tr("common.remove"),
            ConfirmAction::CleanupUnusedResources(items),
        );
    }

    pub fn saved_library_filters(&self) -> Vec<SavedFilter> {
        saved_filters::parse(self.client.ext.app_settings.get(app_config::RESOURCES_SAVED_FILTERS))
    }

    /// The library's filters as they are set now, as a saved filter keeps them.
    pub fn library_filter(&self) -> LibraryFilter {
        let first_tag = Some(self.tones_lib_tag_filter.trim().to_string()).filter(|t| !t.is_empty());
        LibraryFilter {
            query: self.tones_lib_search.text.trim().to_string(),
            kind: self.tones_lib_kind.clone(),
            architecture: if self.tones_lib_arch == "any" {
                "all".to_string()
            } else {
                self.tones_lib_arch.clone()
            },
            sort: if self.tones_lib_sort == "modified" {
                "recent".to_string()
            } else {
                self.tones_lib_sort.clone()
            },
            favorites_only: self.tones_lib_source == "favorites",
            tags: first_tag
                .into_iter()
                .chain(self.tones_lib_extra_filter.tags.iter().cloned())
                .collect(),
            ..self.tones_lib_extra_filter.clone()
        }
    }

    /// Shows the library through a saved filter, in place of the filters set now.
    pub fn apply_library_filter(&mut self, filter: &LibraryFilter) {
        let one_of = |value: &str, allowed: &[&str], fallback: &str| {
            if allowed.contains(&value) {
                value.to_string()
            } else {
                fallback.to_string()
            }
        };
        self.tones_lib_source = if filter.favorites_only { "favorites" } else { "library" }.to_string();
        self.tones_lib_search = TextEdit::new(&filter.query);
        self.tones_lib_kind = one_of(&filter.kind, &["nam", "ir"], "all");
        self.tones_lib_arch = one_of(&filter.architecture, &["A1", "A2"], "any");
        self.tones_lib_sort = if filter.sort == "recent" {
            "modified".to_string()
        } else {
            one_of(&filter.sort, &["size"], "name")
        };
        self.tones_lib_tag_filter = filter.tags.first().cloned().unwrap_or_default();
        self.tones_lib_extra_filter = filter.without_toolbar_fields();
        self.tones_lib_places_open = false;
        self.tones_lib_page = 0;
    }

    pub fn execute_confirm_action(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeletePreset(id) => {
                let deleting_active = self.client.active_preset_id == id;
                self.proto.delete_preset(&id);
                self.client.preset_list.retain(|p| p.id != id);

                if self.preset_details_id.as_deref() == Some(id.as_str()) {
                    self.preset_details_id = None;
                }

                // Engine keeps playing a deleted preset until another is loaded; switch to the
                // next preset so the user is never left editing a deleted ghost preset.
                if deleting_active && let Some(next) = self.client.preset_list.first().map(|p| p.id.clone()) {
                    self.proto.load_preset(&next);
                }
            }
            ConfirmAction::DeleteScene(id) => {
                self.proto.remove_scene(&id);
            }
            ConfirmAction::DeleteRiff(id) => {
                self.proto.delete_riff(&id);
            }
            ConfirmAction::DeletePracticeProject(id) => {
                self.delete_practice_project(&id);
            }
            ConfirmAction::DeletePracticeLoop(i) => {
                if i < self.client.ext.practice.saved_loops.len() {
                    self.client.ext.practice.saved_loops.remove(i);

                    match self.client.ext.practice.active_loop_idx {
                        Some(active) if active == i => {
                            self.client.ext.practice.active_loop_idx = None;
                            self.client.ext.practice.looping = false;
                            self.proto
                                .practice_cmd("setPracticeToolLooping", serde_json::json!({ "enabled": false }));
                            self.proto
                                .practice_cmd("setPracticeToolLoopRegion", serde_json::json!({}));
                        }
                        Some(active) if active > i => {
                            self.client.ext.practice.active_loop_idx = Some(active - 1);
                        }
                        _ => {}
                    }

                    self.proto.save_practice_loops(&mut self.client);
                }
            }
            ConfirmAction::DeletePracticeLink(link_id) => {
                self.remove_practice_project_link(&link_id);
            }
            ConfirmAction::OverwritePracticeProject => {
                self.save_practice_project();
            }
            ConfirmAction::BrowsePracticeFile => {
                self.proto.practice_cmd("browsePracticeToolFile", serde_json::json!({}));
            }
            ConfirmAction::DeleteFolder(id) => {
                self.proto.delete_preset_folder(&id);

                if self.tones_local_folder == id {
                    self.tones_local_folder.clear();
                }
            }
            ConfirmAction::RemoveLibraryFolder(path) => {
                self.client
                    .ext
                    .folder_roots
                    .retain(|r| !r.path.eq_ignore_ascii_case(&path));
                self.client.ext.watch_folders.retain(|p| !p.eq_ignore_ascii_case(&path));

                if self.tones_lib_source == format!("folder:{path}") {
                    self.tones_lib_source = "all".to_string();
                }

                self.proto.persist_folder_roots(&mut self.client);
                self.proto.reindex_local_folders();
                self.client.ext.local_index.last_query_sig.clear();
            }
            ConfirmAction::DeleteSavedFilter(name) => {
                let mut filters = self.saved_library_filters();
                filters.retain(|f| f.name != name);
                self.proto.set_app_setting(
                    &mut self.client,
                    app_config::RESOURCES_SAVED_FILTERS,
                    saved_filters::to_setting(&filters),
                );
            }
            ConfirmAction::DeleteLibraryResource(rtype, id) => {
                self.proto.delete_library_resource(&rtype, &id);
                // Selection keys are `lib:<id>` for library rows (see the Models & IRs rows).
                self.tones_lib_selected.remove(&format!("lib:{id}"));
                self.tones_lib_selected.remove(&id);
            }
            ConfirmAction::DeleteLibraryResources(items) => {
                for (rtype, id) in &items {
                    self.proto.delete_library_resource(rtype, id);
                }

                self.tones_lib_selected.clear();
            }
            ConfirmAction::CleanupUnusedResources(items) => {
                self.proto.cleanup_resource_library(&items);
                self.client.set_toast(tr("app.removingUnusedModelsAndIrs"));
            }
            ConfirmAction::DeleteSetlistBank(id) => {
                self.proto.delete_setlist(&id);
            }
            ConfirmAction::ClearSetlistPad(sl_id, slot_idx) => {
                self.proto.set_setlist_slot(&sl_id, slot_idx, "");
            }
            ConfirmAction::OverwriteSetlistPad(sl_id, slot_idx, preset_id, preset_name) => {
                self.proto.set_setlist_slot(&sl_id, slot_idx, &preset_id);

                if let Some(bank) = self.client.ext.setlists.banks.iter_mut().find(|b| b.id == sl_id) {
                    if bank.slots.len() <= slot_idx {
                        bank.slots.resize(slot_idx + 1, String::new());
                    }

                    bank.slots[slot_idx] = preset_id;
                }

                self.client.set_toast(tr_args(
                    "common.onPad",
                    &[("presetName", &preset_name), ("slotIdx", &(slot_idx + 1))],
                ));
            }
            ConfirmAction::ClearLooper => {
                self.proto.looper_cmd("clear");
            }
            ConfirmAction::LoadLooperProject(id) => {
                self.proto.load_looper_project(&id);
                self.looper_projects_open = false;
            }
            ConfirmAction::DeleteLooperProject(id) => {
                self.proto.delete_looper_project(&id);
            }
            ConfirmAction::DeleteCommunityItem(id) => {
                self.proto.ts_delete_item(&self.client, &id);
            }
            ConfirmAction::UninstallCommunityPack(id, title) => {
                self.proto
                    .send("deleteInstalledPresetArchive", serde_json::json!({ "id": id }));
                let archive = self
                    .client
                    .ext
                    .app_settings
                    .get(crate::app_config::TONE_SHARING_INSTALLED_PACKS)
                    .and_then(|v| v.as_array())
                    .and_then(|a| {
                        a.iter()
                            .find(|e| e.get("id").and_then(|x| x.as_str()) == Some(id.as_str()))
                    })
                    .and_then(|e| e.get("archivePath").and_then(|x| x.as_str()))
                    .unwrap_or("")
                    .to_string();
                self.proto.delete_imported_tone_sharing_pack(&archive);
                self.client
                    .set_toast(tr_args("tones.uninstalling", &[("titleUn", &title)]));
            }
            ConfirmAction::DeleteBlend(id) => {
                self.proto.delete_blend_definition(&id);
                self.client.ext.blends.retain(|b| b.id != id);
            }
            ConfirmAction::DeleteComposite(id) => {
                self.proto.delete_composite_definition(&id);
            }
            ConfirmAction::DeleteLayout(et, lid, bid) => {
                let mut payload = serde_json::json!({ "effectType": et, "layoutId": lid });

                if !bid.is_empty() {
                    payload["blendId"] = serde_json::json!(bid);
                }

                self.proto.send("deleteLayout", payload);
            }
            ConfirmAction::DeleteCustomEffect(id) => {
                self.proto.delete_custom_effect_entry(&id);
            }
            ConfirmAction::DeleteEffectPreset(et, pid) => {
                self.proto.delete_effect_preset(&et, &pid);
            }
            ConfirmAction::OverwriteEffectPreset(et, name, nid) => {
                self.proto.save_effect_preset(&et, &name, &nid);
                self.client
                    .set_toast(format!("{}: {name}", tr("presets.effectPresetSaved")));
                self.effect_preset_save_name = TextEdit::new("");
            }
            ConfirmAction::DeleteInputLevellingProfile(id) => {
                self.proto
                    .send("deleteInputLevellingProfile", serde_json::json!({ "id": id }));
            }
            ConfirmAction::DownloadMissingModels(models) => {
                let mut tones: Vec<String> = Vec::new();

                for m in models {
                    if !tones.contains(&m.tone_id) {
                        tones.push(m.tone_id.clone());
                    }

                    self.client.ext.missing_downloads.push(m);
                }

                for t in &tones {
                    self.client.ext.missing_replies.remove(t);
                    self.proto.fetch_tone3000_models(t);
                }

                self.client.set_toast(tr("app.downloadingMissingModels"));
            }
            ConfirmAction::DeleteMultiRigPreset(id) => {
                self.proto
                    .send("removeCompositePreset", serde_json::json!({ "id": id }));
            }
            ConfirmAction::DeleteScaleProgression(del_id) => {
                self.proto
                    .scale_guide_progression_action(serde_json::json!({ "action": "delete", "id": del_id }));
                self.client
                    .ext
                    .scale_guide
                    .user_progressions
                    .retain(|(id, _, _)| id != &del_id);
                self.client.ext.scale_guide.progression.clear();
                self.client.ext.scale_guide.progression_step = 0;
                self.client.ext.scale_guide.progression_anchor_step = 0;
                self.proto.scale_guide_view(&self.client.ext.scale_guide);
                self.proto.save_scale_guide_settings(&mut self.client);
            }
            ConfirmAction::DeleteMidiSlot(slot_id) => {
                self.proto
                    .send("removeAutomationSlot", serde_json::json!({ "slotId": slot_id }));
            }
            ConfirmAction::DeleteLooperLayer(layer_id) => {
                self.proto.remove_looper_layer(&layer_id);
            }
            ConfirmAction::DiscardBlendEditor => {
                self.blend_editor.open = false;
            }
            ConfirmAction::DiscardCompositeEditor => {
                self.composite_editor.open = false;
            }
            ConfirmAction::DiscardLayoutDesigner => {
                self.layout_designer.saving = false;
                self.layout_designer.open = false;
            }
            ConfirmAction::ResetLayoutDesigner => {
                crate::ui::designers::reset_layout_designer_in_place(self);
            }
            ConfirmAction::DiscardRiffEdit => {
                if self.client.ext.riffs.capture.active || self.client.ext.riffs.capture.armed {
                    self.proto
                        .send("stopRiffCapture", serde_json::json!({ "canceled": true }));
                }

                self.proto.stop_demo_audio();
                self.jam_riff_capture_open = false;
                self.jam_riff_edit_id = None;
            }
            ConfirmAction::Noop | ConfirmAction::RenamePresetFolder(_) => {}
        }
    }

    pub fn execute_confirm_action_with_text(&mut self, action: ConfirmAction, input: &str) {
        match action {
            ConfirmAction::RenamePresetFolder(folder_id) => {
                let name = input.trim();

                if !name.is_empty() {
                    self.proto.rename_preset_folder(&folder_id, name);
                }
            }
            other => self.execute_confirm_action(other),
        }
    }
}
