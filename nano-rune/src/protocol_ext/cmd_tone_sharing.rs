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

    /// `restore` puts back what the slot held before.
    pub fn cancel_preview_resource(&self, node_id: &str, resource_index: i32, restore: bool) {
        self.send(
            "cancelPreviewResource",
            json!({ "nodeId": node_id, "resourceIndex": resource_index, "restoreOriginal": restore }),
        );
    }

    pub fn check_tone3000_health(&self, state: &ClientState) {
        let url = format!("{}/health", tone3000_api(&state.ext));
        self.http_get("t3k-health", &url, "{}", false);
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

    pub fn ts_delete_item(&self, state: &ClientState, is_pack: bool, item_id: &str) {
        let list = if is_pack { "packs" } else { "items" };
        let hdrs = Self::ts_headers(state, false);
        self.http_request(
            &format!("ts-del-item:{item_id}"),
            "DELETE",
            &format!("{TONE_SHARING_API}/{list}/{item_id}"),
            &hdrs,
            &[],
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
        }
    }
}
