use super::*;

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        "toneSharingResult" => {
            let action = m.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let ok = m.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);

            if ok {
                match action {
                    "fetchItemDetail" => {
                        let resp_item_id = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");
                        let matches_open = state
                            .ext
                            .community_item_detail
                            .as_ref()
                            .is_some_and(|c| resp_item_id.is_empty() || c.id == resp_item_id);

                        if matches_open {
                            let data = m.get("data").unwrap_or(m);
                            // Enrich the open community item with full API metadata (bio, counts, moderation note, etc.).
                            let item_obj = data
                                .get("item")
                                .filter(|v| v.is_object())
                                .or_else(|| data.get("data").and_then(|d| d.get("item")).filter(|v| v.is_object()))
                                .or_else(|| data.is_object().then_some(data));

                            if let (Some(dst), Some(src)) = (state.ext.community_item_detail.as_mut(), item_obj) {
                                if let Some(s) = src
                                    .get("title")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.title = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("description")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.description = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("creatorDisplayName")
                                    .or_else(|| src.get("creatorName"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_name = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("creatorProfileHandle")
                                    .or_else(|| src.get("creatorHandle"))
                                    .or_else(|| src.get("profileHandle"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_handle = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("creatorAvatarUrl")
                                    .or_else(|| src.get("avatarUrl"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_avatar_url = resolve_tone_sharing_url(s);
                                }

                                if let Some(s) = src
                                    .get("creatorBio")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_bio = s.to_string();
                                }

                                if let Some(n) = src
                                    .get("downloadCount")
                                    .or_else(|| src.get("downloadsCount"))
                                    .or_else(|| src.get("downloads"))
                                    .and_then(|v| v.as_i64())
                                {
                                    dst.downloads = n;
                                }

                                if let Some(n) = src
                                    .get("favoriteCount")
                                    .or_else(|| src.get("favoritesCount"))
                                    .and_then(|v| v.as_i64())
                                {
                                    dst.favorites = n;
                                }

                                if let Some(r) = src
                                    .get("averageRating")
                                    .or_else(|| src.get("rating"))
                                    .and_then(|v| v.as_f64())
                                {
                                    dst.rating = r;
                                }

                                if let Some(n) = src.get("ratingCount").and_then(|v| v.as_i64()) {
                                    dst.rating_count = n;
                                }

                                if let Some(s) = src
                                    .get("moderationStatus")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.moderation_status = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("moderationNote")
                                    .and_then(|n| n.get("notes"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.moderation_note = s.to_string();
                                }

                                if let Some(f) = src.get("featured").and_then(|v| v.as_bool()) {
                                    dst.featured = f;
                                }

                                if let Some(arr) = src.get("tags").and_then(|v| v.as_array()) {
                                    let tags: Vec<String> =
                                        arr.iter().filter_map(|t| t.as_str().map(String::from)).collect();

                                    if !tags.is_empty() {
                                        dst.tags = tags;
                                    }
                                }
                            }

                            let detail = &mut state.ext.community_item_detail_data;
                            detail.loading = false;
                            detail.error.clear();
                            detail.resource_names.clear();
                            detail.blend_names.clear();
                            detail.bundled_resource_ids.clear();
                            detail.remote_resource_names.clear();

                            let root = data
                                .get("parsedPreset")
                                .filter(|v| v.is_object())
                                .or_else(|| m.get("preset").filter(|v| v.is_object()));

                            if let Some(root) = root {
                                if let Some(arr) = root.get("resources").and_then(|v| v.as_array()) {
                                    for entry in arr {
                                        if let Some(id) =
                                            entry.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
                                        {
                                            detail.bundled_resource_ids.insert(id.to_string());
                                            let label = entry
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty())
                                                .or_else(|| {
                                                    entry
                                                        .get("source")
                                                        .and_then(|s| s.get("name"))
                                                        .and_then(|v| v.as_str())
                                                        .map(str::trim)
                                                        .filter(|s| !s.is_empty())
                                                })
                                                .or_else(|| {
                                                    entry
                                                        .get("fileName")
                                                        .and_then(|v| v.as_str())
                                                        .map(str::trim)
                                                        .filter(|s| !s.is_empty())
                                                });

                                            if let Some(lbl) = label {
                                                detail.resource_names.insert(id.to_string(), lbl.to_string());
                                            }
                                        }
                                    }
                                }

                                if let Some(arr) = root.get("remoteResources").and_then(|v| v.as_array()) {
                                    for entry in arr {
                                        if let Some(id) =
                                            entry.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
                                        {
                                            let label = entry
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty())
                                                .or_else(|| {
                                                    entry
                                                        .get("title")
                                                        .and_then(|v| v.as_str())
                                                        .map(str::trim)
                                                        .filter(|s| !s.is_empty())
                                                });

                                            if let Some(lbl) = label {
                                                detail.remote_resource_names.insert(id.to_string(), lbl.to_string());
                                                detail
                                                    .resource_names
                                                    .entry(id.to_string())
                                                    .or_insert_with(|| lbl.to_string());
                                            }
                                        }
                                    }
                                }

                                if let Some(arr) = root.get("blends").and_then(|v| v.as_array()) {
                                    for entry in arr {
                                        if let (Some(id), Some(name)) = (
                                            entry.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()),
                                            entry
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty()),
                                        ) {
                                            detail.blend_names.insert(id.to_string(), name.to_string());
                                        }
                                    }
                                }

                                let preset_obj = root
                                    .get("preset")
                                    .filter(|v| v.is_object())
                                    .or_else(|| {
                                        root.get("presets")
                                            .and_then(|v| v.as_array())
                                            .and_then(|a| a.first())
                                            .filter(|v| v.is_object())
                                    })
                                    .unwrap_or(root);
                                detail.preset = Some(crate::protocol::parse_preset(preset_obj));
                            } else {
                                detail.preset = None;
                                detail.error = tr("presets.signalChainDataUnavailable").to_string();
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                if action == "fetchItemDetail" {
                    let resp_item_id = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");

                    if state
                        .ext
                        .community_item_detail
                        .as_ref()
                        .is_some_and(|c| resp_item_id.is_empty() || c.id == resp_item_id)
                    {
                        state.ext.community_item_detail_data.loading = false;
                        let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("");
                        state.ext.community_item_detail_data.error = if err.is_empty() {
                            tr("presets.couldNotLoadSignalChain2").to_string()
                        } else {
                            tr_args("presets.couldNotLoadSignalChain", &[("message", &err)])
                        };
                    }
                }
            }

            if let Some(err) = m.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                state.set_toast(err);
            }

            true
        }
        "tone3000Result" => {
            if let Some(err) = m.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                state.set_toast(err);
            }

            true
        }
        "jamBackingResult" => {
            if let Some(err) = m.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                state.set_toast(err);
            }

            true
        }
        "debugSnapshotWritten" => {
            // An agent's or another window's snapshot is not this user's news.
            if m.get("source").and_then(|v| v.as_str()) == Some("footer-button") {
                let path = m
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("logs/debug-state.json");
                state.set_toast(format!("{} — {path}", tr("app.debugStateCaptured")));
            }

            true
        }
        "layoutExportSaved" | "blendExportSaved" => {
            let p = m.get("path").and_then(|v| v.as_str()).unwrap_or(tr("common.saved"));
            state.set_toast(tr_args("app.saved", &[("value", &p)]));
            true
        }
        "installedPresetArchiveDeleted" => {
            if let Some(id) = m.get("packId").or_else(|| m.get("id")).and_then(|v| v.as_str()) {
                state.ext.community_items.retain(|c| c.id != id);
            }

            state.set_toast(tr("app.uninstalledCommunityPresetPack"));
            true
        }
        _ => return None,
    })
}
