//! "Identify on Tone3000": what a model or IR is there, found by the hash of its content
//! (`tone3000ContentHash.ts`, `resourceBrowser/folderTone3000.ts`). Runs a step at each poll.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use super::row::{LibRow, norm_path};
use super::{Surface, listing};
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model_ext::{T3kLookup, Tone3000Model, Tone3000Tone, tone3000_import_request};

/// How many files one press looks up; the rest wait for the next.
pub const BATCH: usize = 50;
const HASH_WAIT: Duration = Duration::from_secs(30);
const REPLY_WAIT: Duration = Duration::from_secs(45);

#[derive(Default)]
pub struct Identify {
    job: Option<Job>,
    /// Files looked up already, found or not: a batch does not ask about them again.
    looked_up: HashSet<String>,
    requests: usize,
}

struct Job {
    rows: VecDeque<LibRow>,
    batch: bool,
    remaining: usize,
    found: usize,
    looked: usize,
    tones: HashMap<String, Option<Tone3000Tone>>,
    stage: Stage,
    since: Instant,
}

enum Stage {
    Next,
    Hash,
    Models {
        hash: String,
        request: String,
    },
    Tone {
        hash: String,
        /// The models still to try, the first the one whose tone is being asked for.
        models: VecDeque<(Tone3000Model, String)>,
        others: usize,
        request: String,
    },
}

impl Identify {
    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }
}

/// "nam-content-v1:" or "ir-content-v1:" and 64 hexadecimal digits.
pub fn is_content_hash(text: &str) -> bool {
    text.strip_prefix("nam-content-v1:")
        .or_else(|| text.strip_prefix("ir-content-v1:"))
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// Whether its details offer to look a row up.
pub fn can_look_up(row: &LibRow) -> bool {
    if row.origin_is_library {
        return is_content_hash(row.meta("contentHash"))
            && matches!(
                row.meta("provider").to_lowercase().as_str(),
                "" | "local" | "tone3000" | "presetarchive"
            );
    }

    row.is_available() && (row.resource_type == "nam" || row.file_path.to_lowercase().ends_with(".wav"))
}

/// Whether a batch would look a row up: a file that says nothing of its tone and was not tried yet.
pub fn is_wanted(s: &AppState, row: &LibRow) -> bool {
    s.client.ext.feature_enabled("onlineTones")
        && !row.origin_is_library
        && can_look_up(row)
        && row.meta("toneId").is_empty()
        && !s.lib_ui.identify.looked_up.contains(&norm_path(&row.file_path))
}

/// The listed files a batch would look up.
pub fn wanted(s: &AppState, on: Surface) -> Vec<LibRow> {
    let l = listing(s, on);
    l.listed_rows().filter(|r| is_wanted(s, r)).cloned().collect()
}

pub fn start(s: &mut AppState, rows: Vec<LibRow>, batch: bool) {
    if s.lib_ui.identify.is_running() || rows.is_empty() {
        return;
    }

    let remaining = rows.len().saturating_sub(BATCH);
    s.lib_ui.identify.job = Some(Job {
        rows: rows.into_iter().take(BATCH).collect(),
        batch,
        remaining,
        found: 0,
        looked: 0,
        tones: HashMap::new(),
        stage: Stage::Next,
        since: Instant::now(),
    });
}

/// "samples" or "weights": what of the file was compared.
fn compared(row: &LibRow) -> &'static str {
    if row.resource_type == "ir" {
        "samples"
    } else {
        "weights"
    }
}

fn say(s: &mut AppState, title: &str, message: String) {
    s.client.set_toast(format!("{title}. {message}"));
}

fn known_hash(s: &AppState, row: &LibRow) -> Option<String> {
    [row.meta("contentHash"), row.content_hash.as_str()]
        .into_iter()
        .find(|h| is_content_hash(h))
        .map(String::from)
        .or_else(|| s.client.ext.file_hashes.get(&norm_path(&row.file_path)).cloned())
}

/// The models in the order to try them: one of the tone the row names, one whose tone is known
/// already, then as TONE3000 listed them.
fn in_order(
    models: Vec<(Tone3000Model, String)>,
    tone_id: &str,
    tones: &HashMap<String, Option<Tone3000Tone>>,
) -> VecDeque<(Tone3000Model, String)> {
    let first = models
        .iter()
        .position(|m| !tone_id.is_empty() && m.1 == tone_id)
        .or_else(|| models.iter().position(|m| tones.get(&m.1).is_some_and(Option::is_some)))
        .unwrap_or(0);
    let mut queue: VecDeque<_> = models.into();

    if let Some(m) = queue.remove(first) {
        queue.push_front(m);
    }

    queue.retain(|m| !m.1.is_empty());
    queue
}

/// A row's metadata with the match applied: the tone's attribution and ids over what it had, but
/// not over what the engine read from the file itself.
fn matched_metadata(
    existing: &[(String, String)],
    tone: &Tone3000Tone,
    model: &Tone3000Model,
    resource_type: &str,
) -> Map<String, Value> {
    let mut out: Map<String, Value> = existing
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    let found = tone3000_import_request(tone, model, resource_type, "");

    for (k, v) in found["metadata"].as_object().into_iter().flatten() {
        let kept = matches!(k.as_str(), "contentHash" | "architectureVersion") && out.contains_key(k);

        if !kept && v.as_str() != Some("") {
            out.insert(k.clone(), v.clone());
        }
    }

    out.insert("tone3000MatchedBy".into(), "contentHash".into());
    out
}

/// The library's category for a gear, or "" when it has none for it.
fn gear_category(gear: &str) -> &'static str {
    match gear.trim().to_lowercase().as_str() {
        "outboard" | "preamp" => "preamp",
        "pedal" => "pedal",
        "amp" => "amp",
        "full-rig" => "full-rig",
        "cab" => "cab",
        _ => "",
    }
}

fn apply(s: &mut AppState, row: &LibRow, hash: &str, tone: &Tone3000Tone, model: &Tone3000Model) {
    let entry = s
        .client
        .find_library_resource(&row.resource_type, &row.library_id)
        .cloned();

    if !row.origin_is_library {
        let own = [("contentHash".to_string(), hash.to_string())];
        let metadata = matched_metadata(&own, tone, model, &row.resource_type);
        let pairs: Vec<(String, String)> = metadata
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
            .collect();
        let path = norm_path(&row.file_path);
        let idx = &mut s.client.ext.local_index;

        for f in idx.items.iter_mut().chain(&mut idx.listing.files) {
            if norm_path(&f.path) == path {
                f.external = pairs.clone().into();
                f.creator = tone.creator.clone();
                f.image_url = tone.thumbnail_url.clone();
            }
        }

        s.proto.send(
            "saveLocalIndexExternalMetadata",
            json!({ "contentHash": hash, "metadata": metadata }),
        );
    }

    if let Some(e) = entry.filter(|_| !row.library_id.is_empty()) {
        let metadata = matched_metadata(&e.metadata, tone, model, &row.resource_type);
        let gear = gear_category(&tone.gear);
        let category = if row.resource_type == "nam" && !gear.is_empty() {
            gear
        } else {
            &e.category
        };
        s.proto.send(
            "updateLibraryResource",
            json!({
                "resourceType": row.resource_type,
                "resourceId": e.id,
                "name": e.name,
                "category": category,
                "description": e.description,
                "metadata": metadata,
            }),
        );
    }
}

enum Outcome {
    Found {
        title: String,
        creator: String,
        others: usize,
    },
    None,
    Unreadable,
}

/// Ends the look-up of the job's first row.
fn settle(s: &mut AppState, job: &mut Job, outcome: Outcome) {
    let Some(row) = job.rows.pop_front() else { return };
    s.lib_ui.identify.looked_up.insert(norm_path(&row.file_path));
    job.looked += 1;
    job.found += usize::from(matches!(outcome, Outcome::Found { .. }));
    job.stage = Stage::Next;

    if job.batch {
        return;
    }

    let what = compared(&row);

    match outcome {
        Outcome::Found { title, creator, others } => {
            let by = if creator.is_empty() {
                String::new()
            } else {
                tr_args("common.by4", &[("username", &creator)])
            };
            let more = if others > 0 {
                tr_args("tone3000.otherUploadsShareIt", &[("count", &others)])
            } else {
                String::new()
            };
            say(s, tr("tone3000.foundOnTone3000"), format!("\"{title}\"{by}{more}"));
        }
        Outcome::None => say(
            s,
            tr("tone3000.notOnTone3000"),
            tr_args(
                "tone3000.noTone3000ModelHasThe",
                &[("what", &what), ("name", &row.name)],
            ),
        ),
        Outcome::Unreadable => say(
            s,
            tr("tone3000.couldNotIdentifyOnTone3000"),
            tr_args("tone3000.couldNotBeReadTo", &[("name", &row.name), ("what", &what)]),
        ),
    }
}

/// Moves the look-up on as far as what has come in lets it. The first failure to reach TONE3000
/// ends it: the rest would fail the same way.
pub fn step(s: &mut AppState) {
    let Some(mut job) = s.lib_ui.identify.job.take() else {
        return;
    };

    match advance(s, &mut job) {
        Ok(true) => s.lib_ui.identify.job = Some(job),
        Ok(false) => {
            if job.batch {
                let more = if job.remaining > 0 {
                    tr_args("tone3000.clickAgainForTheNext", &[("count", &job.remaining.min(BATCH))])
                } else {
                    String::new()
                };
                let title = if job.found > 0 {
                    tr("tone3000.detailsFound")
                } else {
                    tr("tone3000.noDetailsFound")
                };
                say(
                    s,
                    title,
                    tr_args(
                        "tone3000.ofFilesMatchedAPublished",
                        &[("found", &job.found), ("count", &job.looked), ("more", &more)],
                    ),
                );
            }
        }
        Err(message) => say(s, tr("tone3000.couldNotIdentifyOnTone3000"), message),
    }
}

/// Whether the job goes on.
fn advance(s: &mut AppState, job: &mut Job) -> Result<bool, String> {
    loop {
        let Some(row) = job.rows.front().cloned() else {
            return Ok(false);
        };
        let late = |after: Duration, job: &Job| job.since.elapsed() > after;

        match &mut job.stage {
            Stage::Next => {
                job.since = Instant::now();

                match known_hash(s, &row) {
                    Some(hash) => ask_models(s, job, hash),
                    None => {
                        s.proto.send(
                            "hashResourceFile",
                            json!({ "path": row.file_path, "resourceType": row.resource_type }),
                        );
                        job.stage = Stage::Hash;
                        return Ok(true);
                    }
                }
            }
            Stage::Hash => match s.client.ext.file_hashes.get(&norm_path(&row.file_path)).cloned() {
                Some(hash) => ask_models(s, job, hash),
                None if late(HASH_WAIT, job) => settle(s, job, Outcome::Unreadable),
                None => return Ok(true),
            },
            Stage::Models { hash, request } => {
                let hash = hash.clone();

                match s.client.ext.t3k_lookups.remove(request) {
                    Some(T3kLookup::Models(models)) => {
                        let others = models.len().saturating_sub(1);
                        let queue = in_order(models, row.meta("toneId"), &job.tones);
                        try_tone(s, job, hash, queue, others, &row);
                    }
                    Some(T3kLookup::Failed(why)) => return Err(why),
                    Some(T3kLookup::Tone(_)) => settle(s, job, Outcome::None),
                    None if late(REPLY_WAIT, job) => return Err(tr("app.anErrorOccurred").to_string()),
                    None => return Ok(true),
                }
            }
            Stage::Tone {
                hash,
                models,
                others,
                request,
            } => {
                let (hash, others) = (hash.clone(), *others);

                match s.client.ext.t3k_lookups.remove(request) {
                    Some(T3kLookup::Tone(tone)) => {
                        let queue = std::mem::take(models);

                        if let Some(m) = queue.front() {
                            job.tones.insert(m.1.clone(), tone.map(|t| *t));
                        }

                        try_tone(s, job, hash, queue, others, &row);
                    }
                    Some(T3kLookup::Failed(why)) => return Err(why),
                    Some(T3kLookup::Models(_)) => settle(s, job, Outcome::None),
                    None if late(REPLY_WAIT, job) => return Err(tr("app.anErrorOccurred").to_string()),
                    None => return Ok(true),
                }
            }
        }
    }
}

fn request_id(s: &mut AppState, kind: &str) -> String {
    s.lib_ui.identify.requests += 1;
    format!("t3k-lookup:{kind}:{}", s.lib_ui.identify.requests)
}

fn ask_models(s: &mut AppState, job: &mut Job, hash: String) {
    if !is_content_hash(&hash) {
        settle(s, job, Outcome::Unreadable);
        return;
    }

    let request = request_id(s, "models");
    s.proto.lookup_tone3000_hash(&s.client, &request, &hash);
    job.since = Instant::now();
    job.stage = Stage::Models { hash, request };
}

/// Takes the first of the models whose tone TONE3000 shows; asks for the tones not seen yet.
fn try_tone(
    s: &mut AppState,
    job: &mut Job,
    hash: String,
    mut models: VecDeque<(Tone3000Model, String)>,
    others: usize,
    row: &LibRow,
) {
    while let Some((model, tone_id)) = models.front().cloned() {
        match job.tones.get(&tone_id).cloned() {
            Some(Some(tone)) => {
                apply(s, row, &hash, &tone, &model);
                settle(
                    s,
                    job,
                    Outcome::Found {
                        title: tone.title,
                        creator: tone.creator,
                        others,
                    },
                );
                return;
            }
            // A private tone: the next upload of the same file may be shown.
            Some(None) => {
                models.pop_front();
            }
            None => {
                let request = request_id(s, "tone");
                s.proto.lookup_tone3000_tone(&s.client, &request, &tone_id);
                job.since = Instant::now();
                job.stage = Stage::Tone {
                    hash,
                    models,
                    others,
                    request,
                };
                return;
            }
        }
    }

    settle(s, job, Outcome::None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, tone: &str) -> (Tone3000Model, String) {
        (
            Tone3000Model {
                id: id.into(),
                name: id.into(),
                ..Default::default()
            },
            tone.into(),
        )
    }

    #[test]
    fn the_rows_own_tone_is_tried_first() {
        let mut tones = HashMap::new();
        tones.insert("8".to_string(), Some(Tone3000Tone::default()));
        tones.insert("7".to_string(), None);
        let models = || vec![model("a", "7"), model("b", "8"), model("c", "9"), model("d", "")];
        let order =
            |tone: &str| -> Vec<String> { in_order(models(), tone, &tones).into_iter().map(|m| m.0.id).collect() };
        assert_eq!(order("9"), ["c", "a", "b"]);
        assert_eq!(order(""), ["b", "a", "c"]);
    }

    #[test]
    fn a_match_keeps_what_the_file_says_of_itself() {
        let own = [
            ("contentHash".to_string(), "h".to_string()),
            ("architectureVersion".to_string(), "A2".to_string()),
            ("gear".to_string(), "pedal".to_string()),
            ("note".to_string(), "mine".to_string()),
        ];
        let tone = Tone3000Tone {
            id: "5".into(),
            title: "Plexi".into(),
            gear: "amp".into(),
            ..Default::default()
        };
        let m = Tone3000Model {
            architecture: "A1".into(),
            ..model("9", "5").0
        };
        let out = matched_metadata(&own, &tone, &m, "nam");
        assert_eq!(
            (out["architectureVersion"].as_str(), out["gear"].as_str()),
            (Some("A2"), Some("amp"))
        );
        assert_eq!(
            (out["note"].as_str(), out["toneId"].as_str()),
            (Some("mine"), Some("5"))
        );
        assert_eq!(out["tone3000MatchedBy"], "contentHash");
        assert!(!out.contains_key("imageUrl"));
    }

    #[test]
    fn only_content_hashes_are_looked_up() {
        assert!(is_content_hash(&format!("nam-content-v1:{}", "0a".repeat(32))));
        assert!(!is_content_hash(&format!("nam-content-v1:{}", "0A".repeat(32))));
        assert!(!is_content_hash("0a0a"));
        let row = LibRow {
            origin_is_library: true,
            metadata: vec![
                ("contentHash".to_string(), format!("ir-content-v1:{}", "1".repeat(64))),
                ("provider".to_string(), "factory".to_string()),
            ]
            .into(),
            ..Default::default()
        };
        assert!(!can_look_up(&row));
    }
}
