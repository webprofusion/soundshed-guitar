use super::*;

impl ProtocolClient {
    // ── Preset Details, Tone Sharing Auth/Publish/Pack & Tone3000 ────────
    pub fn get_preset_by_id(&self, preset_id: &str) {
        if !preset_id.is_empty() {
            self.send(
                "getPresetById",
                json!({ "presetId": preset_id, "requestId": format!("inspect-{preset_id}") }),
            );
        }
    }

    pub fn cancel_preview_resource(&self, node_id: &str, resource_index: i32) {
        self.send(
            "cancelPreviewResource",
            json!({ "nodeId": node_id, "resourceIndex": resource_index, "restoreOriginal": true }),
        );
    }

    pub fn check_tone3000_health(&self) {
        self.http_get("t3k-health", &format!("{TONE3000_API}/health"), "{}", false);
    }

    pub(super) fn ts_headers(state: &ClientState, json_ct: bool) -> String {
        let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");
        let mut m = serde_json::Map::new();

        if !sid.is_empty() {
            m.insert("x-session-id".into(), json!(sid));
        }

        if json_ct {
            m.insert("Content-Type".into(), json!("application/json"));
        }

        Value::Object(m).to_string()
    }

    pub fn ts_auth_me(&self, state: &mut ClientState) {
        let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

        if sid.is_empty() {
            state.ext.community_user = None;
            state.ext.community_account_name.clear();
            return;
        }

        state.ext.community_auth_busy = true;
        let hdrs = Self::ts_headers(state, false);
        self.http_get("ts-auth:me", &format!("{TONE_SHARING_API}/auth/me"), &hdrs, false);
    }

    pub fn ts_auth_start(&self, state: &mut ClientState, email: &str) {
        state.ext.community_auth_busy = true;
        state.ext.community_auth_error.clear();
        let body = json!({ "email": email.trim() }).to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-auth:start",
            "POST",
            &format!("{TONE_SHARING_API}/auth/start"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn ts_auth_verify(&self, state: &mut ClientState, email: &str, code: &str) {
        state.ext.community_auth_busy = true;
        state.ext.community_auth_error.clear();
        let body = json!({ "email": email.trim(), "code": code.trim() }).to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-auth:verify",
            "POST",
            &format!("{TONE_SHARING_API}/auth/verify"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn ts_auth_logout(&self, state: &mut ClientState) {
        let hdrs = Self::ts_headers(state, false);
        self.http_request(
            "ts-auth:logout",
            "POST",
            &format!("{TONE_SHARING_API}/auth/logout"),
            &hdrs,
            &[],
            false,
        );
        self.set_app_setting(state, app_config::TONE_SHARING_SESSION_ID, Value::Null);
        state.ext.community_user = None;
        state.ext.community_account_name.clear();
        state.ext.community_consent_accepted = None;
        state.ext.community_my_packs.clear();

        if state.ext.community_request.starts_with("community:mine:") {
            state.ext.community_items.clear();
        }

        state.set_toast(tr("app.signedOutOfToneSharing").to_string());
    }

    pub fn ts_fetch_my_packs(&self, state: &ClientState) {
        if state
            .ext
            .setting_str(app_config::TONE_SHARING_SESSION_ID, "")
            .is_empty()
        {
            return;
        }

        let hdrs = Self::ts_headers(state, false);
        self.http_get(
            "ts-my-packs",
            &format!("{TONE_SHARING_API}/packs/me/list?page=1&pageSize=100"),
            &hdrs,
            false,
        );
    }

    pub fn ts_fetch_pack_detail(&self, state: &mut ClientState, item: &CommunityItem) {
        state.ext.community_pack_detail = Some(CommunityPackDetail {
            id: item.id.clone(),
            title: item.title.clone(),
            description: item.description.clone(),
            creator_name: item.creator_name.clone(),
            thumbnail_url: item.thumbnail_url.clone(),
            preset_count: item.preset_count,
            items: Vec::new(),
            loading: true,
            error: String::new(),
        });
        let hdrs = Self::ts_headers(state, false);
        self.http_get(
            &format!("ts-pack-detail:{}", item.id),
            &format!("{TONE_SHARING_API}/packs/{}", item.id),
            &hdrs,
            false,
        );
    }

    pub fn ts_delete_item(&self, state: &ClientState, item_id: &str) {
        let hdrs = Self::ts_headers(state, false);
        self.http_request(
            &format!("ts-del-item:{item_id}"),
            "DELETE",
            &format!("{TONE_SHARING_API}/items/{item_id}"),
            &hdrs,
            &[],
            false,
        );
    }

    pub fn ts_begin_publish(
        &self,
        state: &mut ClientState,
        preset_id: &str,
        title: &str,
        description: &str,
        tags: Vec<String>,
        pack_id: &str,
    ) {
        state.ext.community_publish_gen = state.ext.community_publish_gen.wrapping_add(1);
        let pub_gen = state.ext.community_publish_gen;
        state.ext.community_publish = ToneSharingPublishState {
            pack_id: pack_id.to_string(),
            preset_id: preset_id.to_string(),
            title: title.to_string(),
            description: description.to_string(),
            tags,
            step: "building".to_string(),
            error: String::new(),
            public_b64: String::new(),
            private_b64: String::new(),
            public_asset_id: String::new(),
            private_asset_id: String::new(),
            published_item_id: String::new(),
        };
        self.send(
            "buildToneSharingPresetArchives",
            json!({ "requestId": format!("ts-pub-{pub_gen}-{preset_id}"), "presetId": preset_id }),
        );
    }

    pub fn start_tone_sharing_publish_uploads(&self, state: &mut ClientState) {
        let pub_bytes = decode_base64_bytes(&state.ext.community_publish.public_b64);

        if pub_bytes.is_empty() {
            state.ext.community_publish.step = "error".to_string();
            state.ext.community_publish.error = tr("app.emptyArchiveGenerated").to_string();
            return;
        }

        let body = json!({
            "kind": "item_payload",
            "mimeType": "application/zip",
            "byteSize": pub_bytes.len(),
        })
        .to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-pub:init-pub",
            "POST",
            &format!("{TONE_SHARING_API}/uploads/init"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn advance_tone_sharing_http_flow(&self, m: &Value, state: &mut ClientState) {
        let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
        let status = m.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
        let body_text = m.get("bodyText").and_then(|v| v.as_str()).unwrap_or("");

        // Persist sessionId returned inside JSON body of /auth/verify
        if req_id == "ts-auth:verify" && (200..300).contains(&status) {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let sid = val
                    .get("data")
                    .and_then(|d| d.get("sessionId"))
                    .or_else(|| val.get("sessionId"))
                    .and_then(|s| s.as_str());

                if let Some(s) = sid.filter(|s| !s.is_empty()) {
                    self.set_app_setting(state, app_config::TONE_SHARING_SESSION_ID, json!(s));
                }
            }

            return;
        }

        // Tone3000 Tone2Vec audio-clip similarity 3-step pipeline:
        // 1) POST /uploads -> 2) PUT WAV to presigned URL -> 3) POST /embeddings -> 4) POST /models/similar
        if let Some(rest) = req_id.strip_prefix("t3k-audio-upload:") {
            let seq = rest.parse::<u64>().unwrap_or(0);

            if seq != state.ext.t3k_audio_req_seq {
                return;
            }

            if !(200..300).contains(&status) {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_pending_wav.clear();
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = if status == 429 {
                    tr("tone3000.tooManyAudioSearchesRight").to_string()
                } else {
                    tr_args("tone3000.audioUploadRequestFailed", &[("status", &status)])
                };
                return;
            }

            let val: Value = serde_json::from_str(body_text).unwrap_or(Value::Null);
            let upload_id = val.get("upload_id").and_then(|v| v.as_str()).unwrap_or("");
            let put_url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let put_method = val.get("method").and_then(|v| v.as_str()).unwrap_or("PUT");
            let safe_url = put_url.starts_with("https://")
                || put_url.starts_with("http://localhost")
                || put_url.starts_with("http://127.0.0.1");

            if upload_id.is_empty() || !safe_url {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_pending_wav.clear();
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr("tone3000.tone3000ReturnedAnInvalidUpload").to_string();
                return;
            }

            let mut hdr_map = serde_json::Map::new();

            if let Some(hobj) = val.get("headers").and_then(|v| v.as_object()) {
                for (k, v) in hobj {
                    if let Some(sv) = v.as_str() {
                        hdr_map.insert(k.clone(), json!(sv));
                    }
                }
            }

            let wav_bytes = std::mem::take(&mut state.ext.t3k_audio_pending_wav);
            self.http_request(
                &format!("t3k-audio-put:{seq}:{upload_id}"),
                put_method,
                put_url,
                &Value::Object(hdr_map).to_string(),
                &wav_bytes,
                false,
            );
            return;
        }

        if let Some(rest) = req_id.strip_prefix("t3k-audio-put:") {
            let Some((seq_s, upload_id)) = rest.split_once(':') else {
                return;
            };

            if seq_s.parse::<u64>().unwrap_or(0) != state.ext.t3k_audio_req_seq {
                return;
            }

            if !(200..300).contains(&status) {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr_args("tone3000.audioUploadFailedPleaseTry", &[("status", &status)]);
                return;
            }

            let body = json!({ "upload_id": upload_id }).to_string();
            let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/embeddings");
            self.http_request(
                &format!("t3k-audio-embed:{seq_s}"),
                "POST",
                &url,
                &hdrs,
                body.as_bytes(),
                false,
            );
            return;
        }

        if let Some(rest) = req_id.strip_prefix("t3k-audio-embed:") {
            let seq = rest.parse::<u64>().unwrap_or(0);

            if seq != state.ext.t3k_audio_req_seq {
                return;
            }

            if !(200..300).contains(&status) {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr_args("common.similarModelSearchFailed", &[("status", &status)]);
                return;
            }

            let val: Value = serde_json::from_str(body_text).unwrap_or(Value::Null);
            let embedding = val
                .get("embedding")
                .or_else(|| val.get("data").and_then(|d| d.get("embedding")))
                .cloned();

            let Some(emb) = embedding.filter(|v| v.is_array()) else {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr("app.anErrorOccurred").to_string();
                return;
            };

            let mut payload = json!({ "embedding": emb, "limit": 20 });
            let gear = state.ext.t3k_audio_gear.as_str();

            if gear != "all" && !gear.is_empty() {
                payload["gear"] = json!([t3k_gear_param(gear)]);
            }

            if state.ext.t3k_audio_verified_only {
                payload["verified_only"] = json!(true);
            }

            let body = payload.to_string();
            let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/models/similar");
            self.http_request(
                &format!("t3k-similar-model:{seq}:clip"),
                "POST",
                &url,
                &hdrs,
                body.as_bytes(),
                false,
            );
            return;
        }

        if !req_id.starts_with("ts-pub:") {
            return;
        }

        if !(200..300).contains(&status) {
            let api_err = serde_json::from_str::<Value>(body_text)
                .ok()
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|s| s.as_str())
                        .map(String::from)
                })
                .unwrap_or_else(|| tr_args("app.publishFailedAtHttp", &[("reqId", &req_id), ("status", &status)]));

            if req_id.starts_with("ts-pub:pack-") {
                // The preset is published; only adding it to the pack failed.
                state.set_toast(tr_args(
                    "toneSharing.thePackUpdateFailed",
                    &[
                        ("outcome", &tr("toneSharing.presetPublished")),
                        ("message", &api_err),
                        ("shareNote", &""),
                    ],
                ));
                return;
            }

            state.ext.community_publish.step = "error".to_string();
            state.ext.community_publish.error = api_err;
            return;
        }

        let val: Value = serde_json::from_str(body_text).unwrap_or(Value::Null);
        let d = val.get("data").unwrap_or(&val);

        match req_id {
            "ts-pub:init-pub" => {
                if let Some(uid) = d.get("uploadId").and_then(|x| x.as_str()) {
                    let bytes = decode_base64_bytes(&state.ext.community_publish.public_b64);
                    let mut hm = serde_json::Map::new();
                    let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

                    if !sid.is_empty() {
                        hm.insert("x-session-id".into(), json!(sid));
                    }

                    hm.insert("Content-Type".into(), json!("application/zip"));
                    self.http_request(
                        &format!("ts-pub:put-pub:{uid}"),
                        "PUT",
                        &format!("{TONE_SHARING_API}/uploads/{uid}"),
                        &Value::Object(hm).to_string(),
                        &bytes,
                        false,
                    );
                } else {
                    state.ext.community_publish.step = "error".to_string();
                    state.ext.community_publish.error = tr("app.anErrorOccurred").to_string();
                }
            }
            _ if req_id.starts_with("ts-pub:put-pub:") => {
                let uid = req_id.trim_start_matches("ts-pub:put-pub:");
                let body = json!({ "uploadId": uid }).to_string();
                let hdrs = Self::ts_headers(state, true);
                self.http_request(
                    "ts-pub:done-pub",
                    "POST",
                    &format!("{TONE_SHARING_API}/uploads/complete"),
                    &hdrs,
                    body.as_bytes(),
                    false,
                );
            }
            "ts-pub:done-pub" => {
                let aid = d.get("assetId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                state.ext.community_publish.public_asset_id = aid.clone();
                let priv_bytes = decode_base64_bytes(&state.ext.community_publish.private_b64);

                if priv_bytes.is_empty() {
                    state.ext.community_publish.private_asset_id = aid;
                    self.ts_submit_publish_item(state);
                } else {
                    let body =
                        json!({ "kind": "item_payload", "mimeType": "application/zip", "byteSize": priv_bytes.len() })
                            .to_string();
                    let hdrs = Self::ts_headers(state, true);
                    self.http_request(
                        "ts-pub:init-priv",
                        "POST",
                        &format!("{TONE_SHARING_API}/uploads/init"),
                        &hdrs,
                        body.as_bytes(),
                        false,
                    );
                }
            }
            "ts-pub:init-priv" => {
                if let Some(uid) = d.get("uploadId").and_then(|x| x.as_str()) {
                    let bytes = decode_base64_bytes(&state.ext.community_publish.private_b64);
                    let mut hm = serde_json::Map::new();
                    let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

                    if !sid.is_empty() {
                        hm.insert("x-session-id".into(), json!(sid));
                    }

                    hm.insert("Content-Type".into(), json!("application/zip"));
                    self.http_request(
                        &format!("ts-pub:put-priv:{uid}"),
                        "PUT",
                        &format!("{TONE_SHARING_API}/uploads/{uid}"),
                        &Value::Object(hm).to_string(),
                        &bytes,
                        false,
                    );
                } else {
                    state.ext.community_publish.step = "error".to_string();
                    state.ext.community_publish.error = tr("app.anErrorOccurred").to_string();
                }
            }
            _ if req_id.starts_with("ts-pub:put-priv:") => {
                let uid = req_id.trim_start_matches("ts-pub:put-priv:");
                let body = json!({ "uploadId": uid }).to_string();
                let hdrs = Self::ts_headers(state, true);
                self.http_request(
                    "ts-pub:done-priv",
                    "POST",
                    &format!("{TONE_SHARING_API}/uploads/complete"),
                    &hdrs,
                    body.as_bytes(),
                    false,
                );
            }
            "ts-pub:done-priv" => {
                state.ext.community_publish.private_asset_id =
                    d.get("assetId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                self.ts_submit_publish_item(state);
            }
            "ts-pub:create" => {
                if let Some(item_id) = d.get("item").and_then(|i| i.get("id")).and_then(|x| x.as_str()) {
                    state.ext.community_publish.published_item_id = item_id.to_string();
                    state.ext.community_publish.step = "publishing".to_string();
                    let hdrs = Self::ts_headers(state, true);
                    self.http_request(
                        "ts-pub:publish",
                        "POST",
                        &format!("{TONE_SHARING_API}/items/{item_id}/publish"),
                        &hdrs,
                        b"{}",
                        false,
                    );
                } else {
                    state.ext.community_publish.step = "error".to_string();
                    state.ext.community_publish.error = tr("app.anErrorOccurred").to_string();
                }
            }
            "ts-pub:publish" => {
                state.ext.community_publish.step = "done".to_string();
                state.ext.community_publish.error.clear();
                let pack_id = state.ext.community_publish.pack_id.clone();

                if pack_id.is_empty() {
                    state.set_toast(tr_args(
                        "app.publishedToToneSharing",
                        &[("title", &state.ext.community_publish.title)],
                    ));
                } else {
                    // Into the pack chosen in the dialog: its items as they are, plus this one, as the
                    // web UI's addItemToExistingPack.
                    let hdrs = Self::ts_headers(state, false);
                    self.http_get(
                        &format!("ts-pub:pack-get:{pack_id}"),
                        &format!("{TONE_SHARING_API}/packs/{pack_id}"),
                        &hdrs,
                        false,
                    );
                }
            }
            _ if req_id.starts_with("ts-pub:pack-get:") => {
                let pack_id = req_id.trim_start_matches("ts-pub:pack-get:");
                let mut ids: Vec<String> = d
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|it| {
                                it.get("itemId")
                                    .or_else(|| it.get("id"))
                                    .and_then(|x| x.as_str())
                                    .map(String::from)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let item_id = state.ext.community_publish.published_item_id.clone();

                if !ids.contains(&item_id) {
                    ids.push(item_id);
                }

                let hdrs = Self::ts_headers(state, true);
                let body = json!({ "itemIds": ids }).to_string();
                self.http_request(
                    &format!("ts-pub:pack-add:{pack_id}"),
                    "POST",
                    &format!("{TONE_SHARING_API}/packs/{pack_id}/items"),
                    &hdrs,
                    body.as_bytes(),
                    false,
                );
            }
            _ if req_id.starts_with("ts-pub:pack-add:") => {
                state.set_toast(tr_args(
                    "toneSharing.addedToThePack",
                    &[("outcome", &tr("toneSharing.presetPublished")), ("shareNote", &"")],
                ));
            }
            _ => {}
        }
    }

    pub(super) fn ts_submit_publish_item(&self, state: &mut ClientState) {
        let p = &state.ext.community_publish;
        let body = json!({
            "type": "preset",
            "title": p.title,
            "description": p.description,
            "tags": p.tags,
            "payloadAssetId": p.public_asset_id,
            "privatePayloadAssetId": p.private_asset_id,
            "sourcePresetId": p.preset_id,
        })
        .to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-pub:create",
            "POST",
            &format!("{TONE_SHARING_API}/items"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }
}
