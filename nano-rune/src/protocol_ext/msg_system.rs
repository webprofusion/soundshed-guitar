use super::*;

/// The names in a message's list of text, such as the models a preview plays without.
fn names_in(m: &Value, key: &str) -> Vec<String> {
    m.get(key)
        .and_then(|v| v.as_array())
        .map(|names| names.iter().filter_map(|n| n.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        "appInfo" => {
            if let Some(v) = m.get("version").and_then(|v| v.as_str()) {
                state.ext.app_info.version = v.to_string();
            }

            if let Some(v) = m.get("os").and_then(|v| v.as_str()) {
                state.ext.app_info.os = v.to_string();
            }

            if let Some(v) = m.get("cpu").and_then(|v| v.as_str()) {
                state.ext.app_info.cpu = v.to_string();
            }

            if let Some(v) = m.get("dataFolder").and_then(|v| v.as_str()) {
                state.ext.app_info.data_folder = v.to_string();
            }

            true
        }
        "audioDeviceState" => {
            state.ext.audio_device_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if let Some(st) = m.get("state").and_then(|v| v.as_object()) {
                let ad = &mut state.ext.audio_device;
                ad.known = true;
                ad.device_types = st
                    .get("deviceTypes")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                ad.device_type = st.get("deviceType").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.separate_io = st.get("separateIO").and_then(|v| v.as_bool()).unwrap_or(true);
                ad.input_devices = st
                    .get("inputDevices")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                ad.output_devices = st
                    .get("outputDevices")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                ad.input_device = st.get("inputDevice").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.output_device = st
                    .get("outputDevice")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ad.device_open = st.get("deviceOpen").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_channels = st
                    .get("inputChannels")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|c| AudioChannelOption {
                                name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                active: c.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.output_channels = st
                    .get("outputChannels")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|c| AudioChannelOption {
                                name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                active: c.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.sample_rates = st
                    .get("sampleRates")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default();
                ad.buffer_sizes = st
                    .get("bufferSizes")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect())
                    .unwrap_or_default();
                ad.sample_rate = st.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(0.0);
                ad.buffer_size = st.get("bufferSize").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.sample_rate_hint = st
                    .get("sampleRateHint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ad.buffer_size_hint = st
                    .get("bufferSizeHint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ad.input_latency = st.get("inputLatency").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.output_latency = st.get("outputLatency").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.has_control_panel = st.get("hasControlPanel").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.can_mute_input = st.get("canMuteInput").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_muted = st.get("inputMuted").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.feedback_risk = st.get("feedbackRisk").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_permission = st
                    .get("inputPermission")
                    .and_then(|v| v.as_str())
                    .unwrap_or("granted")
                    .to_string();
                ad.midi_inputs = st
                    .get("midiInputs")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|mi| MidiInputOption {
                                identifier: mi.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                name: mi.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                enabled: mi.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.midi_outputs = st
                    .get("midiOutputs")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|mo| MidiOutputOption {
                                identifier: mo.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                name: mo.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.midi_output = st.get("midiOutput").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.show_midi_output = st.get("showMidiOutput").and_then(|v| v.as_bool()).unwrap_or(false);
            }

            true
        }
        "audioDeviceLevels" => {
            state.ext.audio_device.input_level_db = m.get("input").and_then(|v| v.as_f64()).unwrap_or(-60.0);
            state.ext.audio_device.xruns = m.get("xruns").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            true
        }
        "hostedPluginResourceLoadCompleted" => {
            if let Some(nid) = m.get("nodeId").and_then(|v| v.as_str()) {
                if state.ext.hosted_plugin_loading_node == nid {
                    state.ext.hosted_plugin_loading_node.clear();
                }

                state.ext.hosted_plugin_errors.remove(nid);
            }

            true
        }
        "hostedPluginResourceLoadFailed" => {
            let nid = m.get("nodeId").and_then(|v| v.as_str()).unwrap_or("");
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.failedToLoadPlugin"));

            if state.ext.hosted_plugin_loading_node == nid {
                state.ext.hosted_plugin_loading_node.clear();
            }

            if !nid.is_empty() {
                state.ext.hosted_plugin_errors.insert(nid.to_string(), msg.to_string());
            }

            state.set_toast(msg.to_string());
            true
        }
        "nodeResourceBrowseCancelled" => {
            let nid = m.get("nodeId").and_then(|v| v.as_str()).unwrap_or("");

            if nid.is_empty() || state.ext.hosted_plugin_loading_node == nid {
                state.ext.hosted_plugin_loading_node.clear();
            }

            true
        }
        "windowChromeState" => {
            if let Some(custom) = m.get("customCaption").and_then(|v| v.as_bool()) {
                state.ext.window_custom_caption = custom;
            }

            true
        }
        "navigateToToneSharingDeepLink" => {
            let target = m
                .get("deepLink")
                .and_then(|dl| {
                    dl.as_str().map(String::from).or_else(|| {
                        dl.get("id")
                            .or_else(|| dl.get("slug"))
                            .or_else(|| dl.get("url"))
                            .and_then(|v| v.as_str())
                            .map(String::from)
                    })
                })
                .unwrap_or_default();

            if !target.is_empty() {
                state.ext.pending_deep_link = Some(target);
            }

            true
        }
        "resourceFolderPicked" => {
            if m.get("success").and_then(|v| v.as_bool()).unwrap_or(false)
                && let Some(path) = m.get("path").and_then(|v| v.as_str())
                && !path.is_empty()
                && !state.ext.watch_folders.iter().any(|p| p == path)
            {
                state.ext.watch_folders.push(path.to_string());
                let lbl = std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path)
                    .to_string();
                state.ext.folder_roots.push(FolderRoot {
                    // Unique even after a folder is removed ("root-<count+1>" repeated one),
                    // in the web UI's form (folderRoots.ts addFolderRoot).
                    id: {
                        let stamp = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let mut n = state.ext.folder_roots.len();

                        loop {
                            let id = format!("folder-{stamp}-{n}");

                            if !state.ext.folder_roots.iter().any(|r| r.id == id) {
                                break id;
                            }

                            n += 1;
                        }
                    },
                    label: lbl,
                    path: path.to_string(),
                    exists: state.ext.folder_checks.check(path),
                });
                state.set_toast(tr_args("app.addedFolder", &[("path", &path)]));
            }

            true
        }
        "layoutLibraryLoaded" => {
            if let Some(lib_val) = m.get("layoutLibrary") {
                state.ext.layout_library = crate::layouts::parse_layout_library(lib_val);
                return Some(true);
            }

            false
        }
        "localIndexStatus" => {
            super::index_rows::apply_index_status(state, m);
            true
        }
        "localIndexResults" => {
            let rid = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
            let idx = &mut state.ext.local_index;

            if !idx.active_request_id.is_empty() && !rid.is_empty() && rid != idx.active_request_id {
                return Some(false);
            }

            idx.loading = false;
            let offset = m.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            idx.query_total = m.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            idx.has_more = m.get("hasMore").and_then(|v| v.as_bool()).unwrap_or(false);
            idx.offset = offset;

            if let Some(tc) = m.get("tagCounts").and_then(|v| v.as_array()) {
                idx.tag_counts = tc
                    .iter()
                    .filter_map(|pair| {
                        let arr = pair.as_array()?;
                        Some((arr.first()?.as_str()?.to_string(), arr.get(1)?.as_u64()? as usize))
                    })
                    .collect();
            }

            let parsed: Vec<LocalIndexEntry> = m
                .get("files")
                .and_then(|v| v.as_array())
                .map(|files| files.iter().map(super::index_rows::parse_index_file).collect())
                .unwrap_or_default();

            if offset == 0 {
                idx.items = parsed;
            } else {
                idx.items.extend(parsed);
            }

            true
        }
        "presetArchiveSessionStarted" | "presetArchiveSessionState" => {
            apply_preset_archive_session(m, state);

            if msg_type == "presetArchiveSessionStarted" && state.ext.preset_archive_session.active {
                let name = state.ext.preset_archive_session.archive_name.clone();
                state.set_toast(tr_args("app.previewingPresetArchive", &[("name", &name)]));
            }

            true
        }
        "presetArchiveSessionEnded" => {
            state.ext.preset_archive_session = PresetArchiveSessionState::default();
            state.set_toast(tr("app.exitedPresetArchiveSession").to_string());
            true
        }
        "presetArchiveSessionFailed" => {
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.archiveSessionFailed"));
            state.set_toast(msg.to_string());
            true
        }
        "presetLevelMeasured" => {
            let pl = &mut state.ext.preset_level;
            pl.loading = false;
            pl.error.clear();
            pl.request_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            pl.preset_id = m.get("presetId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            pl.scene_id = m.get("sceneId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            pl.integrated_lufs = m.get("integratedLufs").and_then(|v| v.as_f64());
            pl.peak_dbfs = m.get("peakDbfs").and_then(|v| v.as_f64());
            pl.rms_dbfs = m.get("rmsDbfs").and_then(|v| v.as_f64());
            pl.duration_seconds = m.get("durationSeconds").and_then(|v| v.as_f64()).unwrap_or(0.0);
            true
        }
        "presetLevelMeasureFailed" => {
            let pl = &mut state.ext.preset_level;
            pl.loading = false;
            pl.error = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.levelMeasurementFailed"))
                .to_string();
            true
        }
        "presetExportSaved" | "libraryExportSaved" => {
            let path = m.get("path").and_then(|v| v.as_str()).unwrap_or(tr("common.archive"));
            state.set_toast(tr_args("app.exported", &[("path", &path)]));
            true
        }
        "presetExportFailed" | "libraryExportFailed" | "presetArchivesInstallFailed" => {
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.operationFailed"));
            state.set_toast(msg.to_string());
            true
        }
        "uiSettings" | "uiSettingsChanged" => {
            let obj = m.get("settings").or_else(|| m.get("patch")).unwrap_or(m);

            if let Some(map) = obj.as_object() {
                return Some(apply_ui_settings_obj(map, state));
            }

            false
        }
        "signalPathTestResult" => {
            // SignalTestService sends the audio's length and the time it took, in seconds.
            let num = |k: &str| m.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
            let (duration, elapsed) = (num("duration"), num("elapsed"));
            let passed = m.get("passed").and_then(|v| v.as_bool()).unwrap_or(false);
            let note = m.get("message").and_then(|v| v.as_str()).unwrap_or("");
            let ratio = if elapsed > 0.0 {
                format!("{:.2}", duration / elapsed)
            } else {
                "N/A".to_string()
            };
            let timing = tr_args(
                "effects.audioSElapsedSX",
                &[
                    ("duration", &format!("{duration:.3}")),
                    ("elapsed", &format!("{elapsed:.3}")),
                    ("ratio", &ratio),
                ],
            );
            let outcome = if passed {
                tr("effects.signalPathTestPassed")
            } else {
                tr("effects.signalPathTestFailed")
            };
            state.ext.dsp_perf.signal_test_passed = passed;
            state.ext.dsp_perf.signal_test_result = if note.is_empty() {
                format!("{outcome}: {timing}")
            } else {
                format!("{outcome}: {timing} - {note}")
            };
            let msg = state.ext.dsp_perf.signal_test_result.clone();
            state.set_toast(msg);
            true
        }
        "tone3000OAuthStatus" => {
            let o = &mut state.ext.t3k_oauth;
            let status = m
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("disconnected")
                .to_string();
            let auth_url = m
                .get("authorizeUrl")
                .or_else(|| m.get("authUrl"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let should_open = !auth_url.is_empty() && auth_url != o.auth_url;
            o.status = status;

            if let Some(u) = m.get("username").and_then(|v| v.as_str()) {
                o.username = u.to_string();
            }

            o.auth_url = auth_url.clone();
            o.error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if should_open {
                state.ext.pending_open_url = Some(auth_url);
            }

            if matches!(o.status.as_str(), "connected") {
                state.ext.t3k_auth_expired = false;
                state.ext.t3k_fav_refresh_attempted = false;
            } else if o.status == "expired" {
                state.ext.t3k_auth_expired = true;
                state.ext.t3k_error.clear();
                state.ext.t3k_query_cache.clear();
                state.ext.t3k_favorites_ids.clear();
            } else if o.status == "disconnected" {
                state.ext.t3k_auth_expired = false;
                state.ext.t3k_fav_refresh_attempted = false;
                state.ext.t3k_error.clear();
                state.ext.t3k_query_cache.clear();
                state.ext.t3k_favorites_ids.clear();
            }

            true
        }
        "tone3000OAuthRefreshed" => {
            let ok = m
                .get("ok")
                .or_else(|| m.get("success"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if ok {
                state.ext.t3k_oauth.status = "connected".to_string();
                state.ext.t3k_oauth.error.clear();
                state.ext.t3k_auth_expired = false;
                state.ext.t3k_error.clear();

                if let Some(u) = m.get("username").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                    state.ext.t3k_oauth.username = u.to_string();
                }
            } else {
                state.ext.t3k_auth_expired = true;
                state.ext.t3k_fav_retry_after_refresh = false;
                state.ext.t3k_loading = false;
                state.ext.t3k_error.clear();

                if let Some(err) = m.get("error").and_then(|v| v.as_str()) {
                    state.ext.t3k_oauth.error = err.to_string();
                }
            }

            true
        }
        "tone3000AudioFilePicked" => {
            let cancelled = m.get("cancelled").and_then(|v| v.as_bool()).unwrap_or(false);

            if !cancelled && let Some(p) = m.get("path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                state.ext.t3k_audio_picked_path = Some(p.to_string());
            }

            true
        }
        "previewResourceFailed" => {
            state.ext.t3k_preview_active = false;
            state.ext.t3k_preview_loading = false;
            state.ext.t3k_preview_node_id.clear();
            state.ext.t3k_preview_name.clear();
            true
        }
        "presetArchivePreviewed" => {
            let title = m
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.communityPreset"));
            let item = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");

            if !item.is_empty() && item != state.ext.previewing_community_item_id {
                // Loaded after Stop: put back what Stop restored, unless another preview is coming.
                if let Some((_, restore)) = state.ext.preview_cancelled.take_if(|(id, _)| id == item)
                    && state.ext.previewing_community_item_id.is_empty()
                {
                    state.ext.preview_restore_now = Some(restore);
                }

                return Some(true);
            }

            let id = if item.is_empty() {
                state.ext.previewing_community_item_id.clone()
            } else {
                item.to_string()
            };
            state.ext.previewing_community_confirmed = Some((id.clone(), title.to_string()));
            state.ext.previewing_community_title = title.to_string();

            if let Some((_, scene_id)) = state.ext.preview_play_demo_pending.take_if(|(pid, _)| pid == &id) {
                state.ext.preview_play_demo_now = Some(scene_id);
            }

            let unavailable = names_in(m, "unavailable");

            if unavailable.is_empty() {
                state.set_toast(tr_args("common.previewing3", &[("title", &title)]));
            } else {
                state.set_toast(format!(
                    "{}: {}",
                    tr("tones.thePreviewPlaysWithoutSome"),
                    unavailable.join(", ")
                ));
            }

            true
        }
        "presetArchivesInstalled" => {
            let n = m
                .get("presetIds")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(1);
            let missing = names_in(m, "missingRemote");

            let left_out = names_in(m, "missingItems");

            let mut lines = Vec::new();

            if !left_out.is_empty() {
                lines.push(tr_args(
                    "toneSharing.installedWithoutThesePresets",
                    &[("count", &n), ("names", &left_out.join(", "))],
                ));
            } else if missing.is_empty() {
                lines.push(tr_args("app.installedPresetS", &[("value", &n)]));
            }

            if !missing.is_empty() {
                let summary = if n == 1 {
                    tr("toneSharing.thePresetWasImported").to_string()
                } else {
                    tr_args("common.presetsImported", &[("count", &n)])
                };
                lines.push(tr_args(
                    "presets.butTheseModelsCouldNot",
                    &[
                        ("importedSummary", &summary),
                        ("count", &missing.len()),
                        ("names", &missing.join(", ")),
                    ],
                ));
            }

            state.set_toast(lines.join("\n"));

            true
        }
        "resourceImported" => {
            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or(tr("common.resource"));

            if m.get("requestId").and_then(|v| v.as_str()) == Some("export-ir") {
                state.ext.cab_busy = None;
                state.set_toast(format!("{}: {name}", tr("effects.irSavedToYourLibrary")));
            } else {
                state.set_toast(tr_args("app.imported", &[("name", &name)]));
            }

            // A missing model back in the library: rebuild the preset's slots so they pick it up.
            let rid = m
                .get("resourceId")
                .or_else(|| m.get("id"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");

            if state.ext.missing_importing.remove(rid) {
                state.ext.missing_reload_pending = true;
            }

            if !rid.is_empty() {
                let matched = state
                    .ext
                    .pending_resource_assign
                    .as_ref()
                    .is_some_and(|p| !p.request_id.is_empty() && p.request_id == req_id);

                if matched && let Some(p) = state.ext.pending_resource_assign.take() {
                    state.ext.completed_resource_assign = Some(CompletedResourceAssign {
                        node_id: p.node_id,
                        resource_type: p.resource_type,
                        resource_id: rid.to_string(),
                        resource_index: p.resource_index,
                        for_cab_match: p.for_cab_match,
                        preset_id: p.preset_id,
                    });
                }

                // "Import all" in the model browser the blend editor opened.
                if req_id.starts_with("rp-t3k-all-")
                    && let Some(picks) = state.ext.blend_picks.as_mut()
                {
                    picks.push(rid.to_string());
                }

                if let Some(pbi) = state.ext.pending_blend_import.as_mut()
                    && pbi.expected_req_ids.remove(req_id)
                {
                    if !pbi.imported_model_ids.iter().any(|x| x == rid) {
                        pbi.imported_model_ids.push(rid.to_string());
                    }

                    if pbi.expected_req_ids.is_empty() {
                        pbi.ready = true;
                    }
                }
            }

            true
        }
        "resourceThumbnails" => false,
        "error" => {
            state.loading_preset_id.clear();
            state.ext.practice_load_failed = true;
            state.take_back_edits();
            state.engine_errors = state.engine_errors.wrapping_add(1);
            // Shown as "message: detail", as the WebView's onError does. Any error used to stop
            // the demo display too, though the engine reports the demo's own state separately
            // (previewStopped / previewComplete), so that is left to those.
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.anErrorOccurred"));
            let detail = m.get("detail").and_then(|v| v.as_str()).unwrap_or("");
            let full = if detail.is_empty() {
                msg.to_string()
            } else {
                format!("{msg}: {detail}")
            };

            if let Some(pid) = m
                .get("requestId")
                .and_then(|v| v.as_str())
                .and_then(|r| r.strip_prefix("inspect-"))
            {
                state.ext.inspected_preset_errors.insert(pid.to_string(), full.clone());
            }

            if state.ext.t3k_preview_active
                && (msg.to_ascii_lowercase().contains("preview") || detail.to_ascii_lowercase().contains("preview"))
            {
                state.ext.t3k_preview_active = false;
                state.ext.t3k_preview_loading = false;
                state.ext.t3k_preview_node_id.clear();
                state.ext.t3k_preview_name.clear();
            }

            state.set_toast(full);
            true
        }
        _ => return None,
    })
}
