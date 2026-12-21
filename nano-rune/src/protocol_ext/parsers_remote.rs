use super::*;

pub(super) fn resolve_tone_sharing_url(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return String::new();
    }

    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return trimmed.to_string();
    }

    if trimmed.starts_with("/v1/") {
        return format!("{}{trimmed}", app_config::LINK_SOUNDSHED_API_ORIGIN);
    }

    if trimmed.starts_with('/') {
        return format!("{TONE_SHARING_API}{trimmed}");
    }

    format!("{TONE_SHARING_API}/{trimmed}")
}

pub(super) fn parse_tone3000_model(mv: &Value) -> Option<Tone3000Model> {
    let mid = mv.get("id").and_then(|x| {
        x.as_str()
            .map(String::from)
            .or_else(|| x.as_i64().map(|n| n.to_string()))
    })?;
    let arch_str = mv
        .get("architecture_version")
        .or_else(|| mv.get("architecture"))
        .and_then(|x| {
            x.as_str()
                .map(|s| match s.trim() {
                    "1" => "A1".to_string(),
                    "2" => "A2".to_string(),
                    other => other.to_string(),
                })
                .or_else(|| x.as_i64().map(|n| format!("A{n}")))
        })
        .unwrap_or_default();
    Some(Tone3000Model {
        id: mid,
        name: mv
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or(tr("common.model"))
            .to_string(),
        download_url: mv
            .get("model_url")
            .or_else(|| mv.get("url"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        size_label: mv.get("size").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        architecture: arch_str,
    })
}

pub(super) fn parse_tone3000_tone(it: &Value) -> Option<Tone3000Tone> {
    let id = it.get("id").and_then(|x| {
        x.as_str()
            .map(String::from)
            .or_else(|| x.as_i64().map(|n| n.to_string()))
    })?;
    let models: Vec<Tone3000Model> = it
        .get("models")
        .and_then(|x| x.as_array())
        .map(|ma| ma.iter().filter_map(parse_tone3000_model).collect())
        .unwrap_or_default();
    let gear = it.get("gear").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let platform = it
        .get("platform")
        .or_else(|| it.get("format"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let is_ir = platform.eq_ignore_ascii_case("ir")
        || gear.eq_ignore_ascii_case("ir")
        || gear.eq_ignore_ascii_case("cab")
        || gear.eq_ignore_ascii_case("space");
    let format = if is_ir { "ir".to_string() } else { "nam".to_string() };
    let category = it
        .get("category")
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| {
            if is_ir {
                "ir".to_string()
            } else if !gear.is_empty() {
                gear.clone()
            } else {
                "amp".to_string()
            }
        });
    let a2_count = it.get("a2_models_count").and_then(|x| x.as_i64()).unwrap_or(0);
    let a1_count = it.get("a1_models_count").and_then(|x| x.as_i64()).unwrap_or(0);
    let arch = it
        .get("architecture")
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| {
            if a2_count > 0 && a1_count > 0 {
                "A1/A2".to_string()
            } else if a2_count > 0 {
                "A2".to_string()
            } else if a1_count > 0 {
                "A1".to_string()
            } else {
                String::new()
            }
        });
    let models_count = it
        .get("models_count")
        .and_then(|x| x.as_u64())
        .unwrap_or(models.len() as u64) as usize;
    let irs_count = it.get("irs_count").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let tags = it
        .get("tags")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    t.as_str()
                        .or_else(|| t.get("name").and_then(|n| n.as_str()))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                })
                .collect()
        })
        .unwrap_or_default();
    let makes = it
        .get("makes")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    t.get("name")
                        .or(Some(t))
                        .and_then(|n| n.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                })
                .collect()
        })
        .unwrap_or_default();
    let user = it.get("user").and_then(|u| u.as_object());
    let creator_username = user
        .and_then(|u| u.get("username"))
        .or_else(|| it.get("creator"))
        .and_then(|x| x.as_str())
        .unwrap_or("Tone3000")
        .trim()
        .trim_start_matches('@')
        .to_string();
    let creator_name = user
        .and_then(|u| u.get("name").or_else(|| u.get("display_name")))
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| creator_username.clone());
    let creator_avatar_url = user
        .and_then(|u| u.get("avatar_url").or_else(|| u.get("avatarUrl")))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let creator_verified = user
        .and_then(|u| u.get("verified").or_else(|| u.get("is_verified")))
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let thumbnail_url = it
        .get("images")
        .and_then(|i| i.as_array())
        .and_then(|a| a.first())
        .and_then(|s| s.as_str().or_else(|| s.get("url").and_then(|u| u.as_str())))
        .or_else(|| it.get("thumbnailUrl").and_then(|x| x.as_str()))
        .or_else(|| it.get("image_url").and_then(|x| x.as_str()))
        .unwrap_or("")
        .trim()
        .to_string();
    let url = it
        .get("url")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| format!("{}{id}", app_config::LINK_TONE3000_TONES));
    let published_at = it
        .get("created_at")
        .or_else(|| it.get("published_at"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    Some(Tone3000Tone {
        id,
        title: it
            .get("title")
            .or_else(|| it.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or(tr("common.tone"))
            .to_string(),
        creator: creator_username,
        creator_name,
        creator_avatar_url,
        creator_verified,
        gear,
        category,
        format,
        platform,
        downloads: it
            .get("downloads_count")
            .or_else(|| it.get("downloads"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        favorites: it
            .get("favorites_count")
            .or_else(|| it.get("favorites"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        models_count,
        irs_count,
        thumbnail_url,
        description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        license: it.get("license").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        architecture: arch,
        published_at,
        url,
        tags,
        makes,
        models,
    })
}

pub(super) fn t3k_gear_param(cat: &str) -> &str {
    match cat {
        "full-rig" => "amp-cab",
        "preamp" => "outboard",
        "cab-ir" | "ir" => "cab",
        "room-ir" => "space",
        other => other,
    }
}

pub(super) fn extract_api_error(body_text: &str, transport_err: &str, status: i64) -> String {
    serde_json::from_str::<Value>(body_text)
        .ok()
        .and_then(|v| v.get("error").and_then(|e| e.str_opt("message")).map(String::from))
        .unwrap_or_else(|| {
            if !transport_err.is_empty() {
                transport_err.to_string()
            } else {
                tr_args("common.http", &[("status", &status)])
            }
        })
}

pub(super) fn parse_tone_sharing_user(u: &serde_json::Map<String, Value>) -> ToneSharingUser {
    let dn = u
        .get("displayName")
        .or_else(|| u.get("handle"))
        .or_else(|| u.get("email"))
        .and_then(|x| x.as_str())
        .unwrap_or(tr("common.creator"))
        .to_string();
    ToneSharingUser {
        id: u.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        email: u.get("email").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        display_name: dn,
        handle: u.get("handle").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        bio: u.get("bio").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    }
}

pub(super) fn parse_community_item(it: &Value, default_kind: &str) -> Option<CommunityItem> {
    let id = it.str_opt("id")?.to_string();
    let kind = if default_kind == "pack" || it.get("itemCount").is_some() {
        "pack"
    } else {
        "preset"
    };
    let item_type = it.str_or("type", kind).to_string();
    let raw_avatar = it
        .str_opt("creatorAvatarUrl")
        .or_else(|| it.str_opt("avatarUrl"))
        .unwrap_or("");
    let raw_thumb = it
        .str_opt("thumbnailUrl")
        .map(resolve_tone_sharing_url)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if kind == "pack" && it.str_opt("thumbnailAssetId").is_some_and(|s| !s.is_empty()) {
                format!("{TONE_SHARING_API}/packs/{id}/thumbnail")
            } else {
                String::new()
            }
        });
    Some(CommunityItem {
        id,
        kind: kind.to_string(),
        item_type,
        title: it
            .str_opt("title")
            .or_else(|| it.str_opt("name"))
            .unwrap_or(tr("common.untitled"))
            .to_string(),
        description: it.str_or("description", "").to_string(),
        creator_name: it
            .str_opt("creatorDisplayName")
            .or_else(|| it.str_opt("creatorName"))
            .or_else(|| it.str_opt("author"))
            .unwrap_or(tr("app.community"))
            .to_string(),
        creator_handle: it
            .str_opt("creatorProfileHandle")
            .or_else(|| it.str_opt("creatorHandle"))
            .or_else(|| it.str_opt("profileHandle"))
            .unwrap_or("")
            .to_string(),
        creator_avatar_url: resolve_tone_sharing_url(raw_avatar),
        creator_bio: it.str_or("creatorBio", "").trim().to_string(),
        downloads: it
            .get("downloadCount")
            .or_else(|| it.get("downloadsCount"))
            .or_else(|| it.get("downloads"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        favorites: it
            .get("favoriteCount")
            .or_else(|| it.get("favoritesCount"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        rating: it
            .get("averageRating")
            .or_else(|| it.get("rating"))
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0),
        rating_count: it.i64_or("ratingCount", 0),
        tags: it.str_vec("tags"),
        thumbnail_url: raw_thumb,
        archive_url: it.str_or("archiveUrl", "").to_string(),
        // A feed entry is not an install record; whether it is installed is
        // worked out as the card is drawn (InstalledToneSharing).
        installed: false,
        preset_count: it
            .get("itemCount")
            .or_else(|| it.get("presetCount"))
            .and_then(|x| x.as_u64())
            .map(|n| n as usize)
            .or_else(|| it.get("items").and_then(|x| x.as_array()).map(|a| a.len()))
            .unwrap_or(0),
        moderation_status: it.str_or("moderationStatus", "").to_string(),
        moderation_note: it
            .get("moderationNote")
            .and_then(|n| n.str_opt("notes"))
            .unwrap_or("")
            .trim()
            .to_string(),
        featured: it.bool_or("featured", false),
    })
}

pub(super) fn parse_t3k_row_tones(body_text: &str, exclude_tid: &str) -> Option<Vec<Tone3000Tone>> {
    let val = serde_json::from_str::<Value>(body_text).ok()?;
    let arr = val
        .get("data")
        .or_else(|| val.get("tones"))
        .or_else(|| val.get("results"))
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array())?;
    Some(
        arr.iter()
            .filter_map(parse_tone3000_tone)
            .filter(|t| t.id != exclude_tid)
            .take(12)
            .collect(),
    )
}
