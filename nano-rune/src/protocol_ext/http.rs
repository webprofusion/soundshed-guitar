use super::*;

pub(super) fn handle_http_response(m: &Value, state: &mut ClientState) -> bool {
    let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
    let status = m.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
    let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("");
    let body_text = m.get("bodyText").and_then(|v| v.as_str()).unwrap_or("");

    if let Some(url) = req_id.strip_prefix("img:") {
        if (200..300).contains(&status) {
            let b64 = m.get("bodyBase64").and_then(|v| v.as_str()).unwrap_or("");
            let bytes = decode_base64_bytes(b64);

            if !bytes.is_empty() {
                state.ext.incoming_remote_images.push((url.to_string(), Some(bytes)));
            } else {
                state.ext.incoming_remote_images.push((url.to_string(), None));
            }
        } else {
            state.ext.incoming_remote_images.push((url.to_string(), None));
        }

        return true;
    }

    if req_id.starts_with("community:") {
        if req_id != state.ext.community_request {
            return true;
        }

        state.ext.community_loading = false;

        if !(200..300).contains(&status) {
            state.ext.community_error = if !err.is_empty() {
                err.to_string()
            } else if status == 0 {
                tr("tones.checkYourInternetConnectionOr").to_string()
            } else {
                tr_args("common.http", &[("status", &status)])
            };
            return true;
        }

        state.ext.community_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let data = val.get("data").unwrap_or(&val);
            let arr = data
                .get("items")
                .or_else(|| data.get("packs"))
                .or_else(|| val.get("items"))
                .or_else(|| val.get("packs"))
                .and_then(|v| v.as_array())
                .or_else(|| data.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                let default_kind = if req_id.contains("packs") { "pack" } else { "preset" };
                let parsed: Vec<CommunityItem> = items
                    .iter()
                    .filter_map(|it| parse_community_item(it, default_kind))
                    .collect();
                let fetched_count = parsed.len();

                if state.ext.community_page > 1 {
                    for it in parsed {
                        if !state.ext.community_items.iter().any(|existing| existing.id == it.id) {
                            state.ext.community_items.push(it);
                        }
                    }
                } else {
                    state.ext.community_items = parsed;
                }

                state.ext.community_has_more = fetched_count >= 36;
            }
        } else {
            state.ext.community_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if req_id == "ts-latest-packs" {
        if (200..300).contains(&status)
            && let Ok(val) = serde_json::from_str::<Value>(body_text)
        {
            let data = val.get("data").unwrap_or(&val);
            let arr = data
                .get("packs")
                .or_else(|| data.get("items"))
                .or_else(|| val.get("packs"))
                .and_then(|v| v.as_array())
                .or_else(|| data.as_array());

            if let Some(packs) = arr {
                state.ext.community_latest_packs =
                    packs.iter().filter_map(|it| parse_community_item(it, "pack")).collect();
            }
        }

        return true;
    }

    if req_id == "ts-my-packs" {
        if (200..300).contains(&status)
            && let Ok(val) = serde_json::from_str::<Value>(body_text)
        {
            let data = val.get("data").unwrap_or(&val);
            let arr = data
                .get("packs")
                .or_else(|| data.get("items"))
                .or_else(|| val.get("packs"))
                .and_then(|v| v.as_array())
                .or_else(|| data.as_array());

            if let Some(packs) = arr {
                state.ext.community_my_packs = packs
                    .iter()
                    .filter_map(|p| {
                        let id = p.get("id").and_then(|x| x.as_str())?.to_string();
                        let title = p
                            .get("title")
                            .or_else(|| p.get("name"))
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.untitled"))
                            .to_string();
                        Some((id, title))
                    })
                    .collect();
            }
        }

        return true;
    }

    if let Some(handled) = http_t3k::handle_t3k_http_response(req_id, status, err, body_text, state) {
        return handled;
    }

    if req_id.starts_with("backing:") {
        state.ext.backing_loading = false;

        if !(200..300).contains(&status) {
            let api_err = serde_json::from_str::<Value>(body_text).ok().and_then(|v| {
                v.get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|s| s.as_str())
                    .map(String::from)
            });
            state.ext.backing_error = api_err.unwrap_or_else(|| {
                if !err.is_empty() {
                    err.to_string()
                } else {
                    tr_args("common.http", &[("status", &status)])
                }
            });
            return true;
        }

        state.ext.backing_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            if let Some(items) = val.get("items").and_then(|v| v.as_array()) {
                state.ext.backing_tracks = items
                    .iter()
                    .filter_map(|it| {
                        let vid = it
                            .get("id")
                            .and_then(|i| i.get("videoId").or(Some(i)))
                            .and_then(|x| x.as_str())?
                            .to_string();
                        let snip = it.get("snippet");
                        let raw_title = snip
                            .and_then(|s| s.get("title"))
                            .or_else(|| it.get("title"))
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.backingTrack"));
                        let raw_chan = snip
                            .and_then(|s| s.get("channelTitle"))
                            .or_else(|| it.get("channel"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("");
                        let thumbs = snip.and_then(|s| s.get("thumbnails"));
                        let thumb = thumbs
                            .and_then(|t| t.get("high").or_else(|| t.get("medium")).or_else(|| t.get("default")))
                            .and_then(|m| m.get("url"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        Some(BackingTrackVideo {
                            video_id: vid,
                            title: decode_html_entities(raw_title),
                            channel: decode_html_entities(raw_chan),
                            thumbnail_url: thumb,
                        })
                    })
                    .collect();
                let query = req_id.strip_prefix("backing:search:").unwrap_or("");
                let cached_items: Vec<Value> = state
                    .ext
                    .backing_tracks
                    .iter()
                    .map(|v| {
                        json!({
                            "videoId": v.video_id,
                            "title": v.title,
                            "channel": v.channel,
                            "thumbnailUrl": v.thumbnail_url,
                        })
                    })
                    .collect();
                state.ext.backing_search_cache_pending = Some(json!({
                    "query": query,
                    "items": cached_items,
                }));
            }
        } else {
            state.ext.backing_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if req_id == "ts-auth:me" {
        state.ext.community_auth_busy = false;

        if (200..300).contains(&status) {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let user_v = val.get("data").and_then(|d| d.get("user")).or_else(|| val.get("user"));

                if let Some(u) = user_v.and_then(|v| v.as_object()) {
                    let user = parse_tone_sharing_user(u);
                    state.ext.community_account_name = user.display_name.clone();
                    state.ext.community_user = Some(user);
                } else {
                    state.ext.community_user = None;
                    state.ext.community_account_name.clear();
                }
            }
        } else if status == 401 || status == 403 {
            let had_session = state.ext.community_user.is_some()
                || !state
                    .ext
                    .setting_str(crate::app_config::TONE_SHARING_SESSION_ID, "")
                    .is_empty();
            state.ext.community_user = None;
            state.ext.community_account_name.clear();
            state.ext.community_consent_accepted = None;
            state.ext.community_my_packs.clear();
            state.ext.community_session_expired = true;

            if had_session {
                state.set_toast(tr("toneSharing.sessionExpiredSignInAgain").to_string());
            }
        }

        return true;
    }

    if req_id == "ts-auth:start" {
        state.ext.community_auth_busy = false;

        if (200..300).contains(&status) {
            state.ext.community_auth_step = "code".to_string();
            state.ext.community_auth_error.clear();
            state.set_toast(tr("app.verificationCodeSentToYour").to_string());
        } else {
            state.ext.community_auth_error = extract_api_error(body_text, err, status);
        }

        return true;
    }

    if req_id == "ts-auth:verify" {
        state.ext.community_auth_busy = false;

        if (200..300).contains(&status) {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let d = val.get("data").unwrap_or(&val);

                if let Some(u) = d.get("user").and_then(|v| v.as_object()) {
                    let user = parse_tone_sharing_user(u);
                    state.ext.community_account_name = user.display_name.clone();
                    state.ext.community_user = Some(user);
                }
            }

            state.ext.community_auth_step = "done".to_string();
            state.ext.community_auth_error.clear();
            state.ext.community_auth_just_verified = true;
            state.set_toast(tr("app.signedInToToneSharing").to_string());
        } else {
            state.ext.community_auth_error = extract_api_error(body_text, err, status);
        }

        return true;
    }

    if let Some(pack_id) = req_id.strip_prefix("ts-pack-detail:") {
        if let Some(pd) = &mut state.ext.community_pack_detail
            && pd.id == pack_id
        {
            pd.loading = false;

            if (200..300).contains(&status) {
                pd.error.clear();

                if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                    let d = val.get("data").unwrap_or(&val);

                    if let Some(pack) = d.get("pack").and_then(|v| v.as_object()) {
                        if let Some(t) = pack.get("title").and_then(|x| x.as_str()) {
                            pd.title = t.to_string();
                        }

                        if let Some(desc) = pack.get("description").and_then(|x| x.as_str()) {
                            pd.description = desc.to_string();
                        }

                        if let Some(cr) = pack
                            .get("creatorDisplayName")
                            .or_else(|| pack.get("creatorName"))
                            .and_then(|x| x.as_str())
                        {
                            pd.creator_name = cr.to_string();
                        }
                    }

                    if let Some(items) = d.get("items").and_then(|v| v.as_array()) {
                        pd.items = items
                            .iter()
                            .filter_map(|it| {
                                let iid = it
                                    .get("itemId")
                                    .or_else(|| it.get("id"))
                                    .and_then(|x| x.as_str())?
                                    .to_string();
                                Some(CommunityPackItem {
                                    item_id: iid,
                                    title: it
                                        .get("title")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or(tr("common.preset"))
                                        .to_string(),
                                    kind: it.get("type").and_then(|x| x.as_str()).unwrap_or("preset").to_string(),
                                    sort_order: it.get("sortOrder").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                    description: it
                                        .get("description")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    tags: it
                                        .get("tags")
                                        .and_then(|x| x.as_array())
                                        .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                                        .unwrap_or_default(),
                                })
                            })
                            .collect();
                        pd.items.sort_by_key(|x| x.sort_order);
                    }
                } else {
                    pd.error = tr("app.anErrorOccurred").to_string();
                }
            } else {
                pd.error = if !err.is_empty() {
                    err.to_string()
                } else {
                    tr_args("common.http", &[("status", &status)])
                };
            }
        }

        return true;
    }

    if req_id.starts_with("ts-del-item:") {
        if (200..300).contains(&status) {
            if let Some(id) = req_id.strip_prefix("ts-del-item:") {
                state.ext.community_items.retain(|i| i.id != id);
            }

            state.set_toast(tr("app.deletedSharedPreset").to_string());
        } else {
            state.set_toast(tr_args("app.deleteFailedHttp", &[("status", &status)]));
        }

        return true;
    }

    false
}

// ── Extended Outgoing Commands on ProtocolClient ───────────────────────────────
