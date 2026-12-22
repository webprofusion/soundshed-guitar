use super::*;

impl AppState {
    pub fn poll_engine(&mut self) -> bool {
        let drain = self.proto.drain_with_kind(&mut self.client);
        let mut should_repaint = drain.state_changed;
        self.missing_check_due |= drain.other_messages;

        // Fire Tier-2 startup requests once the first `state` has arrived so Frame 1 renders the
        // complete signal chain ahead of preset lists, folders, setlists, and looper metadata.
        if !self.deferred_startup_sent && self.client.have_state {
            self.deferred_startup_sent = true;
            self.proto.start_deferred();
        }

        if drain.state_changed {
            let saved = self.client.ext.app_settings.get(app_config::RESOURCES_SAVED_FILTERS);

            if let Some(upgraded) = saved_filters::upgraded(saved) {
                self.proto
                    .set_app_setting(&mut self.client, app_config::RESOURCES_SAVED_FILTERS, upgraded);
            }
        }

        if self.update_preset_rows_ahead(Instant::now()) {
            should_repaint = true;
        }

        let ext = &mut self.client.ext;

        if ext.folder_checks.apply(&mut ext.folder_roots) {
            should_repaint = true;
        }

        if let Some(url) = self.client.ext.pending_open_url.take() {
            self.proto.open_url(&url);
        }

        if let Some(picked_path) = self.client.ext.t3k_audio_picked_path.take() {
            self.t3k_audio_file_path = TextEdit::new(&picked_path);
            self.client.ext.t3k_audio_error.clear();
            self.client.ext.t3k_audio_seed_model = None;

            if let Some(dur) = probe_wav_duration_secs(&picked_path) {
                self.t3k_audio_start_sec = 0.0;
                self.t3k_audio_end_sec = dur.clamp(2.0, 15.0);
            }

            should_repaint = true;
        }

        if self.client.ext.t3k_fav_needs_refresh {
            self.client.ext.t3k_fav_needs_refresh = false;
            self.proto.send("refreshTone3000OAuth", serde_json::json!({}));
        }

        if self.client.ext.t3k_fav_retry_after_refresh
            && !self.client.ext.t3k_auth_expired
            && self.client.ext.t3k_oauth.status == "connected"
            && !self
                .client
                .ext
                .setting_str(crate::app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
                .is_empty()
        {
            self.client.ext.t3k_fav_retry_after_refresh = false;
            self.client
                .ext
                .t3k_query_cache
                .retain(|k, _| !k.starts_with("t3k:favorites:"));
            self.proto
                .fetch_tone3000_with_creator(&mut self.client, "favorites", "", "popular", "all", "");
            should_repaint = true;
        }

        if let Some(arrived_tid) = self.client.ext.t3k_models_arrived_for.take()
            && let Some(sel) = &self.client.ext.t3k_selected_tone
            && sel.id == arrived_tid
        {
            for m in &sel.models {
                if !m.download_url.is_empty() {
                    self.tones_t3k_selected_models.insert(m.id.clone());
                }
            }

            should_repaint = true;
        }

        if self.client.ext.community_pack_saved_close {
            self.client.ext.community_pack_saved_close = false;
            self.ts_pack_modal_open = false;
            self.proto.ts_fetch_my_packs(&self.client);

            if matches!(
                self.tones_community_section,
                CommunitySection::Packs | CommunitySection::MyContent
            ) {
                let sec = self.tones_community_section.wire_key();
                let q = self.tones_community_search.text.clone();
                self.proto.fetch_community(&mut self.client, sec, &q);
            }

            should_repaint = true;
        }

        if self.client.ext.community_profile_saved_close {
            self.client.ext.community_profile_saved_close = false;
            self.ts_profile_modal_open = false;
            should_repaint = true;
        }

        if self.client.ext.community_auth_just_verified {
            self.client.ext.community_auth_just_verified = false;
            self.proto
                .tone_sharing_action(serde_json::json!({ "action": "getConsent" }));
            self.proto.ts_fetch_my_packs(&self.client);

            if self.tones_community_section == CommunitySection::MyContent {
                let q = self.tones_community_search.text.clone();
                self.proto.fetch_community(&mut self.client, "mine", &q);
            }

            should_repaint = true;
        }

        // Output Status 500 ms display smoothing (matching WebView DspStatusAverager)
        if self.output_status_flyout_open {
            let need_refresh = self
                .client
                .ext
                .output_status_smoothed
                .updated_at
                .is_none_or(|t| t.elapsed().as_millis() >= 500);

            if need_refresh {
                let o = self.client.telemetry.output;
                let dp = &self.client.ext.dsp_perf;
                let l = &dp.output_loudness;
                self.client.ext.output_status_smoothed = crate::model_ext::OutputStatusSmoothed {
                    peak_db: o.peak_db,
                    rms_db: o.rms_db,
                    dsp_load_percent: dp.dsp_load_percent,
                    peak_dsp_load_percent: dp.peak_dsp_load_percent,
                    total_processing_us: dp.total_processing_us,
                    total_latency_samples: dp.total_latency_samples,
                    sample_rate: dp.sample_rate,
                    momentary: l.momentary,
                    short_term: l.short_term,
                    integrated: l.integrated,
                    updated_at: Some(Instant::now()),
                };
                should_repaint = true;
            }
        }

        if let Some(deep_link) = self.client.ext.pending_deep_link.take() {
            self.close_all_popovers();
            self.page = Page::Tones;
            self.tones_tab = TonesTab::Community;
            self.client.ext.community_deep_link_filter = deep_link.clone();
            self.tones_community_search = TextEdit::new(&deep_link);
            self.client
                .set_toast(tr_args("app.openingSharedTone", &[("deepLink", &deep_link)]));
            self.proto.fetch_community(&mut self.client, "presets", &deep_link);
            should_repaint = true;
        }

        // Complete "Import & create blend" once all queued TONE3000 model imports finish
        if self.client.ext.pending_blend_import.as_ref().is_some_and(|p| p.ready)
            && let Some(pbi) = self.client.ext.pending_blend_import.take()
            && !pbi.imported_model_ids.is_empty()
        {
            let mappings: Vec<crate::model_ext::BlendModelMapping> = pbi
                .imported_model_ids
                .iter()
                .enumerate()
                .map(|(i, mid)| {
                    let val = if pbi.imported_model_ids.len() > 1 {
                        (i as f64 / (pbi.imported_model_ids.len() - 1) as f64) * 10.0
                    } else {
                        5.0
                    };
                    let mut params = std::collections::BTreeMap::new();
                    params.insert("gain".to_string(), val);
                    crate::model_ext::BlendModelMapping {
                        resource_id: mid.clone(),
                        name: self
                            .client
                            .find_library_resource("nam", mid)
                            .map(|r| r.name.clone())
                            .unwrap_or_else(|| mid.clone()),
                        parameter_id: "gain".to_string(),
                        parameter_value: val,
                        parameters: params,
                        level_trim_db: 0.0,
                    }
                })
                .collect();
            let draft = crate::model_ext::BlendDefinition {
                id: format!(
                    "blend-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(1)
                ),
                name: pbi.title.clone(),
                category: if pbi.category.is_empty() {
                    "amp".to_string()
                } else {
                    pbi.category
                },
                mode: "interpolate".to_string(),
                axis: "params".to_string(),
                factory: false,
                parameters: vec!["gain".to_string()],
                models: pbi.imported_model_ids,
                tone_group_id: String::new(),
                tone_group_title: String::new(),
                model_mappings: mappings,
            };
            crate::ui::designers::open_blend_editor(self, draft);
            self.client
                .set_toast(tr_args("app.blendReadyToArrangeSave", &[("title", &pbi.title)]));
            should_repaint = true;
        }

        if !self.layout_prefs_hydrated && !self.client.ext.app_settings.is_empty() {
            self.layout_prefs_hydrated = true;
            self.controls_collapsed = self.client.ext.setting_bool(
                app_config::UI_CONTROLS_COLLAPSED,
                app_config::UI_CONTROLS_COLLAPSED_DEFAULT,
            );
            self.chain_collapsed = self
                .client
                .ext
                .setting_bool(app_config::UI_CHAIN_COLLAPSED, app_config::UI_CHAIN_COLLAPSED_DEFAULT);

            if let Some(h) = self
                .client
                .ext
                .app_settings
                .get(app_config::UI_SIGNAL_PATH_HEIGHT)
                .and_then(|v| v.as_f64())
            {
                self.chain_area_height = (h as f32).clamp(110.0, 420.0);
            }

            if let Some(pui) = self
                .client
                .ext
                .app_settings
                .get(app_config::JAM_PLAYER_UI)
                .and_then(|v| v.as_object())
            {
                if let (Some(x), Some(y)) = (
                    pui.get("x").and_then(|v| v.as_f64()),
                    pui.get("y").and_then(|v| v.as_f64()),
                ) {
                    self.backing_player_pos = [x as f32, y as f32];
                }

                if let Some(m) = pui.get("minimized").and_then(|v| v.as_bool()) {
                    self.backing_player_minimized = m;
                }
            }

            if let Some(sc) = self
                .client
                .ext
                .app_settings
                .get(app_config::JAM_SEARCH_CACHE)
                .and_then(|v| v.as_object())
            {
                if let Some(q) = sc.get("query").and_then(|v| v.as_str())
                    && self.jam_backing_search.text.is_empty()
                    && !q.is_empty()
                {
                    self.jam_backing_search = TextEdit::new(q);
                }

                if self.client.ext.backing_tracks.is_empty()
                    && let Some(arr) = sc.get("items").and_then(|v| v.as_array())
                {
                    self.client.ext.backing_tracks = arr
                        .iter()
                        .filter_map(|it| {
                            let vid = it.get("videoId").and_then(|v| v.as_str())?.to_string();
                            Some(crate::model_ext::BackingTrackVideo {
                                video_id: vid,
                                title: it
                                    .get("title")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(tr("common.backingTrack"))
                                    .to_string(),
                                channel: it.get("channel").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                thumbnail_url: it
                                    .get("thumbnailUrl")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                            })
                        })
                        .collect();
                }
            }

            self.proto.send_window_chrome_for_theme(&self.client.theme);
        }

        if let Some(cache_val) = self.client.ext.backing_search_cache_pending.take() {
            self.proto
                .set_app_setting(&mut self.client, app_config::JAM_SEARCH_CACHE, cache_val);
        }

        if self.layout_designer.saving
            && let Some(res) = self.client.ext.layout_save_status.take()
        {
            self.layout_designer.saving = false;

            match res {
                Ok(_) => {
                    self.layout_designer.save_error.clear();
                    self.layout_designer.open = false;
                }
                Err(err) => {
                    self.layout_designer.save_error = err;
                }
            }
        }

        self.sync_scale_guide_listen();
        self.sync_looper_enabled();
        // Keep the looper title field in sync whenever a saved loop project loads or resets.
        let lp_sig = format!(
            "{}|{}",
            self.client.ext.looper.project_id, self.client.ext.looper.project_title
        );

        if lp_sig != self.last_looper_project_sig {
            self.last_looper_project_sig = lp_sig;

            if !self.looper_title_edit.focused {
                self.looper_title_edit = TextEdit::new(self.client.ext.looper.project_title.trim());
            }
        }

        // Pre-fill the Riff Library path input from the engine's current storage path when empty & unfocused.
        if !self.riff_library_path_edit.focused
            && self.riff_library_path_edit.text.trim().is_empty()
            && !self.client.ext.riffs.storage_path.trim().is_empty()
        {
            self.riff_library_path_edit = TextEdit::new(self.client.ext.riffs.storage_path.trim());
            should_repaint = true;
        }

        // Close the Input Level Training modal only after the engine confirms the save succeeded.
        if self.client.ext.input_levelling.save_succeeded {
            self.client.ext.input_levelling.save_succeeded = false;

            if self.input_levelling_modal_open {
                self.input_levelling_modal_open = false;
                self.proto.stop_input_levelling_training();
                should_repaint = true;
            }
        }

        let want_audio_levels = self.page == Page::Settings
            && self.settings_tab == SettingsTab::AudioMidi
            && self.client.ext.environment.audio_device_settings;

        if !want_audio_levels && self.watching_audio_levels {
            self.watching_audio_levels = false;
            self.proto
                .audio_device_action("watchLevels", serde_json::json!({ "enabled": false }));
        }

        self.autoload_community_feed();
        self.autoload_tone3000_discover();
        self.autoload_backing_tracks();
        self.sync_youtube_player();
        self.sync_practice_tab_view();
        self.maybe_check_for_updates();

        if self.sync_remote_images() {
            should_repaint = true;
        }

        if !self.tones_local_setlist_synced && self.client.have_state {
            self.tones_local_setlist_synced = true;
            self.tones_local_setlist_open = self.client.ext.setting_bool(
                app_config::TONES_LOCAL_SETLIST_PANEL,
                app_config::TONES_LOCAL_SETLIST_PANEL_DEFAULT,
            );
            self.tones_community_list_view = self.client.ext.setting_str(
                app_config::TONE_SHARING_FEED_LAYOUT,
                app_config::TONE_SHARING_FEED_LAYOUT_DEFAULT,
            ) == "list";
            should_repaint = true;
        }

        // Auto-load the last Practice Tool project only when the user actually visits the
        // Practice Tool tab (matching WebView's `maybeAutoLoadLastPracticeToolProject`), never
        // on Play startup where it would overwrite the active preset and decode audio eagerly.
        if !self.pt_last_project_restored
            && self.client.have_state
            && self.page == Page::Jam
            && self.jam_section == JamSection::PracticeTool
        {
            self.pt_last_project_restored = true;

            if self.client.ext.practice.file_path.is_empty() {
                let last_id = self
                    .client
                    .ext
                    .setting_str(crate::practice_projects::LAST_PROJECT_KEY, "");

                if !last_id.is_empty() && crate::practice_projects::list(self).iter().any(|p| p.id == last_id) {
                    self.recall_practice_project(&last_id);
                    should_repaint = true;
                }
            }
        }

        // Auto-select all downloadable models once when a TONE3000 tone's models arrive (matching WebView initialTone3000ModelSelection)
        if let Some(tone) = &self.client.ext.t3k_selected_tone {
            if !tone.models.is_empty() && self.t3k_autoselected_tone_id != tone.id {
                self.t3k_autoselected_tone_id = tone.id.clone();

                for m in &tone.models {
                    if !m.download_url.is_empty() {
                        self.tones_t3k_selected_models.insert(m.id.clone());
                    }
                }

                should_repaint = true;
            }
        } else if !self.t3k_autoselected_tone_id.is_empty() {
            self.t3k_autoselected_tone_id.clear();
        }

        if self.check_missing_resources() {
            should_repaint = true;
        }

        // Host-requested Settings open (`openSettings`)
        if self.client.pending_open_settings {
            self.client.pending_open_settings = false;

            if self.page != Page::Settings {
                self.page_before_settings = self.page;
                self.page = Page::Settings;
            }

            should_repaint = true;
        }

        // Host/MIDI-triggered Tuner open/close (`tunerStarted` / `tunerStopped`)
        if let Some(open) = self.client.ext.pending_tuner_modal.take()
            && self.tuner_modal_open != open
        {
            self.tuner_modal_open = open;
            should_repaint = true;
        }

        // Imported custom layout (`layoutImported`)
        if let Some((et, lid, lv)) = self.client.ext.pending_imported_layout.take() {
            crate::ui::designers::load_imported_layout_into_designer(self, &et, &lid, lv);
            should_repaint = true;
        }

        // Deferred Composite Editor open after `openCompositeForEdit` completes
        if let Some(target_id) = self.pending_composite_edit_id.clone()
            && self.client.ext.composite_edit.active
            && self.client.ext.composite_edit.composite_id == target_id
        {
            self.pending_composite_edit_id = None;
            self.page = Page::Chain;
            crate::ui::designers::open_composite_editor_for_active(self, &target_id);
            should_repaint = true;
        }

        if self.sync_ui_view_state() {
            should_repaint = true;
        }

        self.sync_active_practice_loop();
        self.apply_pending_practice_project();
        let sg_visible = self.page == Page::Jam && self.jam_section == JamSection::ScaleGuide;

        if sg_visible && !self.scale_guide_was_visible {
            if !self.scale_guide_catalog_requested {
                self.scale_guide_catalog_requested = true;
                self.proto
                    .send("scaleGuide", serde_json::json!({ "action": "catalog" }));
            }

            self.proto.scale_guide_view_if_changed(&self.client.ext.scale_guide);
        }

        self.scale_guide_was_visible = sg_visible;

        // Hydrate full resource usage/storage stats and local-folder index stats lazily once
        // the user opens a panel that shows them.
        let in_library_or_picker =
            (self.page == Page::Tones && self.tones_tab == TonesTab::Library) || self.resource_picker.is_some();
        let in_settings_resources =
            self.page == Page::Settings && matches!(self.settings_tab, SettingsTab::General | SettingsTab::Collections);

        if self.client.have_state && (in_library_or_picker || in_settings_resources) {
            if !self.resource_library_usage_requested {
                self.resource_library_usage_requested = true;
                self.proto.request_resource_library();
            }

            if in_library_or_picker && !self.local_index_status_requested {
                self.local_index_status_requested = true;
                self.proto.get_local_index_status();
            }
        }

        // OS file drag-and-drop (`runeFilesDropped`)
        if !self.client.pending_dropped_files.is_empty() {
            let files: Vec<String> = std::mem::take(&mut self.client.pending_dropped_files);

            for fp in files {
                self.handle_dropped_file(&fp);
            }

            should_repaint = true;
        }

        // Fire queued post-save navigation ONLY after engine confirms `presetSaved`
        if self.client.preset_saved_seq != self.last_seen_preset_saved_seq {
            self.last_seen_preset_saved_seq = self.client.preset_saved_seq;

            if let Some(act) = self.after_save_action.take() {
                self.execute_preset_action(act);
                should_repaint = true;
            }
        }

        self.poll_timers_and_leases(&drain, sg_visible, &mut should_repaint);
        should_repaint
    }
}
