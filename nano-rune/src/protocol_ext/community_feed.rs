//! The lists of Tones > Community: what each section asks the tone sharing service for, and how
//! its replies are shown. Everything here only reads; the writes are in `app_state/sharing`.

use super::*;

/// Request ids of the jobs in `app_state/sharing`, which take their replies themselves.
pub const SHARING_REQUEST: &str = "ts-flow:";

const PAGE_SIZE: i64 = 36;

/// Keeps a reply to a tone sharing job for `AppState::poll_sharing`.
pub(super) fn take_sharing_reply(m: &Value, state: &mut ClientState) -> bool {
    let ours = m["requestId"]
        .as_str()
        .is_some_and(|id| id.starts_with(SHARING_REQUEST));

    if ours {
        state.ext.sharing_replies.push(m.clone());
    }

    ours
}

/// The paths a section reads. My Content and the review queue each show two lists as one.
pub(super) fn section_paths(section: &str, page: i32, query: &str, tag: &str) -> Vec<String> {
    match section {
        "mine" => vec!["/items/me/list".into(), "/packs/me/list".into()],
        "review" => vec!["/items/pending/list".into(), "/packs/pending/list".into()],
        "packs" => vec![format!("/packs?page={page}&pageSize={PAGE_SIZE}")],
        _ => {
            let mut path = format!("/items?page={page}&pageSize={PAGE_SIZE}");

            if !query.is_empty() {
                path.push_str(&format!("&q={}", url_encode(query)));
            }

            if !tag.is_empty() {
                path.push_str(&format!("&tag={}", url_encode(tag)));
            }

            vec![path]
        }
    }
}

/// Where an installed pack came from and when, what it holds, and its file.
fn install_details(record: &Value, preset_count: usize) -> String {
    let source = match record.str_opt("source").unwrap_or("") {
        "toneSharingApi" => tr("common.toneSharing"),
        "generatedPack" => tr("common.generatedPack"),
        _ => tr("toneSharing.importedZip"),
    };

    let day: String = record.str_opt("importedAt").unwrap_or("").chars().take(10).collect();
    let resources = record["resources"].as_array().map_or(0, Vec::len);
    let mut first = vec![source.to_string()];
    first.extend((!day.is_empty()).then_some(day));
    let mut lines = vec![
        first.join(" · "),
        format!(
            "{} · {}",
            tr_args("mixer.presets", &[("count", &preset_count)]),
            tr_args("toneSharing.resourceCount", &[("count", &resources)])
        ),
    ];
    let file = record.str_opt("archiveFileName").unwrap_or("");

    if !file.is_empty() {
        lines.push(tr_args("toneSharing.archive2", &[("archiveFileName", &file)]));
    }

    lines.join("\n")
}

fn installed_items(state: &ClientState) -> Vec<CommunityItem> {
    let records = state
        .ext
        .app_settings
        .get(app_config::TONE_SHARING_INSTALLED_PACKS)
        .and_then(|v| v.as_array());
    let here = |it: &Value| {
        let ids = it["presetIds"].as_array().into_iter().flatten();
        ids.filter_map(Value::as_str)
            .filter(|&id| state.preset_list.iter().any(|p| p.id == id))
            .count()
    };
    let row = |it: &Value| {
        // One whose presets have all been deleted is no longer installed.
        let preset_count = here(it);

        if preset_count == 0 {
            return None;
        }

        Some(CommunityItem {
            id: it.str_opt("id")?.to_string(),
            kind: "pack".to_string(),
            item_type: "pack".to_string(),
            title: it.str_opt("title")?.to_string(),
            description: install_details(it, preset_count),
            installed: true,
            preset_count,
            ..Default::default()
        })
    };
    records.into_iter().flatten().filter_map(row).collect()
}

impl ProtocolClient {
    pub fn fetch_community(&self, state: &mut ClientState, section: &str, query: &str) {
        // Each request has its own id, so only the list last asked for lands (`community_request`).
        state.ext.community_request = format!("community:{section}:{}", next_request_seq());
        state.ext.community_half = None;
        state.ext.community_loading = false;
        state.ext.community_error.clear();

        if section == "installed" {
            state.ext.community_items = installed_items(state);
            return;
        }

        let own = matches!(section, "mine" | "review");

        if own && !state.ext.has_sharing_session() {
            state.ext.community_items.clear();
            return;
        }

        state.ext.community_loading = true;
        let page = state.ext.community_page.max(1);
        let tag = state.ext.community_tag_filter.trim();
        let hdrs = if own {
            Self::ts_headers(state, false)
        } else {
            "{}".to_string()
        };

        for (i, path) in section_paths(section, page, query.trim(), tag).iter().enumerate() {
            let id = &state.ext.community_request;
            let id = if i == 0 { id.clone() } else { format!("{id}:packs") };
            self.http_get(&id, &format!("{TONE_SHARING_API}{path}"), &hdrs, false);
        }

        // The featured packs over the community presets.
        if section == "items" && query.trim().is_empty() && tag.is_empty() && state.ext.community_featured.is_empty() {
            self.http_get("ts-home", &format!("{TONE_SHARING_API}/home"), "{}", false);
        }
    }

    /// Sends one request of a tone sharing job.
    pub fn send_sharing_call(
        &self,
        state: &ClientState,
        id: &str,
        method: &str,
        path: &str,
        content_type: &str,
        body: &[u8],
    ) {
        let mut headers = serde_json::Map::new();
        let session = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

        if !session.is_empty() {
            headers.insert("x-session-id".into(), json!(session));
        }

        if !content_type.is_empty() {
            headers.insert("Content-Type".into(), json!(content_type));
        }

        let headers = Value::Object(headers).to_string();
        self.http_request(id, method, &format!("{TONE_SHARING_API}{path}"), &headers, body, false);
    }
}

fn reply_data(body: &str) -> Option<Value> {
    let mut reply: Value = serde_json::from_str(body).ok()?;
    Some(match reply.get_mut("data") {
        Some(data) => data.take(),
        None => reply,
    })
}

/// The items or packs of a list reply, and which it holds.
fn reply_rows(data: &Value) -> Vec<CommunityItem> {
    let (rows, kind) = match data["packs"].as_array() {
        Some(packs) => (Some(packs), "pack"),
        None => (data["items"].as_array().or_else(|| data.as_array()), "preset"),
    };

    let rows = rows.into_iter().flatten();
    rows.filter_map(|it| parse_community_item(it, kind)).collect()
}

fn has_more(data: &Value, page: i64, count: usize) -> bool {
    let size = data["pageSize"].as_i64().filter(|n| *n > 0).unwrap_or(PAGE_SIZE);

    if let Some(pages) = data["totalPages"].as_i64().filter(|n| *n > 0) {
        page < pages
    } else if let Some(total) = data["totalCount"].as_i64() {
        page * size < total
    } else {
        count as i64 >= size
    }
}

fn take_list(req_id: &str, status: i64, err: &str, body: &str, state: &mut ClientState) {
    let second = req_id.strip_suffix(":packs");

    if second.unwrap_or(req_id) != state.ext.community_request {
        return;
    }

    let page = state.ext.community_page.max(1);
    let data = if (200..300).contains(&status) {
        reply_data(body).ok_or_else(|| tr("app.anErrorOccurred").to_string())
    } else if status == 0 && err.is_empty() {
        Err(tr("tones.checkYourInternetConnectionOr").to_string())
    } else {
        Err(extract_api_error(body, err, status))
    };

    let data = match data {
        Ok(data) => data,
        Err(why) => {
            state.ext.community_loading = false;
            state.ext.community_error = why;
            // The other half of the list is no use without this one.
            state.ext.community_request.clear();

            if page > 1 {
                state.ext.community_page = page - 1;
            }

            return;
        }
    };

    let rows = reply_rows(&data);
    let two_lists = req_id.starts_with("community:mine:") || req_id.starts_with("community:review:");

    if two_lists {
        // Shown when both are there, the presets first.
        let Some(other) = state.ext.community_half.take() else {
            state.ext.community_half = Some(rows);
            return;
        };
        let (mut presets, packs) = if second.is_some() { (other, rows) } else { (rows, other) };
        presets.extend(packs);
        state.ext.community_items = presets;
        state.ext.community_has_more = false;
        state.ext.community_loading = false;
        return;
    }

    state.ext.community_loading = false;
    state.ext.community_has_more = has_more(&data, i64::from(page), rows.len());

    if page > 1 && !req_id.starts_with("community:packs:") {
        for row in rows {
            if !state.ext.community_items.iter().any(|existing| existing.id == row.id) {
                state.ext.community_items.push(row);
            }
        }
    } else {
        state.ext.community_items = rows;
    }
}

/// The featured packs of `/home`, in its rows.
fn featured_rows(data: &Value) -> Vec<(String, Vec<CommunityItem>)> {
    let rows = data["rows"].as_array().into_iter().flatten();
    rows.map(|row| {
        let items = row["items"].as_array().into_iter().flatten();
        let packs = items.filter(|it| it["kind"] == "pack");
        (
            row.str_or("title", "").to_string(),
            packs.filter_map(|it| parse_community_item(it, "pack")).collect(),
        )
    })
    .filter(|(_, packs): &(String, Vec<CommunityItem>)| !packs.is_empty())
    .collect()
}

/// The replies to what this file asked for. None when the request was not one of these.
pub(super) fn handle_reply(req_id: &str, status: i64, err: &str, body: &str, state: &mut ClientState) -> Option<bool> {
    let ok = (200..300).contains(&status);

    if req_id.starts_with("community:") {
        take_list(req_id, status, err, body, state);
    } else if req_id == "ts-home" {
        if let Some(data) = reply_data(body).filter(|_| ok) {
            state.ext.community_featured = featured_rows(&data);
        }
    } else if req_id == "ts-my-packs" {
        // Only a draft can still take presets from the publish dialog.
        if let Some(data) = reply_data(body).filter(|_| ok) {
            state.ext.community_my_packs = reply_rows(&data)
                .into_iter()
                .filter(|pack| pack.moderation_status == "draft")
                .map(|pack| (pack.id, pack.title))
                .collect();
        }
    } else if let Some(id) = req_id.strip_prefix("ts-del-item:") {
        if ok {
            state.ext.community_items.retain(|i| i.id != id);
            state.set_toast(tr("app.deletedSharedPreset").to_string());
        } else {
            let why = extract_api_error(body, err, status);
            state.set_toast(tr_args("toneSharing.deleteFailed", &[("message", &why)]));
        }
    } else {
        return None;
    }

    Some(true)
}

impl ExtendedState {
    /// Whether somebody is signed in, as far as is known: a stored session counts until the
    /// service has said that it is nobody's.
    pub fn has_sharing_session(&self) -> bool {
        let stored = !self.setting_str(app_config::TONE_SHARING_SESSION_ID, "").is_empty();
        self.community_user.is_some() || (stored && !self.community_nobody)
    }

    /// Takes the signed-in user from a reply.
    pub fn set_community_user(&mut self, user: &Value) {
        if let Some(user) = user.as_object() {
            let user = parse_tone_sharing_user(user);
            let names = [&user.display_name, &user.handle, &user.email];
            self.community_account_name = names.into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_default();
            self.community_user = Some(user);
            self.community_nobody = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(state: &mut ClientState, id: &str, body: Value) {
        let m = json!({ "requestId": id, "status": 200, "bodyText": json!({ "ok": true, "data": body }).to_string() });
        apply_extended_message("runeHttpResponse", &m, state);
    }

    #[test]
    fn an_installed_pack_says_what_it_is_until_its_presets_are_gone() {
        let mut state = ClientState::default();
        let pack = json!({
            "id": "a", "title": "A", "source": "zipImport", "importedAt": "2026-12-23T01:02:03Z",
            "presetIds": ["p1", "gone"], "resources": [{ "type": "nam", "id": "r" }], "archiveFileName": "a.zip"
        });
        let empty = json!({ "id": "b", "title": "B", "presetIds": ["gone"] });
        let key = app_config::TONE_SHARING_INSTALLED_PACKS.to_string();
        state.ext.app_settings.insert(key, json!([pack, empty]));
        state.preset_list.push(crate::model::PresetSummary {
            id: "p1".into(),
            ..Default::default()
        });

        let items = installed_items(&state);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].preset_count, 1);
        assert_eq!(
            items[0].description,
            "Imported Zip · 2026-12-23\n1 preset · 1 resource\nArchive: a.zip"
        );
    }

    #[test]
    fn a_session_that_is_nobodys_is_signed_out() {
        let mut state = ClientState::default();
        let key = app_config::TONE_SHARING_SESSION_ID.to_string();
        state.ext.app_settings.insert(key, json!("sid"));
        assert!(state.ext.has_sharing_session());
        reply(&mut state, "ts-auth:me", json!({ "user": null }));
        assert!(!state.ext.has_sharing_session());
        reply(&mut state, "ts-auth:me", json!({ "user": { "id": "me" } }));
        assert!(state.ext.has_sharing_session());
    }

    fn titles(state: &ClientState) -> Vec<&str> {
        state.ext.community_items.iter().map(|i| i.title.as_str()).collect()
    }

    #[test]
    fn each_section_reads_its_own_lists() {
        assert_eq!(
            section_paths("items", 2, "big amp", "metal"),
            ["/items?page=2&pageSize=36&q=big%20amp&tag=metal"]
        );
        // The service has no search or tags for packs.
        assert_eq!(section_paths("packs", 1, "big", "metal"), ["/packs?page=1&pageSize=36"]);
        assert_eq!(
            section_paths("mine", 1, "big", ""),
            ["/items/me/list", "/packs/me/list"]
        );
        assert_eq!(
            section_paths("review", 1, "", ""),
            ["/items/pending/list", "/packs/pending/list"]
        );
    }

    #[test]
    fn my_content_shows_presets_and_packs_together() {
        let mut state = ClientState::default();
        state.ext.community_request = "community:mine:1".into();
        state.ext.community_loading = true;
        reply(
            &mut state,
            "community:mine:1:packs",
            json!({ "packs": [{ "id": "p", "title": "Pack" }] }),
        );
        assert!(state.ext.community_loading, "waits for the presets");
        reply(
            &mut state,
            "community:mine:1",
            json!({ "items": [{ "id": "i", "title": "Preset" }] }),
        );
        assert_eq!(titles(&state), ["Preset", "Pack"]);
        assert_eq!(state.ext.community_items[1].kind, "pack");
        assert!(!state.ext.community_loading);
    }

    #[test]
    fn a_failed_half_fails_the_list() {
        let mut state = ClientState::default();
        state.ext.community_request = "community:mine:1".into();
        let body = json!({ "ok": false, "error": { "message": "No" } }).to_string();
        let m = json!({ "requestId": "community:mine:1", "status": 500, "bodyText": body });
        apply_extended_message("runeHttpResponse", &m, &mut state);
        assert_eq!(state.ext.community_error, "No");
        reply(
            &mut state,
            "community:mine:1:packs",
            json!({ "packs": [{ "id": "p" }] }),
        );
        assert!(state.ext.community_items.is_empty());
    }

    #[test]
    fn packs_are_paged_and_presets_added_to() {
        let mut state = ClientState::default();
        state.ext.community_page = 2;
        state.ext.community_items = vec![CommunityItem {
            id: "a".into(),
            title: "A".into(),
            ..Default::default()
        }];
        state.ext.community_request = "community:items:1".into();
        reply(
            &mut state,
            "community:items:1",
            json!({ "items": [{ "id": "b", "title": "B" }] }),
        );
        assert_eq!(titles(&state), ["A", "B"]);
        state.ext.community_request = "community:packs:2".into();
        let page = json!({ "totalPages": 3, "packs": [{ "id": "c", "title": "C" }] });
        reply(&mut state, "community:packs:2", page);
        assert_eq!(titles(&state), ["C"]);
        assert!(state.ext.community_has_more, "page 2 of 3");
    }

    #[test]
    fn the_strip_holds_only_the_packs_of_home() {
        let mut state = ClientState::default();
        let rows = json!([
            { "title": "Latest", "items": [{ "id": "p", "kind": "pack", "title": "P" }, { "id": "i", "kind": "item" }] },
            { "title": "Presets", "items": [{ "id": "j", "kind": "item" }] },
        ]);
        reply(&mut state, "ts-home", json!({ "rows": rows }));
        assert_eq!(state.ext.community_featured.len(), 1);
        assert_eq!(state.ext.community_featured[0].0, "Latest");
        assert_eq!(state.ext.community_featured[0].1[0].id, "p");
    }

    #[test]
    fn only_draft_packs_take_a_new_preset() {
        let mut state = ClientState::default();
        let packs = json!([
            { "id": "a", "title": "A", "moderationStatus": "approved" },
            { "id": "d", "title": "D", "moderationStatus": "draft" },
        ]);
        reply(&mut state, "ts-my-packs", json!({ "packs": packs }));
        assert_eq!(state.ext.community_my_packs, [("d".to_string(), "D".to_string())]);
    }

    #[test]
    fn a_nameless_user_has_an_empty_name_field() {
        let mut state = ClientState::default();
        state
            .ext
            .set_community_user(&json!({ "id": "u", "handle": "h", "role": "admin" }));
        let user = state.ext.community_user.clone().unwrap();
        // Saving the profile would otherwise make the handle their name.
        assert_eq!(user.display_name, "");
        assert_eq!(user.role, "admin");
        assert_eq!(state.ext.community_account_name, "h");
    }

    #[test]
    fn job_replies_are_kept_for_the_job() {
        let mut state = ClientState::default();
        let m = json!({ "requestId": "ts-flow:4", "status": 200, "bodyText": "{}" });
        assert!(apply_extended_message("runeHttpResponse", &m, &mut state));
        assert_eq!(state.ext.sharing_replies.len(), 1);
    }
}
