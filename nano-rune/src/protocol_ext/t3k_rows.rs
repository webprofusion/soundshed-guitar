//! The rows under a tone's page: more from its creator, and tones like it. Each is asked for once
//! it scrolls into view, and kept for an hour (`tone3000TonePage.ts`, `tone3000TonePageModel.ts`).

use super::*;

/// The posters of a row.
const ROW_SIZE: usize = 12;
/// How many rows are kept.
const KEPT_ROWS: usize = 24;
const KEEP_SECS: u64 = 3600;

/// Tags that say nothing about the sound: formats, architectures, sizes.
const GENERIC_TAGS: [&str; 13] = [
    "nam", "ir", "irs", "a1", "a2", "aida-x", "aidax", "standard", "lite", "feather", "nano", "capture", "captures",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelatedRow {
    Creator,
    Similar,
}

/// One of the two rows of the tone that is open.
#[derive(Clone, Debug, Default)]
pub struct RelatedTones {
    /// What it was asked for; empty until it scrolls into view.
    key: String,
    /// None while the answer is on its way.
    pub tones: Option<Vec<Tone3000Tone>>,
    pub error: String,
}

/// What "Similar tones" looks for, and the gear it is kept to: the tone's make, else its first
/// tag that describes a sound.
pub fn similar_search(tone: &Tone3000Tone) -> Option<(String, String)> {
    if let Some(make) = tone.makes.iter().map(|m| m.trim()).find(|m| !m.is_empty()) {
        return Some((make.to_string(), String::new()));
    }

    tone.tags
        .iter()
        .map(|t| t.trim())
        .find(|t| !t.is_empty() && !GENERIC_TAGS.contains(&t.to_lowercase().as_str()))
        .map(|tag| {
            let gear = if tone.gear == "amp-cab" { "full-rig" } else { &tone.gear };
            (tag.to_string(), gear.to_string())
        })
}

/// What a row is kept under, and the search that fills it. None when the tone has nothing to ask by.
fn request(api: &str, tone: &Tone3000Tone, row: RelatedRow) -> Option<(String, String)> {
    let base = format!(
        "{api}/tones/search?page=1&page_size={}&sort=downloads-all-time",
        ROW_SIZE + 1
    );

    match row {
        RelatedRow::Creator => {
            let creator = tone.creator.trim().trim_start_matches('@');
            (!creator.is_empty() && !creator.eq_ignore_ascii_case("Tone3000")).then(|| {
                (
                    format!("creator:{}", creator.to_lowercase()),
                    format!("{base}&creators={}", url_encode(creator)),
                )
            })
        }
        RelatedRow::Similar => similar_search(tone).map(|(query, gear)| {
            let mut url = format!("{base}&query={}", url_encode(&query));

            if !gear.is_empty() {
                url.push_str(&format!("&gear={}", url_encode(&gear)));
            }

            (format!("similar:{}|{gear}", query.to_lowercase()), url)
        }),
    }
}

/// Whether a tone has something to ask for the row by.
pub fn has_row(tone: &Tone3000Tone, row: RelatedRow) -> bool {
    request("", tone, row).is_some()
}

impl ProtocolClient {
    /// Fills a row of the open tone, from what is kept when it was asked for within the hour.
    pub fn fetch_tone3000_row(&self, state: &mut ClientState, tone: &Tone3000Tone, row: RelatedRow) {
        let Some((key, url)) = request(&tone3000_api(&state.ext), tone, row) else {
            return;
        };
        let shown = &mut state.ext.t3k_related[row as usize];

        if shown.key == key && shown.error.is_empty() {
            return;
        }

        *shown = RelatedTones {
            key: key.clone(),
            ..Default::default()
        };

        if let Some((at, tones)) = state.ext.t3k_row_cache.get(&key)
            && at.elapsed().as_secs() < KEEP_SECS
        {
            shown.tones = Some(tones.clone());
            return;
        }

        self.http_get(&format!("t3k-row:{key}"), &url, "{}", false);
    }
}

/// The answer to a row's search.
pub(super) fn row_arrived(state: &mut ClientState, key: &str, status: i64, body: &str, err: &str) {
    let tones = (200..300)
        .contains(&status)
        .then(|| parse_t3k_row_tones(body))
        .flatten();
    let ext = &mut state.ext;

    if let Some(tones) = &tones {
        if ext.t3k_row_cache.len() >= KEPT_ROWS
            && let Some(oldest) = ext
                .t3k_row_cache
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(key, _)| key.clone())
        {
            ext.t3k_row_cache.remove(&oldest);
        }

        ext.t3k_row_cache
            .insert(key.to_string(), (std::time::Instant::now(), tones.clone()));
    }

    for row in ext.t3k_related.iter_mut().filter(|r| r.key == key) {
        match &tones {
            Some(tones) => row.tones = Some(tones.clone()),
            None => {
                row.error = if err.is_empty() {
                    tr_args("common.tone3000Answered", &[("status", &status)])
                } else {
                    err.to_string()
                }
            }
        }
    }
}

/// The row's tones but the one that is open.
pub fn others<'a>(tones: &'a [Tone3000Tone], open: &str) -> Vec<&'a Tone3000Tone> {
    tones.iter().filter(|t| t.id != open).take(ROW_SIZE).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(makes: &[&str], tags: &[&str], gear: &str) -> Tone3000Tone {
        Tone3000Tone {
            creator: "@Ann".into(),
            makes: makes.iter().map(|m| m.to_string()).collect(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            gear: gear.into(),
            ..Default::default()
        }
    }

    #[test]
    fn similar_tones_are_found_by_make_then_by_a_tag_about_the_sound() {
        let of = |t: &Tone3000Tone| similar_search(t).map(|(q, g)| format!("{q}/{g}"));
        assert_eq!(
            of(&tone(&["Marshall"], &["crunch"], "amp")).as_deref(),
            Some("Marshall/")
        );
        assert_eq!(
            of(&tone(&[], &["NAM", "a2", "crunch"], "amp-cab")).as_deref(),
            Some("crunch/full-rig")
        );
        assert_eq!(of(&tone(&[], &["nam"], "amp")), None);
    }

    #[test]
    fn a_row_is_kept_whoever_asks() {
        let key = |t: &Tone3000Tone| request("", t, RelatedRow::Creator).unwrap().0;
        assert_eq!(key(&tone(&[], &[], "amp")), "creator:ann");
        let mut state = ClientState::default();
        state.ext.t3k_related[0].key = "creator:ann".into();
        row_arrived(
            &mut state,
            "creator:ann",
            200,
            r#"{"data":[{"id":1,"title":"A"},{"id":2,"title":"B"}]}"#,
            "",
        );
        assert!(state.ext.t3k_row_cache.contains_key("creator:ann"));
        let tones = state.ext.t3k_related[0].tones.clone().unwrap();
        assert_eq!(
            others(&tones, "1").iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["2"]
        );
    }

    #[test]
    fn a_failed_row_says_so_and_is_not_kept() {
        let mut state = ClientState::default();
        state.ext.t3k_related[1].key = "similar:x|".into();
        row_arrived(&mut state, "similar:x|", 500, "", "");
        assert!(!state.ext.t3k_related[1].error.is_empty());
        assert!(state.ext.t3k_row_cache.is_empty());
    }
}
