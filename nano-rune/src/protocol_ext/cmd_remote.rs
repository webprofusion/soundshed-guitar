use super::*;

impl ProtocolClient {
    // ── Setlists, Settings, Input Levelling, MIDI ────────────────────────
    pub fn set_app_setting(&self, state: &mut ClientState, key: &str, value: Value) {
        if value.is_null() {
            state.ext.app_settings.remove(key);
        } else {
            state.ext.app_settings.insert(key.to_string(), value.clone());
        }

        self.send("setSetting", json!({ "key": key, "value": value }));
    }

    pub fn set_input_mode(&self, mode: &str) {
        self.send("setInputMode", json!({ "mode": mode }));
    }

    pub fn fetch_tone3000_discover(&self, state: &mut ClientState, force: bool) {
        let fresh = !force
            && !state.ext.t3k_discover_tones.is_empty()
            && state
                .ext
                .t3k_discover_fetched_at
                .is_some_and(|t| t.elapsed().as_secs() < 3600);

        if fresh {
            return;
        }

        state.ext.t3k_discover_loading = true;
        state.ext.t3k_discover_error.clear();
        state.ext.t3k_creators_failed = false;
        let api = tone3000_api(&state.ext);
        let trending_url = format!("{api}/tones/trending");
        let creators_url = format!("{api}/users?sort=downloads&page=1&page_size=10");
        self.http_get("t3k-discover:trending", &trending_url, "{}", false);
        self.http_get("t3k-discover:creators", &creators_url, "{}", false);
    }

    pub fn fetch_tone3000(&self, state: &mut ClientState, mode: &str, query: &str, sort: &str, category: &str) {
        self.fetch_tone3000_with_creator(state, mode, query, sort, category, "");
    }

    pub fn fetch_tone3000_with_creator(
        &self,
        state: &mut ClientState,
        mode: &str,
        query: &str,
        sort: &str,
        category: &str,
        creator: &str,
    ) {
        let page = state.ext.t3k_page.max(1);
        let arch = state.ext.t3k_arch.clone();
        let creator_clean = creator.trim().trim_start_matches('@');
        let cache_key = format!("t3k:{mode}:{query}:{sort}:{category}:{arch}:{creator_clean}:{page}");
        state.ext.t3k_request = cache_key.clone();

        // 1-hour client cache per tone3000-and-shared-sync.md
        if let Some((ts, cached, tp)) = state.ext.t3k_query_cache.get(&cache_key)
            && ts.elapsed().as_secs() < 3600
        {
            state.ext.t3k_tones = cached.clone();
            state.ext.t3k_total_pages = *tp;
            state.ext.t3k_loading = false;
            state.ext.t3k_error.clear();
            return;
        }

        state.ext.t3k_loading = true;
        state.ext.t3k_error.clear();

        if mode == "favorites" {
            let token = state.ext.setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "");

            if token.is_empty() || state.ext.t3k_auth_expired {
                state.ext.t3k_loading = false;
                state.ext.t3k_error.clear();
                state.ext.t3k_tones.clear();
                return;
            }

            let url = format!("{TONE3000_OFFICIAL_API}/tones/favorited?page={page}&page_size=25");
            let hdrs = json!({ "Authorization": format!("Bearer {token}") }).to_string();
            self.http_get(&cache_key, &url, &hdrs, false);
            return;
        }

        // Searches take "full-rig" for what tones and the audio search call "amp-cab".
        let api_gear = match category {
            "full-rig" => category,
            _ => t3k_gear_param(category),
        };

        let api = tone3000_api(&state.ext);
        let url = if mode == "discover"
            && query.trim().is_empty()
            && arch.is_empty()
            && creator_clean.is_empty()
            && page == 1
        {
            if !api_gear.is_empty() && api_gear != "all" {
                format!("{api}/tones/trending?gear={}", url_encode(api_gear))
            } else {
                format!("{api}/tones/trending")
            }
        } else {
            let api_sort = match sort {
                "popular" => "downloads-all-time",
                "downloads-weekly" | "name-az" => "trending",
                "relevance" => "best-match",
                s => s,
            };

            let mut u = format!("{api}/tones/search?page={page}&page_size=25&sort={api_sort}");

            if !query.trim().is_empty() {
                u.push_str(&format!("&query={}", url_encode(query.trim())));
            }

            if !creator_clean.is_empty() {
                u.push_str(&format!("&creators={}", url_encode(creator_clean)));
            } else if !api_gear.is_empty() && api_gear != "all" {
                u.push_str(&format!("&gear={}", url_encode(api_gear)));
            }

            if !arch.is_empty() {
                u.push_str(&format!("&architecture={}", url_encode(&arch)));
            }

            u
        };
        self.http_get(&cache_key, &url, "{}", false);
    }

    pub(super) fn t3k_hybrid_post_target(state: &ClientState, suffix: &str) -> (String, String) {
        let token = state.ext.setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "");

        if !token.is_empty() {
            (
                format!("{TONE3000_OFFICIAL_API}{suffix}"),
                json!({ "Content-Type": "application/json", "Authorization": format!("Bearer {token}") }).to_string(),
            )
        } else {
            (
                format!("{}{suffix}", tone3000_api(&state.ext)),
                json!({ "Content-Type": "application/json" }).to_string(),
            )
        }
    }

    pub fn fetch_tone3000_similar_model(&self, state: &mut ClientState, tone: &Tone3000Tone, model: &Tone3000Model) {
        state.ext.t3k_audio_req_seq = state.ext.t3k_audio_req_seq.wrapping_add(1);
        let seq = state.ext.t3k_audio_req_seq;
        state.ext.t3k_audio_pending_wav.clear();
        state.ext.t3k_audio_loading = true;
        state.ext.t3k_audio_error.clear();
        state.ext.t3k_audio_results.clear();
        state.ext.t3k_audio_seed_model = Some((tone.clone(), model.clone()));
        state.ext.t3k_audio_source_label = format!("{} — {}", tone.title, model.name);
        state.ext.t3k_audio_status = tr("app.searchingTone2vecForSimilarA2").to_string();

        let mut payload = json!({
            "model_id": model.id.parse::<i64>().map(Value::from).unwrap_or_else(|_| Value::String(model.id.clone())),
            "limit": 20,
        });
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
            &format!("t3k-similar-model:{seq}:{}", model.id),
            "POST",
            &url,
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    /// Slices a local WAV file to `[start_sec, end_sec]` (max 15 s) and kicks off Tone3000's
    /// Tone2Vec audio similarity pipeline (`/uploads` -> `PUT` -> `/embeddings` -> `/models/similar`).
    pub fn fetch_tone3000_similar_audio_clip(&self, state: &mut ClientState, path: &str, start_sec: f64, end_sec: f64) {
        let trimmed_path = path.trim();

        let meta = match std::fs::metadata(trimmed_path) {
            Ok(m) => m,
            Err(_) => {
                state.ext.t3k_audio_error = tr("tone3000.audioFileNotFoundEnter").to_string();
                return;
            }
        };

        if meta.len() > 64 * 1024 * 1024 {
            state.ext.t3k_audio_error = tr("tones.audioSnippetIsEmpty").to_string();
            return;
        }

        let raw = match std::fs::read(trimmed_path) {
            Ok(b) => b,
            Err(_) => {
                state.ext.t3k_audio_error = tr("tone3000.audioFileNotFoundEnter").to_string();
                return;
            }
        };

        let wav_bytes = match trim_wav_snippet(&raw, start_sec, end_sec) {
            Ok(b) => b,
            Err(msg) => {
                state.ext.t3k_audio_error = msg;
                return;
            }
        };

        let file_name = std::path::Path::new(trimmed_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("snippet");
        let clean_stem: String = file_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect();
        let upload_name = format!("{}.wav", if clean_stem.is_empty() { "snippet" } else { &clean_stem });

        state.ext.t3k_audio_req_seq = state.ext.t3k_audio_req_seq.wrapping_add(1);
        let seq = state.ext.t3k_audio_req_seq;
        state.ext.t3k_audio_loading = true;
        state.ext.t3k_audio_error.clear();
        state.ext.t3k_audio_results.clear();
        state.ext.t3k_audio_seed_model = None;
        state.ext.t3k_audio_source_label = format!("{upload_name} ({start_sec:.1}s–{end_sec:.1}s)");
        state.ext.t3k_audio_status = tr("app.searchingTone2vecForSimilarA2").to_string();
        state.ext.t3k_audio_pending_wav = wav_bytes.clone();

        let body = json!({
            "kind": "audio",
            "filename": upload_name,
            "size_bytes": wav_bytes.len(),
        })
        .to_string();
        let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/uploads");
        self.http_request(
            &format!("t3k-audio-upload:{seq}"),
            "POST",
            &url,
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn toggle_tone3000_favorite(&self, state: &mut ClientState, tone_id: &str) {
        let token = state.ext.setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "");

        if token.is_empty() {
            state.set_toast(tr("app.signInWithTone3000In").to_string());
            return;
        }

        if !state.ext.t3k_favorites_pending.insert(tone_id.to_string()) {
            return;
        }

        let currently_fav = state.ext.t3k_favorites_ids.contains(tone_id);
        let (method, op) = if currently_fav {
            ("DELETE", "del")
        } else {
            ("PUT", "put")
        };
        let url = format!("{TONE3000_OFFICIAL_API}/tones/{}/favorite", url_encode(tone_id));
        let hdrs = json!({ "Authorization": format!("Bearer {token}") }).to_string();
        self.http_request(
            &format!("t3k-fav-toggle:{op}:{tone_id}"),
            method,
            &url,
            &hdrs,
            &[],
            false,
        );
    }

    /// The models with a file's content hash (`models/lookup`), answered in `t3k_lookups`.
    pub fn lookup_tone3000_hash(&self, state: &ClientState, request_id: &str, hash: &str) {
        let api = tone3000_api(&state.ext);
        let url = format!(
            "{api}/models/lookup?content_hash={}&page=1&page_size=25",
            url_encode(hash)
        );
        self.http_get(request_id, &url, "{}", false);
    }

    /// One tone by its id, answered in `t3k_lookups`.
    pub fn lookup_tone3000_tone(&self, state: &ClientState, request_id: &str, tone_id: &str) {
        let url = format!("{}/tones/{}", tone3000_api(&state.ext), url_encode(tone_id));
        self.http_get(request_id, &url, "{}", false);
    }

    pub fn fetch_tone3000_models(&self, state: &ClientState, tone_id: &str) {
        self.fetch_tone3000_model_page(state, tone_id, "all", 1);
    }

    pub fn fetch_backing_tracks(&self, state: &mut ClientState, query: &str) {
        let normalized = crate::backing_search::normalize_query(query);

        state.ext.backing_asked = !normalized.is_empty();

        // Back to the favourites; nothing is asked of the service.
        if normalized.is_empty() {
            state.ext.backing_loading = false;
            state.ext.backing_error.clear();
            state.ext.backing_tracks.clear();
            return;
        }

        // The same search again is answered from the stored one, whichever UI made it.
        if let Some(cache) = crate::backing_search::read(&state.ext.app_settings)
            && cache.normalized == normalized
        {
            state.ext.backing_loading = false;
            state.ext.backing_error.clear();
            state.ext.backing_tracks = cache.results;
            return;
        }

        let api_key = state.ext.setting_str(app_config::JAM_YOUTUBE_API_KEY, "");

        if api_key.trim().is_empty() {
            state.ext.backing_loading = false;
            state.ext.backing_error = tr("app.setYourYoutubeDataApi").to_string();
            return;
        }

        state.ext.backing_loading = true;
        state.ext.backing_error.clear();
        let url = format!(
            "{}?part=snippet&type=video&videoEmbeddable=true&videoSyndicated=true&maxResults=12&q={}&key={}",
            app_config::LINK_YOUTUBE_SEARCH_API,
            url_encode(&normalized),
            url_encode(api_key.trim())
        );
        self.http_get(&format!("backing:search:{}", query.trim()), &url, "{}", false);
    }
}
