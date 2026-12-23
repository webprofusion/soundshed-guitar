use super::*;

impl AppState {
    pub(super) fn poll_timers_and_leases(
        &mut self,
        drain: &crate::protocol::DrainResult,
        sg_visible: bool,
        should_repaint: &mut bool,
    ) {
        let mut repaint = *should_repaint;

        // Debounced live Community search (300 ms after typing stops, matching WebView).
        if self.page == Page::Tones
            && self.tones_tab == TonesTab::Community
            && self.tones_community_section == CommunitySection::Presets
            && self.client.ext.community_deep_link_filter.is_empty()
        {
            if self.tones_community_search.text != self.tones_community_search_last_seen {
                self.tones_community_search_last_seen = self.tones_community_search.text.clone();
                self.tones_community_search_changed_at = Some(Instant::now());
            }

            if let Some(ts) = self.tones_community_search_changed_at
                && ts.elapsed() >= std::time::Duration::from_millis(300)
            {
                self.tones_community_search_changed_at = None;
                let q = self.tones_community_search.text.clone();

                if q.trim() != self.tones_community_search_executed.trim() {
                    self.tones_community_search_executed = q.clone();
                    self.client.ext.community_page = 1;
                    self.proto.fetch_community(&mut self.client, "items", &q);
                    repaint = true;
                }
            }
        }

        // Validate persisted Tone Sharing session on startup / session change
        let sid = self.client.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

        if !sid.is_empty() && sid != self.ts_auth_checked_sid && self.client.ext.community_user.is_none() {
            self.ts_auth_checked_sid = sid;
            self.proto.ts_auth_me(&mut self.client);
        }

        // Auto-dismiss notification toast after 4 seconds
        if self.client.toast.is_some()
            && let Some(ts) = self.client.toast_at
            && ts.elapsed() >= std::time::Duration::from_millis(4000)
        {
            self.client.toast = None;
            self.client.toast_at = None;
            repaint = true;
        }

        // Expire stale spectrum curves after 1 second of silence/bypass
        if !self.client.spectrum_bins.is_empty()
            && let Some(ts) = self.client.spectrum_updated_at
            && ts.elapsed() >= std::time::Duration::from_millis(1000)
        {
            self.client.spectrum_bins.clear();
            self.client.output_spectrum_bins.clear();
            self.client.spectrum_updated_at = None;
            repaint = true;
        }

        // Scale Guide Play lights each note as it sounds and advances a progression's active
        // chord/arpeggio as each chord comes due, so keep drawing while it plays.
        if self.client.ext.scale_guide.playing && !self.client.ext.scale_guide.play_notes.is_empty() {
            if sg_visible {
                let chord = self.client.ext.scale_guide.playback_chord();

                if chord != self.client.ext.scale_guide.play_last_chord {
                    self.client.ext.scale_guide.play_last_chord = chord;

                    if let Some(next) = chord {
                        let count = self.client.ext.scale_guide.progression_chords.len() as i32;

                        if count > 0 {
                            let wrapped = next.rem_euclid(count);

                            if wrapped != self.client.ext.scale_guide.progression_step {
                                self.client.ext.scale_guide.progression_step = wrapped;
                                self.proto.scale_guide_view(&self.client.ext.scale_guide);
                            }
                        }
                    }
                }
            }

            repaint = true;
        }

        // Auto-dismiss detected other-input signal hint after 8 seconds (unless hovered)
        if self.client.ext.other_input_hint.suggested_mode.is_some()
            && !self.client.ext.other_input_hint.hovered
            && let Some(shown_at) = self.client.ext.other_input_hint.shown_at
            && shown_at.elapsed() >= std::time::Duration::from_millis(8000)
        {
            self.hide_other_input_hint();
            repaint = true;
        }

        // Throttle high-frequency telemetry-only repaints (~24 Hz) and skip them behind heavy modals
        if drain.levels_changed {
            self.live_levels.update(&self.client.telemetry);
        }

        if self.tuner_modal_open && drain.tuner_changed {
            // Tuner readings are already engine-paced (~23 Hz); repaint every one so level
            // telemetry never beat-skips pitch updates.
            repaint = true;
        }

        self.signal_flow.update(&self.client, Instant::now());
        let view_shows_change = drain.telemetry_changed || (drain.levels_changed && self.live_levels.read_by_view());

        if view_shows_change && !repaint {
            let needs_live_telem = self.tuner_modal_open
                || self.global_eq_open
                || self.input_levelling_flyout_open
                || self.input_levelling_modal_open
                || self.gate_settings_flyout_open
                || self.output_status_flyout_open
                || self.looper_strip_open
                || !self.is_heavy_modal_open();

            if needs_live_telem {
                let min_interval = if self.tuner_modal_open {
                    std::time::Duration::from_millis(24)
                } else {
                    std::time::Duration::from_millis(42)
                };

                if self.last_telemetry_paint.elapsed() >= min_interval {
                    self.last_telemetry_paint = Instant::now();
                    repaint = true;
                }
            }
        } else if repaint {
            self.last_telemetry_paint = Instant::now();
        }

        // Trigger local index queries when Tones -> Library or Resource Picker (Index tab) filters change
        self.sync_local_index_query_if_needed();

        if drain.state_changed || drain.telemetry_changed || drain.levels_changed {
            if drain.state_changed
                && let Some(prev_ids) = &self.pending_select_new_node
            {
                let added_id = self.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .nodes
                        .iter()
                        .find(|n| {
                            n.id != crate::model::INPUT_NODE_ID
                                && n.id != crate::model::OUTPUT_NODE_ID
                                && !prev_ids.contains(&n.id)
                        })
                        .map(|n| n.id.clone())
                });

                if let Some(new_id) = added_id {
                    self.pending_select_new_node = None;
                    self.select_node(new_id);
                }
            }

            self.ensure_valid_selection();
            self.request_response_if_needed();
            // Auto-apply Gate Learn threshold when engine reports "done" (guarded against preset switch)
            let gl = &self.client.ext.gate_learn;

            if gl.state == "done" {
                let sig = format!(
                    "{}:{}:{:.2}:{}",
                    gl.scope,
                    gl.node_id,
                    gl.threshold_db,
                    gl.bands_threshold_db.len()
                );
                // The preset Learn was started on (gate_learn.rs), which may not be the one playing now.
                let same_preset = gl.scope != "preset"
                    || self.gate_learn_preset_id.is_empty()
                    || self.gate_learn_preset_id == self.client.active_preset_id;

                if sig != self.gate_learn_applied_sig && same_preset {
                    self.gate_learn_applied_sig = sig;

                    if gl.scope == "global" || gl.node_id == "global_gate" {
                        self.client.global_chain.gate_threshold_db = gl.threshold_db;
                        self.proto
                            .set_global_chain_param("gate.threshold", serde_json::json!(gl.threshold_db));
                    } else if !gl.node_id.is_empty() {
                        let nid = gl.node_id.clone();
                        let bands = gl.bands_threshold_db.clone();
                        let thr = gl.threshold_db;

                        if !bands.is_empty() {
                            for (i, bt) in bands.iter().enumerate() {
                                self.proto
                                    .set_node_param(&mut self.client, &nid, &format!("threshold{}", i + 1), *bt);
                            }
                        } else {
                            self.proto.set_node_param(&mut self.client, &nid, "threshold", thr);
                        }
                    }
                }
            } else if gl.state == "listening" {
                self.gate_learn_applied_sig.clear();
            }
        }

        // Renew 5-second engine leases every 2 seconds while relevant panels are visible
        if self.lease_last_renew.elapsed() >= std::time::Duration::from_millis(2000) {
            self.lease_last_renew = Instant::now();

            if self.global_eq_open {
                self.proto.watch_spectrum("post", "global_eq");
                self.last_spectrum_watch_key = "post::global_eq".to_string();
            } else if matches!(self.page, Page::Chain | Page::Effect)
                && !self.selected_node_id.is_empty()
                && !self.is_heavy_modal_open()
                && self
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&self.selected_node_id))
                    .is_some_and(|n| Self::node_needs_spectrum(&n.node_type))
            {
                self.proto.watch_spectrum("preset", &self.selected_node_id);
                self.last_spectrum_watch_key = format!("preset::{}", self.selected_node_id);
            } else if !self.last_spectrum_watch_key.is_empty() {
                self.proto.stop_spectrum_watch();
                self.last_spectrum_watch_key.clear();
            }

            if self.effect_dsp_drawer_open && !self.selected_node_id.is_empty() {
                self.proto.watch_loudness("preset", &self.selected_node_id);
            }

            if self.output_status_flyout_open {
                let items = crate::ui::control_bar::output_status_shown_items(self);

                if items
                    .iter()
                    .any(|k| matches!(k.as_str(), "momentary" | "shortTerm" | "integrated"))
                {
                    self.proto.watch_loudness("output", "");
                }
            }

            if self.page == Page::Settings
                && self.settings_tab == SettingsTab::AudioMidi
                && self.client.ext.environment.audio_device_settings
            {
                self.watching_audio_levels = true;
                self.proto
                    .audio_device_action("watchLevels", serde_json::json!({ "enabled": true }));
            }
        }

        *should_repaint = repaint;
    }
}
