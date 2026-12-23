use super::*;

pub(super) fn handle_t3k_http_response(
    req_id: &str,
    status: i64,
    err: &str,
    body_text: &str,
    state: &mut ClientState,
) -> Option<bool> {
    if let Some(kind) = req_id.strip_prefix("t3k-lookup:") {
        let answer = lookup_answer(kind.starts_with("tone:"), status, err, body_text);
        state.ext.t3k_lookups.insert(req_id.to_string(), answer);
        return Some(true);
    }

    if req_id == "t3k-discover:trending" {
        state.ext.t3k_discover_loading = false;

        if !(200..300).contains(&status) {
            state.ext.t3k_discover_error = if !err.is_empty() {
                err.to_string()
            } else {
                tr_args("common.http", &[("status", &status)])
            };
            return Some(true);
        }

        state.ext.t3k_discover_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let arr = val
                .get("data")
                .or_else(|| val.get("tones"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                state.ext.t3k_discover_tones = items.iter().filter_map(parse_tone3000_tone).collect();
                state.ext.t3k_discover_fetched_at = Some(std::time::Instant::now());
            }
        } else {
            state.ext.t3k_discover_error = tr("app.anErrorOccurred").to_string();
        }

        return Some(true);
    }

    if req_id == "t3k-discover:creators" {
        if !(200..300).contains(&status) {
            state.ext.t3k_creators_failed = true;
            return Some(true);
        }

        state.ext.t3k_creators_failed = false;

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let arr = val
                .get("data")
                .or_else(|| val.get("users"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(users) = arr {
                state.ext.t3k_discover_creators = users
                    .iter()
                    .filter_map(|u| {
                        let username = u
                            .get("username")
                            .and_then(|x| x.as_str())?
                            .trim()
                            .trim_start_matches('@')
                            .to_string();

                        if username.is_empty() {
                            return None;
                        }

                        let name = u
                            .get("name")
                            .or_else(|| u.get("display_name"))
                            .and_then(|x| x.as_str())
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| username.clone());
                        Some(Tone3000Creator {
                            username,
                            name,
                            avatar_url: u
                                .get("avatar_url")
                                .or_else(|| u.get("avatarUrl"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string(),
                            bio: u.get("bio").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                            verified: u
                                .get("verified")
                                .or_else(|| u.get("is_verified"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false),
                            tones_count: u.get("tones_count").and_then(|x| x.as_i64()).unwrap_or(0),
                            downloads_count: u.get("downloads_count").and_then(|x| x.as_i64()).unwrap_or(0),
                        })
                    })
                    .collect();
            }
        }

        return Some(true);
    }

    if let Some(key) = req_id.strip_prefix("t3k-row:") {
        t3k_rows::row_arrived(state, key, status, body_text, err);
        return Some(true);
    }

    if let Some(rest) = req_id.strip_prefix("t3k-similar-model:") {
        let seq_ok = rest
            .split_once(':')
            .and_then(|(s, _)| s.parse::<u64>().ok())
            .is_none_or(|seq| seq == state.ext.t3k_audio_req_seq);

        if !seq_ok {
            return Some(true);
        }

        state.ext.t3k_audio_loading = false;

        if !(200..300).contains(&status) {
            state.ext.t3k_audio_error = if status == 404 {
                tr("common.thisModelDoesNotHave").to_string()
            } else if status == 429 {
                tr("common.tooManySimilaritySearchesRight").to_string()
            } else if !err.is_empty() {
                err.to_string()
            } else {
                tr_args("common.similarModelSearchFailed", &[("status", &status)])
            };
            state.ext.t3k_audio_status.clear();
            return Some(true);
        }

        state.ext.t3k_audio_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let arr = val
                .get("data")
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                state.ext.t3k_audio_results = items
                    .iter()
                    .filter_map(|entry| {
                        let model = parse_tone3000_model(entry.get("model")?)?;
                        let tone = parse_tone3000_tone(entry.get("tone")?)?;
                        let score = entry
                            .get("similarity")
                            .or_else(|| entry.get("score"))
                            .and_then(|x| x.as_f64())
                            .unwrap_or(0.0);
                        Some(Tone3000SimilarModel {
                            model_id: model.id,
                            model_name: model.name,
                            download_url: model.download_url,
                            size_label: model.size_label,
                            architecture: model.architecture,
                            tone,
                            score,
                        })
                    })
                    .collect();
                state.ext.t3k_audio_status = tr_args(
                    "tone3000.foundSimilarA2Captures",
                    &[("count", &state.ext.t3k_audio_results.len())],
                );
            }
        } else {
            state.ext.t3k_audio_error = tr("app.anErrorOccurred").to_string();
        }

        return Some(true);
    }

    if let Some(rest) = req_id.strip_prefix("t3k-fav-toggle:") {
        // "put:<id>" or "del:<id>": what the request did, not a flip of what the list shows now.
        let (adding, tid) = match rest.split_once(':') {
            Some(("put", id)) => (true, id),
            Some(("del", id)) => (false, id),
            _ => return Some(true),
        };

        state.ext.t3k_favorites_pending.remove(tid);

        if (200..300).contains(&status) {
            if adding {
                state.ext.t3k_favorites_ids.insert(tid.to_string());
                state.set_toast(tr("app.addedToTone3000Favourites").to_string());
            } else {
                state.ext.t3k_favorites_ids.remove(tid);
                state.set_toast(tr("app.removedFromTone3000Favourites").to_string());
            }

            state
                .ext
                .t3k_query_cache
                .retain(|k, _| !k.starts_with("t3k:favorites:"));
        } else if status == 401 {
            state.ext.t3k_auth_expired = true;
            state.set_toast(tr("tone3000.tone3000SessionExpiredSignIn").to_string());
        } else {
            state.set_toast(tr_args("app.couldNotUpdateTone3000Favourite", &[("status", &status)]));
        }

        return Some(true);
    }

    if let Some(raw_tone_id) = req_id.strip_prefix("t3k-models:") {
        let mut parts = raw_tone_id.split(':');
        let tone_id = parts.next().unwrap_or(raw_tone_id);
        let list = parts.next().unwrap_or("");
        let page = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(1);
        let tone_id_s = tone_id.to_string();
        // The list has not answered until its last page has come.
        let more = (200..300).contains(&status) && super::t3k_models::has_more(body_text, page);

        if more {
            state
                .ext
                .t3k_model_pages
                .push((tone_id_s.clone(), list.to_string(), page + 1));
        } else if let Some(rem) = state.ext.t3k_models_pending.get_mut(&tone_id_s) {
            *rem = rem.saturating_sub(1);

            if *rem == 0 {
                state.ext.t3k_models_pending.remove(&tone_id_s);

                if state.ext.t3k_models_loading_for == tone_id_s {
                    state.ext.t3k_models_loading_for.clear();
                }
            }
        } else if state.ext.t3k_models_loading_for == tone_id_s {
            state.ext.t3k_models_loading_for.clear();
        }

        let mut found_models: Vec<Tone3000Model> = Vec::new();

        if (200..300).contains(&status)
            && let Ok(val) = serde_json::from_str::<Value>(body_text)
        {
            let arr = val
                .get("data")
                .or_else(|| val.get("models"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(ma) = arr {
                let parsed: Vec<Tone3000Model> = ma.iter().filter_map(parse_tone3000_model).collect();
                found_models = parsed.clone();

                if let Some(sel) = &mut state.ext.t3k_selected_tone
                    && sel.id == tone_id
                {
                    super::t3k_models::merge(&mut sel.models, &parsed);

                    if !sel.models.is_empty() {
                        state.ext.t3k_models_arrived_for = Some(tone_id_s.clone());
                    }
                }

                for list in [&mut state.ext.t3k_tones, &mut state.ext.t3k_discover_tones] {
                    if let Some(t) = list.iter_mut().find(|t| t.id == tone_id) {
                        super::t3k_models::merge(&mut t.models, &parsed);
                    }
                }
            }
        }

        if let Some(w) = state.ext.t3k_models_wanted.get_mut(&tone_id_s) {
            w.answers += usize::from(!more);
            super::t3k_models::merge(&mut w.models, &found_models);
        }

        // Missing models being downloaded again. One that is not in the tone's list is looked for in
        // its list of A2 models before it is given up.
        if state.ext.missing_downloads.iter().any(|m| m.tone_id == tone_id_s) {
            let mut still = Vec::new();

            for m in std::mem::take(&mut state.ext.missing_downloads) {
                match found_models
                    .iter()
                    .find(|fm| m.tone_id == tone_id_s && fm.id == m.model_id && !fm.download_url.is_empty())
                {
                    Some(fm) => state.ext.missing_imports_ready.push((m, fm.download_url.clone())),
                    None => still.push(m),
                }
            }

            state.ext.missing_downloads = still;
            let any_left = state.ext.missing_downloads.iter().any(|m| m.tone_id == tone_id_s);

            if any_left && !more && list != "a2" {
                state.ext.t3k_model_pages.push((tone_id_s.clone(), "a2".into(), 1));
            } else if any_left && !more {
                let lost: Vec<String> = state
                    .ext
                    .missing_downloads
                    .iter()
                    .filter(|m| m.tone_id == tone_id_s)
                    .map(|m| m.name.clone())
                    .collect();
                state.ext.missing_downloads.retain(|m| m.tone_id != tone_id_s);

                if !lost.is_empty() {
                    state.set_toast(tr_args("app.couldNotDownload", &[("lost", &lost.join(", "))]));
                }
            }
        }

        return Some(true);
    }

    if req_id.starts_with("t3k:") {
        // A reply to a search, page or tab since left is cached, but only the latest is shown.
        let latest = req_id == state.ext.t3k_request;

        if latest {
            state.ext.t3k_loading = false;
        }

        if !(200..300).contains(&status) {
            if latest {
                if req_id.starts_with("t3k:favorites:") && status == 401 {
                    if !state.ext.t3k_fav_refresh_attempted {
                        state.ext.t3k_fav_refresh_attempted = true;
                        state.ext.t3k_fav_needs_refresh = true;
                        state.ext.t3k_fav_retry_after_refresh = true;
                        state.ext.t3k_loading = true;
                        state.ext.t3k_error.clear();
                    } else {
                        state.ext.t3k_auth_expired = true;
                        state.ext.t3k_loading = false;
                        state.ext.t3k_error.clear();
                        state.ext.t3k_tones.clear();
                    }
                } else {
                    state.ext.t3k_error = if !err.is_empty() {
                        err.to_string()
                    } else if status == 0 {
                        tr("tones.checkYourInternetConnectionOr").to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    };
                }
            }

            return Some(true);
        }

        if req_id.starts_with("t3k:favorites:") {
            state.ext.t3k_auth_expired = false;
            state.ext.t3k_fav_refresh_attempted = false;
        }

        if latest {
            state.ext.t3k_error.clear();
        }

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let total_pages = if let Some(tp) = val
                .get("total_pages")
                .or_else(|| val.get("totalPages"))
                .and_then(|v| v.as_i64())
            {
                Some((tp as i32).max(1))
            } else {
                val.get("total")
                    .or_else(|| val.get("total_count"))
                    .and_then(|v| v.as_i64())
                    .map(|tot| ((tot + 24) / 25).max(1) as i32)
            };

            if latest && let Some(tp) = total_pages {
                state.ext.t3k_total_pages = tp;
            }

            let arr = val
                .get("data")
                .or_else(|| val.get("tones"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                let tones: Vec<Tone3000Tone> = items.iter().filter_map(parse_tone3000_tone).collect();

                if req_id.starts_with("t3k:favorites:") {
                    for t in &tones {
                        state.ext.t3k_favorites_ids.insert(t.id.clone());
                    }
                }

                let pages = if latest {
                    state.ext.t3k_total_pages
                } else {
                    total_pages.unwrap_or(1)
                };
                state
                    .ext
                    .t3k_query_cache
                    .insert(req_id.to_string(), (std::time::Instant::now(), tones.clone(), pages));

                if state.ext.t3k_query_cache.len() > 64
                    && let Some(oldest_k) = state
                        .ext
                        .t3k_query_cache
                        .iter()
                        .min_by_key(|(_, (ts, _, _))| *ts)
                        .map(|(k, _)| k.clone())
                {
                    state.ext.t3k_query_cache.remove(&oldest_k);
                }

                if latest {
                    state.ext.t3k_tones = tones;
                }
            }
        } else if latest {
            state.ext.t3k_error = tr("app.anErrorOccurred").to_string();
        }

        return Some(true);
    }

    if req_id == "t3k-health" {
        if (200..300).contains(&status) {
            state.ext.t3k_health_status = tr("tone3000.apiHealthOk").to_string();
        } else {
            state.ext.t3k_health_status = tr_args(
                "tone3000.apiHealthFailed",
                &[(
                    "message",
                    &(if !err.is_empty() {
                        err.to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    }),
                )],
            );
        }

        return Some(true);
    }

    None
}

/// What `lookup_tone3000_hash` or `lookup_tone3000_tone` was answered. A tone that is private or
/// gone is no failure.
fn lookup_answer(is_tone: bool, status: i64, err: &str, body: &str) -> T3kLookup {
    if is_tone && (status == 403 || status == 404) {
        return T3kLookup::Tone(None);
    }

    let detail = if body.is_empty() {
        err.to_string()
    } else {
        body.chars().take(200).collect()
    };

    let v = match serde_json::from_str::<Value>(body) {
        Ok(v) if (200..300).contains(&status) => v,
        _ => {
            let key = if is_tone {
                "tone3000.tone3000ToneLookupFailedHttp"
            } else {
                "tone3000.tone3000ContentHashLookupFailed"
            };
            let value = if detail.is_empty() {
                String::new()
            } else {
                format!(" - {detail}")
            };
            return T3kLookup::Failed(tr_args(key, &[("status", &status), ("value", &value)]));
        }
    };

    if is_tone {
        let tone = v.get("tone").filter(|t| t.is_object()).unwrap_or(&v);
        return T3kLookup::Tone(parse_tone3000_tone(tone).map(Box::new));
    }

    let list = v
        .as_array()
        .or_else(|| ["models", "data", "results"].iter().find_map(|k| v.get(k)?.as_array()));
    T3kLookup::Models(
        list.into_iter()
            .flatten()
            .filter_map(|m| {
                let tone = match m.get("tone_id") {
                    Some(Value::String(t)) => t.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                };

                Some((parse_tone3000_model(m)?, tone))
            })
            .collect(),
    )
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    #[test]
    fn a_private_tone_is_no_failure() {
        assert!(matches!(lookup_answer(true, 404, "", ""), T3kLookup::Tone(None)));
        assert!(matches!(lookup_answer(false, 404, "", ""), T3kLookup::Failed(_)));
        assert!(matches!(lookup_answer(true, 0, "no network", ""), T3kLookup::Failed(_)));
    }

    #[test]
    fn a_looked_up_model_names_its_tone() {
        let body = r#"{"data":[{"id":5,"name":"Lead","tone_id":77},{"id":6,"name":"No tone"}]}"#;
        let T3kLookup::Models(models) = lookup_answer(false, 200, "", body) else {
            panic!()
        };
        assert_eq!((models[0].0.id.as_str(), models[0].1.as_str()), ("5", "77"));
        assert_eq!(models[1].1, "");
    }
}
