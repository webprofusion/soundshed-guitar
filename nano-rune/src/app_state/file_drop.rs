use super::*;

impl AppState {
    pub fn handle_dropped_file(&mut self, path: &str) {
        let lower = path.to_lowercase();
        let file_name = std::path::Path::new(path)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();

        if lower.ends_with(".soundshed.preset")
            || lower.ends_with(".soundshed.presets")
            || lower.ends_with(".presets")
            || lower.ends_with(".zip")
        {
            self.proto
                .send("importPresetArchiveFile", serde_json::json!({ "path": path }));
            self.client.set_toast(tr("app.importingPresetArchive"));
        } else if lower.ends_with(".namz") {
            self.import_blend_archive_path(path);
        } else if lower.ends_with(".gp")
            || lower.ends_with(".gp3")
            || lower.ends_with(".gp4")
            || lower.ends_with(".gp5")
            || lower.ends_with(".gp7")
            || lower.ends_with(".gpx")
            || lower.ends_with(".musicxml")
            || lower.ends_with(".mxl")
            || lower.ends_with(".xml")
            || lower.ends_with(".capx")
            || lower.ends_with(".atex")
            || lower.ends_with(".alphatex")
        {
            // The engine stores a tab from its bytes (importPracticeToolTabData), as Nano Q and
            // the WebView send a dropped score; requestPracticeToolTab only reopens a stored id.
            match std::fs::read(path) {
                Ok(bytes) if bytes.len() <= 16 * 1024 * 1024 => {
                    self.page = Page::Jam;
                    self.jam_section = JamSection::PracticeTool;
                    self.jam_practice_tab = PracticeTab::Tablature;
                    self.proto.send(
                        "importPracticeToolTabData",
                        serde_json::json!({
                            "fileName": file_name,
                            "data": crate::protocol_ext::encode_base64(&bytes)
                        }),
                    );
                    self.client.set_toast(tr("app.loadingTablature"));
                }
                Ok(_) => self.client.set_toast(tr("app.theFileIsLargerThan")),
                Err(e) => self
                    .client
                    .set_toast(tr_args("app.theFileCouldNotBe", &[("value", &e)])),
            }
        } else if lower.ends_with(".nam") {
            let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                p.graph
                    .find_node(&self.selected_node_id)
                    .filter(|n| {
                        self.client
                            .find_effect_type(&n.node_type)
                            .is_some_and(|e| e.resource_type == "nam")
                    })
                    .or_else(|| {
                        p.graph.nodes.iter().find(|n| {
                            self.client
                                .find_effect_type(&n.node_type)
                                .is_some_and(|e| e.resource_type == "nam")
                        })
                    })
                    .map(|n| n.id.clone())
            });

            if let Some(nid) = target_nid {
                self.proto
                    .set_node_resource_with_path(&mut self.client, &nid, "nam", "", path, 0);
                self.client.set_toast(tr("app.loadedDroppedNamModel"));
            } else {
                self.proto.save_local_library_resource(path, "nam", "", false);
                self.client.set_toast(tr("app.importedNamModelIntoLibrary"));
            }
        } else if lower.ends_with(".ir") {
            let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                p.graph
                    .find_node(&self.selected_node_id)
                    .filter(|n| {
                        self.client
                            .find_effect_type(&n.node_type)
                            .is_some_and(|e| e.resource_type == "ir")
                    })
                    .or_else(|| {
                        p.graph.nodes.iter().find(|n| {
                            self.client
                                .find_effect_type(&n.node_type)
                                .is_some_and(|e| e.resource_type == "ir")
                        })
                    })
                    .map(|n| n.id.clone())
            });

            if let Some(nid) = target_nid {
                self.proto
                    .set_node_resource_with_path(&mut self.client, &nid, "ir", "", path, 0);
                self.client.set_toast(tr("app.loadedDroppedIr"));
            } else {
                self.proto.save_local_library_resource(path, "ir", "", false);
                self.client.set_toast(tr("app.importedIrIntoLibrary"));
            }
        } else if lower.ends_with(".wav")
            || lower.ends_with(".aif")
            || lower.ends_with(".aiff")
            || lower.ends_with(".mp3")
            || lower.ends_with(".flac")
            || lower.ends_with(".ogg")
            || lower.ends_with(".m4a")
        {
            if self.page == Page::Jam && self.jam_section == JamSection::PracticeTool {
                self.proto
                    .send("loadPracticeToolFile", serde_json::json!({ "path": path }));
                self.client.set_toast(tr("app.loadingAudioIntoPracticeTool"));
            } else if self.page == Page::Jam && self.jam_section == JamSection::RiffLibrary {
                self.import_dropped_riff_audio(path, &file_name);
            } else if lower.ends_with(".wav")
                || lower.ends_with(".aif")
                || lower.ends_with(".aiff")
                || lower.ends_with(".flac")
            {
                let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .find_node(&self.selected_node_id)
                        .filter(|n| {
                            self.client
                                .find_effect_type(&n.node_type)
                                .is_some_and(|e| e.resource_type == "ir")
                        })
                        .or_else(|| {
                            p.graph.nodes.iter().find(|n| {
                                self.client
                                    .find_effect_type(&n.node_type)
                                    .is_some_and(|e| e.resource_type == "ir")
                            })
                        })
                        .map(|n| n.id.clone())
                });

                if let Some(nid) = target_nid {
                    self.proto
                        .set_node_resource_with_path(&mut self.client, &nid, "ir", "", path, 0);
                    self.client.set_toast(tr("app.loadedDroppedIr"));
                } else if self.page == Page::Tones && self.tones_tab == TonesTab::Library {
                    self.proto.save_local_library_resource(path, "ir", "", false);
                    self.client.set_toast(tr("app.importedIrIntoLibrary"));
                } else {
                    self.import_dropped_riff_audio(path, &file_name);
                }
            } else {
                // Global audio drop (.mp3/.ogg/.m4a) outside Practice/Riff -> import as riff audio
                self.import_dropped_riff_audio(path, &file_name);
            }
        } else {
            let ext = std::path::Path::new(path)
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_else(|| file_name.clone());
            self.client
                .set_toast(tr_args("app.unsupportedFileType", &[("value", &ext)]));
        }
    }

    pub(super) fn import_dropped_riff_audio(&mut self, path: &str, file_name: &str) {
        const MAX_DROP_AUDIO_BYTES: u64 = 50 * 1024 * 1024;

        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_DROP_AUDIO_BYTES => {
                self.client
                    .set_toast(tr_args("app.theAudioFileCouldNot", &[("value", &"> 50 MB")]));
                return;
            }
            Err(e) => {
                self.client
                    .set_toast(tr_args("app.theAudioFileCouldNot", &[("value", &e)]));
                return;
            }
            Ok(_) => {}
        }

        match std::fs::read(path) {
            Ok(bytes) => {
                let met = &self.client.ext.metronome;
                let payload = serde_json::json!({
                    "data": crate::protocol_ext::encode_base64(&bytes),
                    "fileName": file_name,
                    "tempoBpm": met.bpm.clamp(30.0, 300.0),
                    "timeSigNum": met.time_sig_num.max(1),
                    "timeSigDen": met.time_sig_den.max(1),
                    "patternType": "click",
                });
                self.proto.send("importRiffWav", payload);
                self.client
                    .set_toast(tr_args("app.importingIntoRiffLibrary", &[("fileName", &file_name)]));
            }
            Err(e) => self
                .client
                .set_toast(tr_args("app.theAudioFileCouldNot", &[("value", &e)])),
        }
    }

    pub fn import_blend_archive_path(&mut self, path: &str) {
        let Ok(bytes) = std::fs::read(path) else {
            self.client.set_toast(tr("app.couldNotReadNamzBlend"));
            return;
        };
        let Some((blend_json, resources)) = crate::protocol_ext::read_namz_archive(&bytes) else {
            self.client.set_toast(tr("app.invalidOrUnsupportedNamzBlend"));
            return;
        };
        let Some(mut blend_val) = blend_json.get("blend").cloned() else {
            self.client.set_toast(tr("app.blendArchiveIsMissingBlend"));
            return;
        };
        let mut id_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();

        if let Some(res_arr) = blend_json.get("resources").and_then(|v| v.as_array()) {
            for r in res_arr {
                let file_name = r.get("fileName").and_then(|v| v.as_str()).unwrap_or("");
                let old_id = r.get("id").and_then(|v| v.as_str()).unwrap_or(file_name);
                let hash = r.get("hash").and_then(|v| v.as_str()).unwrap_or("");

                if !hash.is_empty()
                    && let Some(existing) = self.client.resources.get("nam").and_then(|list| {
                        list.iter()
                            .find(|x| !x.content_hash.is_empty() && x.content_hash.eq_ignore_ascii_case(hash))
                    })
                {
                    id_map.insert(old_id.to_string(), existing.id.clone());
                    continue;
                }

                if let Some(data) = resources.get(file_name) {
                    let stem: String = file_name
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() {
                                c.to_ascii_lowercase()
                            } else {
                                '-'
                            }
                        })
                        .collect();
                    let new_id = format!(
                        "blend-import-{}-{}",
                        stem.trim_matches('-'),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0)
                            % 1_000_000
                    );
                    id_map.insert(old_id.to_string(), new_id.clone());
                    self.proto.send(
                        "importRemoteResource",
                        serde_json::json!({
                            "provider": "blendArchive",
                            "resourceType": "nam",
                            "resourceId": new_id,
                            "name": r.get("name").and_then(|v| v.as_str()).unwrap_or(file_name),
                            "description": "",
                            "category": r.get("category").and_then(|v| v.as_str()).unwrap_or(""),
                            "subfolder": "blend-imports",
                            "fileName": file_name,
                            "hash": hash,
                            "metadata": { "provider": "blendArchive", "sourceFile": file_name },
                            "data": crate::protocol_ext::encode_base64(data),
                        }),
                    );
                }
            }
        }

        // Remap model resource IDs inside the blend definition and assign a fresh blend ID.
        if let Some(obj) = blend_val.as_object_mut() {
            let bname = obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.importedBlend"))
                .to_string();
            let new_blend_id = format!(
                "blend-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0)
            );
            obj.insert("id".to_string(), serde_json::json!(new_blend_id));

            if let Some(models) = obj.get_mut("models").and_then(|v| v.as_array_mut()) {
                for m in models.iter_mut() {
                    if let Some(old) = m.as_str()
                        && let Some(mapped) = id_map.get(old)
                    {
                        *m = serde_json::json!(mapped);
                    }
                }
            }

            if let Some(maps) = obj.get_mut("modelMappings").and_then(|v| v.as_array_mut()) {
                for m in maps.iter_mut() {
                    if let Some(old) = m.get("modelId").and_then(|v| v.as_str()).map(str::to_string)
                        && let Some(mapped) = id_map.get(&old)
                    {
                        m["modelId"] = serde_json::json!(mapped);
                    }
                }
            }

            self.proto
                .send("saveBlendDefinition", serde_json::json!({ "blend": blend_val }));
            self.client
                .set_toast(tr_args("app.importedBlend2", &[("bname", &bname)]));
        }
    }

    /// While a saved loop plays, the faders are its settings: a move updates the loop, and the
    /// list is saved half a second after the last change (web UI practiceTool loop settings).
    pub(super) fn sync_active_practice_loop(&mut self) {
        let pr = &mut self.client.ext.practice;

        if pr.looping
            && let Some(i) = pr.active_loop_idx
        {
            let now = crate::model_ext::PracticeLoopSettings::of(pr);

            if let Some(l) = pr.saved_loops.get_mut(i)
                && l.settings.is_some()
                && l.settings != Some(now)
            {
                l.settings = Some(now);
                self.practice_loop_save_at = Some(Instant::now());
            }
        }

        if self
            .practice_loop_save_at
            .is_some_and(|t| t.elapsed().as_millis() >= 500)
        {
            self.practice_loop_save_at = None;
            self.proto.save_practice_loops(&mut self.client);
        }
    }

    /// This UI's view as the host keeps it (under `uiViewState.rune`): the page and the tabs
    /// within it, so a restart or a reopened editor comes back where the user was. Settings is
    /// not a page to come back to: the page under it is saved instead.
    pub(super) fn current_ui_view(&self) -> SavedRuneView {
        let page = if self.page == Page::Settings {
            self.page_before_settings
        } else {
            self.page
        };
        SavedRuneView {
            page: Some(page),
            tones_tab: Some(self.tones_tab),
            jam_section: Some(self.jam_section),
            jam_practice_tab: Some(self.jam_practice_tab),
            settings_tab: Some(self.settings_tab),
        }
    }

    /// The "Transition animations" setting: whether view, panel, and overlay changes may be animated.
    pub fn transition_animations(&self) -> bool {
        self.client.ext.setting_bool(
            app_config::UI_TRANSITION_ANIMATIONS,
            app_config::UI_TRANSITION_ANIMATIONS_DEFAULT,
        )
    }

    /// The startup update check, as the web UI makes it: once, after the settings have arrived,
    /// and only when "Check for updates on startup" (`app.updateCheckEnabled`) is on.
    pub(super) fn maybe_check_for_updates(&mut self) {
        if self.update_check_done || !self.client.have_state {
            return;
        }

        self.update_check_done = true;

        let enabled = match self.client.ext.app_settings.get(app_config::APP_UPDATE_CHECK_ENABLED) {
            None => true,
            Some(v) => v.as_bool().unwrap_or_else(|| v.as_str() == Some("true")),
        };

        if enabled {
            self.proto
                .send("checkForUpdates", serde_json::json!({ "force": false }));
        }
    }

    /// Restores the saved view once, from the first `state` that carries one, then saves the view
    /// back to the host whenever it changes. Returns whether the view changed.
    pub(super) fn sync_ui_view_state(&mut self) -> bool {
        let mut changed = false;

        if let Some(view) = self.client.pending_ui_view_state.take()
            && !self.view_restored
        {
            self.view_restored = true;

            if let Some(saved) = SavedRuneView::from_view_state(&view) {
                if let Some(page) = saved.page {
                    if self.page != Page::Settings {
                        self.page = page;
                    }

                    self.page_before_settings = page;
                }

                if let Some(v) = saved.tones_tab {
                    self.tones_tab = v;
                }

                if let Some(v) = saved.jam_section {
                    self.jam_section = v;
                }

                if let Some(v) = saved.jam_practice_tab {
                    self.jam_practice_tab = v;
                }

                if let Some(v) = saved.settings_tab {
                    self.settings_tab = v;
                }

                self.last_view_saved = Some(self.current_ui_view());
                changed = true;
            }
        }

        if !self.view_restored {
            return changed;
        }

        let view = self.current_ui_view();

        if self.last_view_saved != Some(view) {
            self.proto.send(
                "uiViewStateChanged",
                serde_json::json!({ "patch": { "rune": view.to_json() } }),
            );
            self.last_view_saved = Some(view);
        }

        changed
    }

    /// The longest `poll_engine` may wait to run again when nothing else asks for it.
    pub fn poll_interval(&self) -> std::time::Duration {
        let sg = &self.client.ext.scale_guide;
        let pt_tab_playing = self.client.ext.practice.transport == "playing"
            && self.page == Page::Jam
            && self.jam_section == JamSection::PracticeTool
            && self.jam_practice_tab == PracticeTab::Tablature
            && !self.client.ext.practice.tab_data_base64.is_empty();
        // The Scale Guide lights notes as they sound; the Practice Tab cursor tracks playback.
        let ms = if (sg.playing && !sg.play_notes.is_empty()) || pt_tab_playing {
            33
        } else if self.signal_flow.releasing() {
            100
        } else {
            250
        };
        std::time::Duration::from_millis(ms)
    }
}
