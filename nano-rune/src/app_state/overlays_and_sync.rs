use super::*;

impl AppState {
    pub fn sync_local_index_query_if_needed(&mut self) {
        // 1. Tones -> Library tab
        if self.page == Page::Tones && self.tones_tab == TonesTab::Library {
            let needs_index = self.tones_lib_source == "all"
                || self.tones_lib_source == "all_folders"
                || self.tones_lib_source.starts_with("folder:");

            if needs_index {
                let (scope, folder_path, library_filter) = if let Some(fp) =
                    self.tones_lib_source.strip_prefix("folder:")
                {
                    let dir = if !self.tones_lib_browse_dir.is_empty() && self.tones_lib_browse_dir.starts_with(fp) {
                        self.tones_lib_browse_dir.as_str()
                    } else {
                        fp
                    };
                    ("subfolders", dir, "")
                } else if self.tones_lib_source == "all_folders" {
                    ("all", "", "")
                } else {
                    ("all", "", "notIn")
                };
                let tags = crate::ui::tones::library_query_tags(self);

                let index_kind = match self.tones_lib_kind.as_str() {
                    "nam" | "ir" => self.tones_lib_kind.as_str(),
                    "cat:cab" | "cat:reverb" => "ir",
                    k if k.starts_with("cat:") => "nam",
                    _ => "all",
                };

                let index_sort = match self.tones_lib_sort.as_str() {
                    "modified" | "newest" => "modified",
                    "size" => "size",
                    _ => "name",
                };

                let sig = format!(
                    "tlib|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                    scope,
                    folder_path,
                    library_filter,
                    index_kind,
                    index_sort,
                    self.tones_lib_search.text.trim(),
                    tags.join(","),
                    self.tones_lib_arch,
                    self.tones_lib_favorites_only,
                );

                if sig != self.client.ext.local_index.last_query_sig {
                    self.client.ext.local_index.last_query_sig = sig;
                    self.tones_lib_page = 0;
                    self.proto.query_local_index(
                        &mut self.client,
                        scope,
                        folder_path,
                        self.tones_lib_search.text.trim(),
                        index_kind,
                        library_filter,
                        self.tones_lib_favorites_only,
                        index_sort,
                        &tags,
                        0,
                        200,
                    );
                }
            }
        }

        // 2. Resource Picker modal (Library + Folders rail, or TONE3000)
        if let Some(rp) = self.resource_picker.clone() {
            if self.resource_picker_tab == ResourcePickerTab::Library {
                let needs_index =
                    self.rp_source == "all" || self.rp_source == "all_folders" || self.rp_source.starts_with("folder:");

                if needs_index {
                    let lim = self.rp_index_limit.max(120);
                    let (src, folder) = if let Some(fp) = self.rp_source.strip_prefix("folder:") {
                        let active_dir = if !self.rp_browse_dir.is_empty() {
                            self.rp_browse_dir.as_str()
                        } else {
                            fp
                        };
                        ("folder", active_dir)
                    } else {
                        ("all", "")
                    };

                    let sort = match self.rp_sort.as_str() {
                        "newest" | "modified" => "modified",
                        "size" => "size",
                        _ => "name",
                    };

                    let sig = format!(
                        "rp|{}|{}|{}|{}|{}|{}|{}|{}",
                        rp.resource_type,
                        self.rp_source,
                        folder,
                        self.resource_search.text.trim(),
                        self.rp_favorites_only,
                        sort,
                        self.rp_tag_filter,
                        lim
                    );

                    if sig != self.resource_picker_index_sig {
                        self.resource_picker_index_sig = sig;
                        self.client.ext.local_index.last_query_sig.clear();
                        let tags: Vec<String> = if self.rp_tag_filter.is_empty() {
                            Vec::new()
                        } else {
                            vec![self.rp_tag_filter.clone()]
                        };
                        let library_filter = if self.rp_source == "all" { "notIn" } else { "" };
                        self.proto.query_local_index(
                            &mut self.client,
                            src,
                            folder,
                            self.resource_search.text.trim(),
                            &rp.resource_type,
                            library_filter,
                            self.rp_favorites_only,
                            sort,
                            &tags,
                            0,
                            lim,
                        );
                    }
                }
            } else if self.resource_picker_tab == ResourcePickerTab::Tone3000 && self.rp_t3k_mode != RpT3kMode::ByAudio
            {
                let mode = if self.rp_t3k_mode == RpT3kMode::Favorites {
                    "favorites"
                } else {
                    "search"
                };
                let q = self.resource_search.text.trim().to_string();
                let cat = if self.rp_t3k_category.is_empty() {
                    if rp.resource_type == "ir" {
                        "ir".to_string()
                    } else {
                        "amp".to_string()
                    }
                } else {
                    self.rp_t3k_category.clone()
                };
                let sort = self.rp_t3k_sort.clone();
                let arch = self.client.ext.t3k_arch.clone();
                let page = self.client.ext.t3k_page.max(1);
                let sig = format!("rp-t3k|{mode}|{cat}|{sort}|{arch}|{page}");

                if sig != self.rp_t3k_sig && !self.client.ext.t3k_loading {
                    self.rp_t3k_sig = sig;
                    self.proto.fetch_tone3000(&mut self.client, mode, &q, &sort, &cat);
                }
            }
        }
    }

    /// Listens only while the Scale Guide is on screen and its Listen is on, with chroma in Chords
    /// mode, as the WebView's syncListening; leaving the page stops the engine listening.
    /// Opening Tones > Community loads its feed once, as the WebView does; Refresh loads again.
    pub(super) fn autoload_community_feed(&mut self) {
        if self.community_autoloaded || self.page != Page::Tones || self.tones_tab != TonesTab::Community {
            return;
        }

        self.community_autoloaded = true;
        let ext = &self.client.ext;

        if ext.community_items.is_empty() && !ext.community_loading {
            self.proto.fetch_community(&mut self.client, "items", "");
        }
    }

    pub(super) fn autoload_tone3000_discover(&mut self) {
        if self.t3k_autoloaded || self.page != Page::Tones || self.tones_tab != TonesTab::Tone3000 {
            return;
        }

        self.t3k_autoloaded = true;

        if self.tones_t3k_mode == T3kMode::Discover
            && self.client.ext.t3k_discover_tones.is_empty()
            && !self.client.ext.t3k_discover_loading
        {
            self.proto.fetch_tone3000_discover(&mut self.client, false);
        }
    }

    pub(super) fn autoload_backing_tracks(&mut self) {
        if self.backing_autoloaded || self.page != Page::Jam || self.jam_section != JamSection::BackingSearch {
            return;
        }

        if !self.client.have_state {
            return;
        }

        self.backing_autoloaded = true;

        if self.client.ext.backing_tracks.is_empty() && !self.client.ext.backing_loading {
            let api_key = self.client.ext.setting_str(app_config::JAM_YOUTUBE_API_KEY, "");

            if !api_key.trim().is_empty() {
                let q = self.jam_backing_search.text.clone();
                self.proto.fetch_backing_tracks(&mut self.client, &q);
            }
        }
    }

    pub(super) fn is_webview_overlay_occluded(&self) -> bool {
        self.is_heavy_modal_open()
            || self.dropdown.is_some()
            || self.gate_settings_flyout_open
            || self.output_status_flyout_open
            || self.input_mode_flyout_open
            || self.input_levelling_flyout_open
            || self.bpm_popover_open
            || self.sg_setup_open
            || self.context_menu.is_some()
    }

    /// Synchronises the native WebView2 child window for the floating Jam YouTube player.
    pub(super) fn sync_youtube_player(&mut self) {
        // Only Windows has a web view to play it in here: the browser does elsewhere.
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            if std::mem::take(&mut self.backing_player_open)
                && let Some(track) = self.client.ext.active_backing_track.take()
            {
                let id = track.video_id.trim();
                self.proto
                    .open_url(&format!("{}?v={id}", app_config::LINK_YOUTUBE_WATCH));
            }

            return;
        }

        let overlay_occluded = self.is_webview_overlay_occluded();

        let (url, rect, visible) = if self.backing_player_open {
            if let Some(vid) = &self.client.ext.active_backing_track {
                let embed_url = format!("{}?v={}", app_config::LINK_YOUTUBE_EMBED, vid.video_id.trim());
                let r = self.backing_player_viewport.unwrap_or([
                    (self.viewport[0] - 400.0).max(16.0),
                    (self.viewport[1] - 280.0).max(60.0),
                    380.0,
                    214.0,
                ]);
                let vis = !self.backing_player_minimized && !overlay_occluded && r[2] > 20.0 && r[3] > 20.0;
                (embed_url, r, vis)
            } else {
                (String::new(), [0.0; 4], false)
            }
        } else {
            (String::new(), [0.0; 4], false)
        };

        let sig = format!(
            "{}|{}|{}|{}|{}|{}",
            url,
            rect[0].round() as i32,
            rect[1].round() as i32,
            rect[2].round() as i32,
            rect[3].round() as i32,
            visible as u8
        );

        if sig != self.last_yt_player_sig {
            self.last_yt_player_sig = sig;
            self.proto
                .set_youtube_player(&url, rect[0], rect[1], rect[2], rect[3], visible);
        }
    }

    /// Synchronises only the native alphaTab WebView2 bounds (called both from `on_layout_tx` on
    /// scroll/resize and from `sync_practice_tab_view`).
    pub fn sync_practice_tab_bounds(&mut self) {
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            return;
        }

        let pt = &self.client.ext.practice;
        let has_tab = !pt.tab_data_base64.is_empty() && !pt.tab_webview_unavailable;
        let wanted = self.page == Page::Jam
            && self.jam_section == JamSection::PracticeTool
            && self.jam_practice_tab == PracticeTab::Tablature
            && has_tab
            && !self.is_webview_overlay_occluded();

        let (rect, visible) = if wanted {
            if let Some(slot) = self.practice_tab_sync.viewport {
                let clip =
                    self.practice_tab_sync
                        .scroll_viewport
                        .unwrap_or([0.0, 0.0, self.viewport[0], self.viewport[1]]);
                let left = slot[0].max(clip[0]).max(0.0);
                let top = slot[1].max(clip[1]).max(0.0);
                let right = (slot[0] + slot[2]).min(clip[0] + clip[2]).min(self.viewport[0]);
                let bottom = (slot[1] + slot[3]).min(clip[1] + clip[3]).min(self.viewport[1]);
                let w = (right - left).max(0.0);
                let h = (bottom - top).max(0.0);
                let z = self.client.zoom.max(0.25);
                ([left * z, top * z, w * z, h * z], w >= 40.0 && h >= 40.0)
            } else {
                ([0.0; 4], false)
            }
        } else {
            ([0.0; 4], false)
        };

        let sig = format!(
            "{}|{}|{}|{}|{}",
            rect[0].round() as i32,
            rect[1].round() as i32,
            rect[2].round() as i32,
            rect[3].round() as i32,
            visible as u8
        );

        if sig != self.practice_tab_sync.last_bounds_sig {
            self.practice_tab_sync.last_bounds_sig = sig;
            self.proto.send(
                "runePracticeTab",
                serde_json::json!({
                    "action": "bounds",
                    "x": rect[0],
                    "y": rect[1],
                    "w": rect[2],
                    "h": rect[3],
                    "visible": visible,
                }),
            );
        }
    }

    /// Synchronises the native Win32 WebView2 alphaTab tablature host (score load, track, staves,
    /// cursor tick, beat-click seek, and bounds).
    pub(super) fn sync_practice_tab_view(&mut self) {
        if let Some(sec) = self.client.ext.practice.pending_tab_seek_sec.take() {
            self.pt_last_click_sec = Some(sec);
            self.proto
                .practice_cmd("seekPracticeToolFile", serde_json::json!({ "seconds": sec }));
        }

        if cfg!(any(target_os = "macos", target_os = "linux")) {
            if !self.client.ext.practice.tab_data_base64.is_empty() {
                self.client.ext.practice.tab_webview_unavailable = true;
            }

            return;
        }

        let has_data = !self.client.ext.practice.tab_data_base64.is_empty();

        if !has_data {
            if self.practice_tab_sync.last_loaded_gen != 0 {
                self.practice_tab_sync.last_loaded_gen = 0;
                self.practice_tab_sync.last_bounds_sig.clear();
                self.proto
                    .send("runePracticeTab", serde_json::json!({ "action": "clear" }));
            } else {
                self.sync_practice_tab_bounds();
            }

            return;
        }

        let tab_gen = self.client.ext.practice.tab_generation;
        let track_idx = self.client.ext.practice.tab_track_idx;
        let staves = self.client.ext.practice.tab_staves.clone();

        if tab_gen != self.practice_tab_sync.last_loaded_gen && !self.client.ext.practice.tab_webview_unavailable {
            self.practice_tab_sync.last_loaded_gen = tab_gen;
            self.practice_tab_sync.last_track_idx = track_idx;
            self.practice_tab_sync.last_staves = staves.clone();
            self.practice_tab_sync.last_pos_ms = -1;
            let data = self.client.ext.practice.tab_data_base64.clone();
            self.proto.send(
                "runePracticeTab",
                serde_json::json!({
                    "action": "load",
                    "generation": tab_gen,
                    "data": data,
                    "trackIdx": track_idx,
                    "staves": staves,
                }),
            );
        } else if !self.client.ext.practice.tab_webview_unavailable {
            if track_idx != self.practice_tab_sync.last_track_idx {
                self.practice_tab_sync.last_track_idx = track_idx;
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "setTrack",
                        "trackIdx": track_idx,
                    }),
                );
            }

            if staves != self.practice_tab_sync.last_staves {
                self.practice_tab_sync.last_staves = staves.clone();
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "setStaves",
                        "staves": staves,
                    }),
                );
            }
        }

        self.sync_practice_tab_bounds();

        let visible_tab = self.page == Page::Jam
            && self.jam_section == JamSection::PracticeTool
            && self.jam_practice_tab == PracticeTab::Tablature
            && !self.client.ext.practice.tab_webview_unavailable
            && !self.is_webview_overlay_occluded();

        if visible_tab && self.client.ext.practice.duration_sec > 0.0 {
            let pos_ms = (self.client.ext.practice.position_sec * 1000.0).round() as i64;
            let dur_ms = (self.client.ext.practice.duration_sec * 1000.0).round() as i64;
            let playing = self.client.ext.practice.transport == "playing";

            if playing != self.practice_tab_sync.last_playing
                || (pos_ms - self.practice_tab_sync.last_pos_ms).abs() >= 30
            {
                self.practice_tab_sync.last_playing = playing;
                self.practice_tab_sync.last_pos_ms = pos_ms;
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "tick",
                        "ms": pos_ms,
                        "playing": playing,
                        "durationMs": dur_ms,
                    }),
                );
            }
        }
    }

    /// Flushes remote image URLs queued during view building and decodes arrived image bytes.
    pub(super) fn sync_remote_images(&mut self) -> bool {
        let mut changed = false;

        if !self.client.ext.incoming_remote_images.is_empty() {
            let incoming = std::mem::take(&mut self.client.ext.incoming_remote_images);

            for (url, bytes) in incoming {
                self.assets.insert_remote_image(&url, bytes);
                changed = true;
            }
        }

        let pending = self.assets.drain_pending_remote_urls();

        for url in pending {
            self.proto.http_get(&format!("img:{url}"), &url, "{}", true);
        }

        changed
    }

    pub fn sync_scale_guide_listen(&mut self) {
        let sg = &self.client.ext.scale_guide;
        let enabled = sg.listen_enabled && self.page == Page::Jam && self.jam_section == JamSection::ScaleGuide;
        let chroma = enabled && sg.mode == "chord";
        let want = (enabled, chroma);

        if (self.scale_guide_listen_sent.is_none() && !enabled) || self.scale_guide_listen_sent == Some(want) {
            return;
        }

        self.scale_guide_listen_sent = Some(want);
        self.proto
            .tuner_action("listen", serde_json::json!({ "enabled": enabled, "chroma": chroma }));
    }

    /// Whether the looper can be used: its feature is on and the app is the standalone one.
    pub fn looper_available(&self) -> bool {
        self.client.ext.feature_enabled("looper") && self.client.ext.looper.available
    }

    /// Open, and still allowed to be: switching the feature off takes the strip away with it.
    pub fn looper_strip_shown(&self) -> bool {
        self.looper_strip_open && self.looper_available()
    }

    pub fn toggle_looper_strip(&mut self) {
        self.looper_strip_open = !self.looper_strip_open && self.looper_available();

        if self.looper_strip_open {
            self.proto.send("getLooperState", serde_json::json!({}));
        }
    }

    /// The engine follows the feature flag (`looper.ts`), so a riff can be added before the strip
    /// has ever been opened. Sent once per change of mind, until the engine's state agrees.
    pub(super) fn sync_looper_enabled(&mut self) {
        let l = &self.client.ext.looper;

        if !l.known || !l.available || self.client.ext.app_settings.is_empty() {
            return;
        }

        let on = self.client.ext.feature_enabled("looper");

        if l.enabled == on {
            self.looper_enabled_sent = None;
        } else if self.looper_enabled_sent != Some(on) {
            self.looper_enabled_sent = Some(on);
            self.proto.set_looper(serde_json::json!({ "enabled": on }));
        }
    }

    pub fn undo_chain(&mut self) {
        // A knob moved after this is a new step, however soon.
        self.client.chain_history.last_param_edit = None;

        if let Some(prev) = self.client.chain_history.undo_stack.pop()
            && let Some(p) = &mut self.client.active_preset
        {
            let before = p.graph.clone();
            self.client.chain_history.redo_stack.push(before.clone());
            p.graph = prev;
            self.ensure_valid_selection();
            self.proto.sync_graph_diff_or_full(&self.client, &before);
        }
    }

    pub fn redo_chain(&mut self) {
        // A knob moved after this is a new step, however soon.
        self.client.chain_history.last_param_edit = None;

        if let Some(next) = self.client.chain_history.redo_stack.pop()
            && let Some(p) = &mut self.client.active_preset
        {
            let before = p.graph.clone();
            self.client.chain_history.undo_stack.push(before.clone());
            p.graph = next;
            self.ensure_valid_selection();
            self.proto.sync_graph_diff_or_full(&self.client, &before);
        }
    }

    pub fn toggle_ab(&mut self) {
        if let Some(p) = &mut self.client.active_preset {
            let before = p.graph.clone();

            if self.client.chain_history.active_slot_b {
                self.client.chain_history.slot_b = Some(before.clone());

                if let Some(a) = self.client.chain_history.slot_a.clone() {
                    p.graph = a;
                }

                self.client.chain_history.active_slot_b = false;
            } else {
                self.client.chain_history.slot_a = Some(before.clone());

                if let Some(b) = self.client.chain_history.slot_b.clone() {
                    p.graph = b;
                } else {
                    self.client.chain_history.slot_b = Some(before.clone());
                }

                self.client.chain_history.active_slot_b = true;
            }

            self.ensure_valid_selection();
            self.proto.sync_graph_diff_or_full(&self.client, &before);
        }
    }

    pub fn copy_a_to_b(&mut self) {
        if let Some(p) = &self.client.active_preset {
            if self.client.chain_history.active_slot_b {
                self.client.chain_history.slot_a = Some(p.graph.clone());
            } else {
                self.client.chain_history.slot_b = Some(p.graph.clone());
            }
        }
    }
}
