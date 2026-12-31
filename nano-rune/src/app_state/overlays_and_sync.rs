use super::*;

impl AppState {
    pub fn sync_local_index_query_if_needed(&mut self) {
        crate::ui::library::query::sync(self);
        crate::ui::library::picker_t3k::sync(self);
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

    pub(super) fn is_webview_overlay_occluded(&self) -> bool {
        self.is_heavy_modal_open()
            || self.dropdown.is_some()
            || self.gate_settings_flyout_open
            || self.transpose_flyout_open
            || self.output_status_flyout_open
            || self.input_mode_flyout_open
            || self.input_levelling_flyout_open
            || self.bpm_popover_open
            || self.record_menu_open
            || self.sg_setup_open
            || self.pt_mix_open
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
                let r =
                    self.backing_player_viewport
                        .unwrap_or([(self.viewport[0] - 444.0).max(16.0), 150.0, 420.0, 236.0]);
                let vis = !self.backing_player_minimized && !overlay_occluded && r[2] > 20.0 && r[3] > 20.0;
                (embed_url, r, vis)
            } else {
                (String::new(), [0.0; 4], false)
            }
        } else {
            (String::new(), [0.0; 4], false)
        };

        // The layout is in the zoomed view's points; the host places the player in the window's.
        let zoom = self.client.zoom.max(0.25);
        let rect = rect.map(|v| v * zoom);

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
    /// sync points, cursor tick, beat-click seek, and bounds).
    pub(super) fn sync_practice_tab_view(&mut self) {
        if let Some(sec) = self.client.ext.practice.pending_tab_seek_sec.take() {
            self.jam_ui.jump_back_point = Some(sec);
            self.proto
                .practice_cmd("seekPracticeToolFile", serde_json::json!({ "seconds": sec }));
        }

        if std::mem::take(&mut self.client.ext.practice.pending_tab_play_pause) {
            self.toggle_practice_playback();
        }

        if let Some(points) = self.client.ext.practice.pending_tab_points.take() {
            self.practice_tab_sync.last_points = points.clone();
            self.set_practice_tab_points(points);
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
            self.refresh_practice_tab_points();
            self.practice_tab_sync.last_points = self.practice_tab_sync.points.clone();
            let data = self.client.ext.practice.tab_data_base64.clone();
            self.proto.send(
                "runePracticeTab",
                serde_json::json!({
                    "action": "load",
                    "generation": tab_gen,
                    "data": data,
                    "trackIdx": track_idx,
                    "staves": staves,
                    "syncPoints": self.practice_tab_sync.points,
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

            if self.practice_tab_sync.points != self.practice_tab_sync.last_points {
                self.practice_tab_sync.last_points = self.practice_tab_sync.points.clone();
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "setPoints",
                        "syncPoints": self.practice_tab_sync.points,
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
            // The page runs on by itself between ticks while the track plays. A paused one is placed
            // to the millisecond, as a note is synced to where it stands.
            let step = if playing { 30 } else { 1 };

            if playing != self.practice_tab_sync.last_playing
                || (pos_ms - self.practice_tab_sync.last_pos_ms).abs() >= step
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
                        "rate": self.client.ext.practice.speed,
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
                self.images_out = self.images_out.saturating_sub(1);
                changed = true;
            }
        }

        // The host answers four requests at a time. Pictures leave one of them free, so that a
        // search does not wait for a page of them; those asked for last are on screen now, the
        // first of them at the top.
        self.images_waiting
            .extend(self.assets.drain_pending_remote_urls().into_iter().rev());

        while self.images_out < 3
            && let Some(url) = self.images_waiting.pop()
        {
            self.images_out += 1;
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

    /// Whether the footer offers to record a riff: the standalone app's, with Recording on. In
    /// a DAW the host records.
    pub fn footer_record_shown(&self) -> bool {
        self.client.ext.environment.standalone && self.client.ext.feature_enabled("recording")
    }

    /// Whether the footer offers to tap the tempo: a DAW's project sets its own.
    pub fn footer_tap_shown(&self) -> bool {
        self.client.ext.environment.standalone
    }

    /// Whether the looper can be used: its feature is on and the app is the standalone one.
    pub fn looper_available(&self) -> bool {
        self.client.ext.feature_enabled("recording") && self.client.ext.looper.available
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

        let on = self.client.ext.feature_enabled("recording");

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
            // Each slot has its own undo and redo steps.
            let history = &mut self.client.chain_history;
            history.last_param_edit = None;
            std::mem::swap(&mut history.undo_stack, &mut history.other_steps.0);
            std::mem::swap(&mut history.redo_stack, &mut history.other_steps.1);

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

    /// Copies the slot that plays over the other one, which can undo it.
    pub fn copy_a_to_b(&mut self) {
        let Some(p) = &self.client.active_preset else {
            return;
        };
        let history = &mut self.client.chain_history;

        let other = if history.active_slot_b {
            &mut history.slot_a
        } else {
            &mut history.slot_b
        };

        if let Some(replaced) = other.replace(p.graph.clone()) {
            history.other_steps.0.push(replaced);
            history.other_steps.1.clear();
        }
    }
}

// Elsewhere the video opens in the browser, so nothing is placed.
#[cfg(all(test, not(any(target_os = "macos", target_os = "linux"))))]
mod tests {
    use super::*;

    #[test]
    fn the_video_is_placed_where_the_zoomed_panel_is() {
        let mut s = AppState::for_ui_tests();
        s.client.zoom = 1.5;
        s.client.ext.active_backing_track = Some(Default::default());
        s.backing_player_open = true;
        s.backing_player_viewport = Some([100.0, 40.0, 400.0, 200.0]);
        s.sync_youtube_player();
        assert!(
            s.last_yt_player_sig.contains("|150|60|600|300|"),
            "{}",
            s.last_yt_player_sig
        );
    }
}
