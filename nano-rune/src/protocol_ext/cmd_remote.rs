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

    pub fn fetch_community(&self, state: &mut ClientState, section: &str, query: &str) {
        // Each request has its own id, so only the list last asked for lands (`community_request`).
        state.ext.community_request = format!("community:{section}:{}", next_request_seq());

        if section == "installed" {
            state.ext.community_loading = false;
            state.ext.community_error.clear();
            let mut items = Vec::new();

            if let Some(arr) = state
                .ext
                .app_settings
                .get(app_config::TONE_SHARING_INSTALLED_PACKS)
                .and_then(|v| v.as_array())
            {
                for it in arr {
                    if let Some(id) = it.get("id").and_then(|x| x.as_str()) {
                        items.push(CommunityItem {
                            id: id.to_string(),
                            kind: it.get("kind").and_then(|x| x.as_str()).unwrap_or("pack").to_string(),
                            item_type: it.get("kind").and_then(|x| x.as_str()).unwrap_or("pack").to_string(),
                            title: it
                                .get("title")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.installedPack"))
                                .to_string(),
                            description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            creator_name: it
                                .get("creatorDisplayName")
                                .or_else(|| it.get("creatorName"))
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.installed"))
                                .to_string(),
                            creator_handle: String::new(),
                            creator_avatar_url: String::new(),
                            creator_bio: String::new(),
                            downloads: 0,
                            favorites: 0,
                            rating: 0.0,
                            rating_count: 0,
                            tags: Vec::new(),
                            thumbnail_url: String::new(),
                            archive_url: String::new(),
                            installed: true,
                            preset_count: it
                                .get("presetIds")
                                .and_then(|a| a.as_array())
                                .map(|a| a.len())
                                .unwrap_or(1),
                            moderation_status: String::new(),
                            moderation_note: String::new(),
                            featured: false,
                        });
                    }
                }
            }

            state.ext.community_items = items;
            return;
        }

        state.ext.community_loading = true;
        state.ext.community_error.clear();
        let page = state.ext.community_page.max(1);
        let (path, hdrs) = if section == "mine" {
            let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");
            let h = if sid.is_empty() {
                "{}".to_string()
            } else {
                json!({ "x-session-id": sid }).to_string()
            };
            ("items/me/list", h)
        } else if section == "packs" {
            ("packs", "{}".to_string())
        } else {
            ("items", "{}".to_string())
        };
        let mut url = format!("{TONE_SHARING_API}/{path}?page={page}&pageSize=36");

        if !query.trim().is_empty() {
            url.push_str(&format!("&q={}", url_encode(query.trim())));
        }

        if !state.ext.community_tag_filter.trim().is_empty() {
            url.push_str(&format!("&tag={}", url_encode(state.ext.community_tag_filter.trim())));
        }

        self.http_get(&state.ext.community_request, &url, &hdrs, false);

        if section == "items"
            && query.trim().is_empty()
            && state.ext.community_tag_filter.trim().is_empty()
            && state.ext.community_latest_packs.is_empty()
        {
            let packs_url = format!("{TONE_SHARING_API}/packs?page=1&pageSize=12");
            self.http_get("ts-latest-packs", &packs_url, "{}", false);
        }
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
        let trending_url = format!("{TONE3000_API}/tones/trending");
        let creators_url = format!("{TONE3000_API}/users?sort=downloads&page=1&page_size=10");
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

        let api_gear = t3k_gear_param(category);

        let url = if mode == "discover"
            && query.trim().is_empty()
            && arch.is_empty()
            && creator_clean.is_empty()
            && page == 1
        {
            if !api_gear.is_empty() && api_gear != "all" {
                format!("{TONE3000_API}/tones/trending?gear={}", url_encode(api_gear))
            } else {
                format!("{TONE3000_API}/tones/trending")
            }
        } else {
            let api_sort = match sort {
                "popular" => "downloads-all-time",
                "downloads-weekly" | "name-az" => "trending",
                "relevance" => "best-match",
                s => s,
            };

            let mut u = format!("{TONE3000_API}/tones/search?page={page}&page_size=25&sort={api_sort}");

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

    pub fn fetch_tone3000_tone_rows(&self, state: &mut ClientState, tone: &Tone3000Tone) {
        let tid = tone.id.clone();
        state.ext.t3k_creator_more_tones.clear();
        state.ext.t3k_creator_more_for = tid.clone();
        let creator = tone.creator.trim().trim_start_matches('@');

        if !creator.is_empty() && !creator.eq_ignore_ascii_case("Tone3000") {
            let url = format!(
                "{TONE3000_API}/tones/search?page=1&page_size=12&sort=downloads-all-time&creators={}",
                url_encode(creator)
            );
            self.http_get(&format!("t3k-row:creator:{tid}"), &url, "{}", false);
        }

        state.ext.t3k_similar_tones.clear();
        state.ext.t3k_similar_for = tid.clone();
        state.ext.t3k_similar_label.clear();
        state.ext.t3k_similar_query.clear();
        let seed_query = tone
            .makes
            .first()
            .cloned()
            .or_else(|| tone.tags.first().cloned())
            .unwrap_or_default();

        if !seed_query.trim().is_empty() {
            state.ext.t3k_similar_label = seed_query.clone();
            state.ext.t3k_similar_query = seed_query.clone();
            let mut url = format!(
                "{TONE3000_API}/tones/search?page=1&page_size=12&sort=downloads-all-time&query={}",
                url_encode(seed_query.trim())
            );

            if !tone.gear.is_empty() {
                url.push_str(&format!("&gear={}", url_encode(&tone.gear)));
            }

            self.http_get(&format!("t3k-row:similar:{tid}"), &url, "{}", false);
        }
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
                format!("{TONE3000_API}{suffix}"),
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

    pub fn fetch_tone3000_models(&self, tone_id: &str) {
        let url1 = format!(
            "{TONE3000_API}/models?tone_id={}&page=1&page_size=100",
            url_encode(tone_id)
        );
        let url2 = format!(
            "{TONE3000_API}/models?tone_id={}&page=1&page_size=100&architecture=2",
            url_encode(tone_id)
        );
        self.http_get(&format!("t3k-models:{tone_id}:a1"), &url1, "{}", false);
        self.http_get(&format!("t3k-models:{tone_id}:a2"), &url2, "{}", false);
    }

    pub fn fetch_backing_tracks(&self, state: &mut ClientState, query: &str) {
        let api_key = state.ext.setting_str(app_config::JAM_YOUTUBE_API_KEY, "");

        if api_key.trim().is_empty() {
            state.ext.backing_loading = false;
            state.ext.backing_error = tr("app.setYourYoutubeDataApi").to_string();
            return;
        }

        let trimmed = query.trim();

        if trimmed.is_empty() {
            state.ext.backing_loading = false;
            state.ext.backing_tracks.clear();
            state.ext.backing_error = tr("jam.enterASearchTermTo").to_string();
            return;
        }

        state.ext.backing_loading = true;
        state.ext.backing_error.clear();
        let normalized = if trimmed.to_lowercase().contains("backing track") {
            trimmed.to_string()
        } else {
            tr_args("common.backingTrack2", &[("trimmed", &trimmed)])
        };
        let url = format!(
            "{}?part=snippet&type=video&videoEmbeddable=true&videoSyndicated=true&maxResults=12&q={}&key={}",
            app_config::LINK_YOUTUBE_SEARCH_API,
            url_encode(&normalized),
            url_encode(api_key.trim())
        );
        self.http_get(&format!("backing:search:{trimmed}"), &url, "{}", false);
    }
}
