//! The last YouTube backing track search, kept in `jam.searchCache`. The WebView reads and writes
//! the same setting (core/ui/ts/jam/state.ts), so a search made in either UI is not sent again by
//! the other: each one costs API quota.
use crate::app_config;
use crate::i18n::{tr, tr_args};
use crate::model_ext::BackingTrackVideo;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct SearchCache {
    pub query: String,
    pub normalized: String,
    pub results: Vec<BackingTrackVideo>,
}

/// The text sent to YouTube: single spaces, and "backing track" added when the words are missing.
pub fn normalize_query(raw: &str) -> String {
    let words: Vec<&str> = raw.split_whitespace().collect();
    let trimmed = words.join(" ");

    if trimmed.is_empty() {
        return String::new();
    }

    let lower = trimmed.to_ascii_lowercase();
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let has_words = lower
        .match_indices("backing track")
        .any(|(at, found)| !lower[..at].ends_with(is_word) && !lower[at + found.len()..].starts_with(is_word));

    if has_words {
        trimmed
    } else {
        tr_args("common.backingTrack2", &[("trimmed", &trimmed)])
    }
}

/// The text key for a refused or failed search. All players share one daily allowance, so a used-up
/// one is the usual reason, and the service's own words for it mean nothing to a player.
pub fn failure_text(status: i64, body: &str) -> &'static str {
    let body = body.to_ascii_lowercase();
    let used_up = status == 429 || (status == 403 && (body.contains("quota") || body.contains("limit")));

    if used_up {
        "jam.searchIsBusy"
    } else {
        "jam.searchDidNotWork"
    }
}

pub fn to_json(query: &str, results: &[BackingTrackVideo]) -> Option<Value> {
    let normalized = normalize_query(query);

    if normalized.is_empty() {
        return None;
    }

    let results: Vec<Value> = results
        .iter()
        .map(|v| {
            json!({
                "videoId": v.video_id,
                "title": v.title,
                "channelTitle": v.channel,
                "thumbnailUrl": v.thumbnail_url,
            })
        })
        .collect();
    Some(json!({ "query": query.trim(), "normalizedQuery": normalized, "results": results }))
}

pub fn read(settings: &BTreeMap<String, Value>) -> Option<SearchCache> {
    let record = settings.get(app_config::JAM_SEARCH_CACHE)?;
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
    let query = text(record, "query").unwrap_or_default().trim().to_string();
    let normalized = normalize_query(&text(record, "normalizedQuery").unwrap_or_default());

    if normalized.is_empty() {
        return None;
    }

    let results = record
        .get("results")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|it| {
                    Some(BackingTrackVideo {
                        video_id: text(it, "videoId")?,
                        title: text(it, "title").unwrap_or_else(|| tr("common.backingTrack").to_string()),
                        channel: text(it, "channelTitle").unwrap_or_default(),
                        thumbnail_url: text(it, "thumbnailUrl").unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(SearchCache {
        query: if query.is_empty() { normalized.clone() } else { query },
        normalized,
        results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video() -> BackingTrackVideo {
        BackingTrackVideo {
            video_id: "abc".into(),
            title: "Blues in A".into(),
            channel: "Jams".into(),
            thumbnail_url: "https://example.test/a.jpg".into(),
        }
    }

    #[test]
    fn a_query_is_normalized_as_the_webview_does() {
        assert_eq!(normalize_query("  slow   blues "), "slow blues backing track");
        assert_eq!(normalize_query("Backing  Track in A"), "Backing Track in A");
        assert_eq!(normalize_query("backing tracks"), "backing tracks backing track");
        assert_eq!(normalize_query("   "), "");
    }

    #[test]
    fn a_failed_search_is_told_in_plain_words() {
        let quota = r#"{"error":{"message":"Quota exceeded for quota metric 'Search Queries'"}}"#;
        assert_eq!(failure_text(403, quota), "jam.searchIsBusy");
        assert_eq!(failure_text(429, ""), "jam.searchIsBusy");
        assert_eq!(
            failure_text(403, r#"{"error":{"message":"API key not valid"}}"#),
            "jam.searchDidNotWork"
        );
        assert_eq!(failure_text(0, ""), "jam.searchDidNotWork");
        assert_eq!(failure_text(500, quota), "jam.searchDidNotWork");
    }

    #[test]
    fn the_stored_search_has_the_webviews_fields() {
        let stored = to_json(" blues ", &[video()]).unwrap();
        assert_eq!(stored["query"], "blues");
        assert_eq!(stored["normalizedQuery"], "blues backing track");
        assert_eq!(stored["results"][0]["channelTitle"], "Jams");

        let settings = BTreeMap::from([(app_config::JAM_SEARCH_CACHE.to_string(), stored)]);
        let cache = read(&settings).unwrap();
        assert_eq!(cache.query, "blues");
        assert_eq!(cache.results[0].channel, "Jams");
        assert!(to_json("  ", &[video()]).is_none());
    }
}
