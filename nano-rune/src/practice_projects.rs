//! Practice Tool projects: a named track + its loops + Volume/Balance/Speed/Pitch/EQ (and,
//! optionally, the selected preset), kept in the shared `practiceTool.projects` app setting in
//! the same shape the WebView's `practiceTool/projects.ts` reads and writes, so a project saved
//! in either UI recalls in the other.

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, PendingPresetAction};
use crate::i18n::{tr, tr_args};
use crate::model_ext::{PracticeLoopItem, PracticeLoopSettings, PracticeToolState, new_practice_loop_id};
use serde_json::{Value, json};

pub const PROJECTS_KEY: &str = app_config::PRACTICE_TOOL_PROJECTS;
pub const LAST_PROJECT_KEY: &str = app_config::PRACTICE_TOOL_LAST_PROJECT_ID;
/// The WebView's MAX_PRACTICE_TOOL_PROJECTS.
pub const MAX_PROJECTS: usize = 200;

/// The EQ fields in the order of the practice EQ's four bands (eq.ts EQ_BAND_KEYS).
const EQ_GAIN_KEYS: [&str; 4] = ["lowGain", "lowMidGain", "highMidGain", "highGain"];
const EQ_FREQ_KEYS: [&str; 4] = ["lowFreq", "lowMidFreq", "highMidFreq", "highFreq"];
const EQ_Q_KEYS: [&str; 4] = ["lowQ", "lowMidQ", "highMidQ", "highQ"];

/// The WebView's MAX_PRACTICE_TOOL_PROJECT_LINKS.
pub const MAX_LINKS: usize = 30;
const MAX_LINK_URL: usize = 2048;
/// The tracks practiceTool.tabs remembers a tab for, as tabState.ts has it.
const MAX_REMEMBERED_TABS: usize = 300;
const MAX_LINK_TITLE: usize = 200;

pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub has_preset: bool,
}

/// One link of a project, as its row shows it.
#[derive(Debug, PartialEq)]
pub struct ProjectLink {
    pub id: String,
    /// The title, or the site's name when it has none.
    pub label: String,
    pub url: String,
}

/// Every stored entry, also ones this UI cannot read: what is written back starts from these.
fn stored(s: &AppState) -> Vec<Value> {
    s.client
        .ext
        .app_settings
        .get(PROJECTS_KEY)
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// An entry with an id, a name, and a track or a video to play along with (parsePracticeToolProject).
fn is_project(p: &Value) -> bool {
    !str_of(p, "id").is_empty()
        && !str_of(p, "name").trim().is_empty()
        && (!str_of(p, "filePath").is_empty() || !video_id(p).is_empty())
}

fn video_id(p: &Value) -> &str {
    p.get("youtube").map_or("", |y| str_of(y, "videoId"))
}

fn find(s: &AppState, id: &str) -> Option<Value> {
    stored(s).into_iter().find(|p| is_project(p) && str_of(p, "id") == id)
}

fn is_named(p: &Value, name: &str) -> bool {
    is_project(p) && str_of(p, "name").trim().to_lowercase() == name.trim().to_lowercase()
}

/// The saved project called `name`, whatever its capitals: its own spelling of the name.
pub fn existing_name(s: &AppState, name: &str) -> Option<String> {
    stored(s)
        .iter()
        .find(|p| is_named(p, name))
        .map(|p| str_of(p, "name").trim().to_string())
}

/// Saved projects for the bar's picker, the one saved last first.
pub fn list(s: &AppState) -> Vec<ProjectSummary> {
    let mut projects: Vec<Value> = stored(s).into_iter().filter(is_project).collect();
    let saved_at = |p: &Value| p.get("savedAt").and_then(|x| x.as_f64()).unwrap_or(0.0);
    projects.sort_by(|a, b| saved_at(b).total_cmp(&saved_at(a)));
    projects
        .iter()
        .map(|p| ProjectSummary {
            id: str_of(p, "id").to_string(),
            name: str_of(p, "name").trim().to_string(),
            has_preset: !str_of(p, "presetId").is_empty(),
        })
        .collect()
}

/// A path the engine can open again; a track dropped into the WebView left only its name.
fn can_reopen(path: &str) -> bool {
    let p = path.trim();
    let drive = p.as_bytes();
    p.starts_with('/')
        || p.starts_with("\\\\")
        || (drive.len() > 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':' && matches!(drive[2], b'\\' | b'/'))
}

fn file_title(p: &Value) -> String {
    let title = str_of(p, "fileTitle");

    if title.is_empty() {
        file_name(str_of(p, "filePath")).to_string()
    } else {
        title.to_string()
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or("")
}

/// The line under the project bar: what the picked project brings back, or what to do.
pub fn hint(s: &AppState) -> String {
    let Some(p) = find(s, &s.pt_project_sel) else {
        return if stored(s).iter().any(is_project) {
            tr("practice.pickASavedProjectTo")
        } else if s.client.ext.practice.file_path.is_empty() {
            tr("practice.loadATrackToSave")
        } else {
            tr("practice.saveTheLoadedTrackIts")
        }
        .to_string();
    };
    let path = str_of(&p, "filePath");
    let mut parts = vec![if path.is_empty() {
        let title = p.get("youtube").map_or("", |y| str_of(y, "title"));
        let shown = if title.is_empty() { video_id(&p) } else { title };
        tr_args("practice.youtube", &[("videoId", &shown)])
    } else {
        let loops = p.get("loops").and_then(|v| v.as_array()).map_or(0, |a| a.len());
        tr_args("practice.loops", &[("fileTitle", &file_title(&p)), ("count", &loops)])
    }];

    if let Some(tab) = p.get("tab").filter(|t| !str_of(t, "tabId").is_empty()) {
        parts.push(tr_args("practice.tab", &[("fileName", &str_of(tab, "fileName"))]));
    }

    if !str_of(&p, "presetName").is_empty() {
        parts.push(tr_args("practice.preset", &[("presetName", &str_of(&p, "presetName"))]));
    }

    let line = parts.join(" · ");

    if !path.is_empty() && !can_reopen(path) && !same_path(path, &s.client.ext.practice.file_path) {
        tr_args("practice.thisTrackWasDraggedIn", &[("parts", &line)])
    } else {
        line
    }
}

pub fn selected_project_name(s: &AppState) -> Option<String> {
    find(s, &s.pt_project_sel).map(|p| str_of(&p, "name").trim().to_string())
}

/// Turns what was typed or pasted into a web address, or none when it cannot be one. A bare
/// "example.com/page" gets https:// in front; only http and https are opened.
pub fn normalize_link_url(typed: &str) -> Option<String> {
    let t = typed.trim();

    if t.is_empty() || t.len() > MAX_LINK_URL || t.chars().any(char::is_whitespace) {
        return None;
    }

    let scheme_end = t.find(':').filter(|i| {
        let scheme = &t[..*i];
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    });

    let (scheme, rest) = match scheme_end {
        Some(i) => (t[..i].to_ascii_lowercase(), t[i + 1..].trim_start_matches('/')),
        None => ("https".to_string(), t.trim_start_matches('/')),
    };

    if scheme != "https" && scheme != "http" {
        return None;
    }

    let url = format!("{scheme}://{rest}");
    let host = link_host(&url);
    let valid = host.contains('.')
        && !host.starts_with('.')
        && !host.contains(|c: char| c.is_control() || "<>\"^`{|}%\\".contains(c));
    valid.then_some(url)
}

/// The site of a web address, without user, port and "www.".
fn link_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host)
}

/// Links stored on the currently selected practice project (`practiceTool.projects[].links`).
pub fn selected_project_links(s: &AppState) -> Vec<ProjectLink> {
    let Some(p) = find(s, &s.pt_project_sel) else {
        return Vec::new();
    };
    p.get("links")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let url = normalize_link_url(str_of(v, "url"))?;
            let title = str_of(v, "title").trim();
            Some(ProjectLink {
                id: str_of(v, "id").to_string(),
                label: if title.is_empty() { link_host(&url) } else { title }.to_string(),
                url,
            })
        })
        .collect()
}

fn eq_json(pt: &PracticeToolState) -> Value {
    let mut params = serde_json::Map::new();

    for i in 0..4 {
        params.insert(EQ_GAIN_KEYS[i].into(), json!(pt.eq_bands_db[i]));
        params.insert(EQ_FREQ_KEYS[i].into(), json!(pt.eq_freqs[i]));
        params.insert(EQ_Q_KEYS[i].into(), json!(pt.eq_qs[i]));
    }

    params.insert("lowShape".into(), json!(pt.eq_low_shape));
    params.insert("highShape".into(), json!(pt.eq_high_shape));
    json!({ "enabled": pt.eq_enabled, "params": params })
}

fn same_path(a: &str, b: &str) -> bool {
    !a.is_empty() && a.trim().eq_ignore_ascii_case(b.trim())
}

fn new_id(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}-{nanos:x}")
}

fn set(p: &mut Value, key: &str, value: Option<Value>) {
    if let Some(o) = p.as_object_mut() {
        match value {
            Some(v) => {
                o.insert(key.to_string(), v);
            }
            None => {
                o.remove(key);
            }
        }
    }
}

impl AppState {
    /// The bar's Save, which asks before it replaces a project of the same name.
    pub fn request_save_practice_project(&mut self) {
        self.finish_practice_loop_edit();
        let name = self.pt_project_name.text.trim().to_string();

        match existing_name(self, &name) {
            Some(existing) if !name.is_empty() && !self.client.ext.practice.file_path.is_empty() => self.ask_confirm(
                tr("practice.overwriteProject"),
                tr_args("practice.overwriteTheSavedProject", &[("name", &existing)]),
                tr("common.replace2"),
                ConfirmAction::OverwritePracticeProject,
            ),
            _ => self.save_practice_project(),
        }
    }

    /// Stores the loaded track as the named project. One of the same name is updated in place:
    /// what this UI does not capture (its links, video, tab sync points, anything newer) stays.
    pub fn save_practice_project(&mut self) {
        let name = self.pt_project_name.text.trim().to_string();

        if self.client.ext.practice.file_path.is_empty() {
            self.client.set_toast(tr("practice.loadATrackFirst"));
            return;
        }

        if name.is_empty() {
            self.client.set_toast(tr("practice.nameTheProjectFirst"));
            return;
        }

        let mut projects = stored(self);
        let existing = projects.iter().position(|p| is_named(p, &name));

        if existing.is_none() && projects.len() >= MAX_PROJECTS {
            self.client
                .set_toast(tr_args("practice.projectLimitReached", &[("max", &MAX_PROJECTS)]));
            return;
        }

        let pt = &self.client.ext.practice;
        // Under a new name it is a copy of the picked project, whose video goes with its track.
        let picked = projects
            .iter()
            .find(|p| str_of(p, "id") == self.pt_project_sel && same_path(str_of(p, "filePath"), &pt.file_path));

        let mut proj = match existing {
            Some(i) => projects[i].clone(),
            None => {
                let mut p = json!({ "id": new_id("ptproj") });
                set(&mut p, "youtube", picked.and_then(|p| p.get("youtube")).cloned());
                p
            }
        };

        let tab = self.captured_tab(proj.get("tab").or(picked.and_then(|p| p.get("tab"))));
        let title = if pt.title.is_empty() {
            file_name(&pt.file_path)
        } else {
            &pt.title
        };
        let loops: Vec<Value> = pt
            .saved_loops
            .iter()
            .map(|l| {
                let mut v = json!({ "id": l.id, "name": l.name, "startSec": l.start_sec, "endSec": l.end_sec });

                if let Some(st) = &l.settings {
                    v["settings"] = st.to_json();
                }

                v
            })
            .collect();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        for (key, value) in [
            ("name", json!(name)),
            ("filePath", json!(pt.file_path)),
            ("fileTitle", json!(title)),
            ("durationSec", json!(pt.duration_sec)),
            ("loops", json!(loops)),
            ("activeLoopId", json!(pt.active_loop().map(|l| &l.id))),
            ("gain", json!(pt.gain)),
            ("balance", json!(pt.balance)),
            ("speed", json!(pt.speed)),
            ("pitchSemitones", json!(pt.pitch_st)),
            ("eq", eq_json(pt)),
            ("savedAt", json!(now)),
        ] {
            set(&mut proj, key, Some(value));
        }

        set(&mut proj, "tab", tab);

        let preset_id = &self.client.active_preset_id;
        let keeps_its_own = self
            .pt_opened_without_preset
            .as_ref()
            .is_some_and(|(project, preset)| project == str_of(&proj, "id") && preset == preset_id)
            && !str_of(&proj, "presetId").is_empty();

        if !self.pt_project_include_preset {
            set(&mut proj, "presetId", None);
            set(&mut proj, "presetName", None);
        } else if !preset_id.is_empty() && !keeps_its_own {
            let name = self.client.find_preset_summary(preset_id).map(|p| json!(p.name));
            set(&mut proj, "presetId", Some(json!(preset_id)));
            set(&mut proj, "presetName", name);
        }

        let id = str_of(&proj, "id").to_string();

        match existing {
            Some(i) => projects[i] = proj,
            None => projects.push(proj),
        }

        self.write_practice_projects(projects);
        self.set_last_practice_project(&id);
        self.pt_project_sel = id;
        let done = if existing.is_some() {
            "practice.projectUpdated"
        } else {
            "practice.projectSaved"
        };
        self.client.set_toast(tr_args(done, &[("name", &name)]));
    }

    /// The tablature a project keeps: the open one, with the sync points already stored for it.
    /// With none open, the one it had, unless the user closed it.
    fn captured_tab(&self, saved: Option<&Value>) -> Option<Value> {
        let pt = &self.client.ext.practice;

        if pt.tab_id.is_empty() {
            return saved.filter(|_| !self.jam_ui.tab_closed).cloned();
        }

        let mut tab = [saved, self.remembered_tab()]
            .into_iter()
            .flatten()
            .find(|t| str_of(t, "tabId") == pt.tab_id)
            .cloned()
            .unwrap_or_else(|| json!({ "syncPoints": [] }));
        set(&mut tab, "tabId", Some(json!(pt.tab_id)));
        set(&mut tab, "fileName", Some(json!(pt.tab_file_name)));
        set(&mut tab, "trackIndex", Some(json!(pt.tab_track_idx)));
        Some(tab)
    }

    /// Keeps the open tablature with its track and the picked project straight away, so opening
    /// either again brings back the one last used with it. Everything else about a project waits
    /// for Save, and its tab too while another track is loaded than the project's.
    pub fn save_project_tab(&mut self) {
        self.store_practice_tab(None);
    }

    /// The open score's sync points as edited on the page that shows it.
    pub fn set_practice_tab_points(&mut self, points: Value) {
        if !self.client.ext.practice.tab_id.is_empty() {
            self.store_practice_tab(Some(points));
        }
    }

    fn picked_project_index(&self, projects: &[Value]) -> Option<usize> {
        let track = &self.client.ext.practice.file_path;
        projects.iter().position(|p| {
            is_project(p) && str_of(p, "id") == self.pt_project_sel && same_path(str_of(p, "filePath"), track)
        })
    }

    fn store_practice_tab(&mut self, points: Option<Value>) {
        let mut projects = stored(self);
        let picked = self.picked_project_index(&projects);
        let mut tab = self.captured_tab(picked.and_then(|i| projects[i].get("tab")));

        if let (Some(tab), Some(points)) = (tab.as_mut(), points) {
            set(tab, "syncPoints", Some(points));
        }

        if let Some(i) = picked
            && projects[i].get("tab") != tab.as_ref()
        {
            set(&mut projects[i], "tab", tab.clone());
            self.write_practice_projects(projects);
        }

        self.remember_practice_tab(tab);
        self.refresh_practice_tab_points();
    }

    /// Keeps the open tab against the loaded track, or forgets the one the user closed.
    fn remember_practice_tab(&mut self, tab: Option<Value>) {
        let pt = &self.client.ext.practice;
        let track = pt.file_path.trim().to_lowercase();

        if track.is_empty() || (pt.tab_id.is_empty() && !self.jam_ui.tab_closed) {
            return;
        }

        let key = format!("track:{track}");
        let mut tabs = self
            .client
            .ext
            .app_settings
            .get(app_config::PRACTICE_TOOL_TABS)
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();

        if tabs.get(&key) == tab.as_ref() {
            return;
        }

        tabs.remove(&key);

        if let Some(tab) = tab {
            while tabs.len() >= MAX_REMEMBERED_TABS {
                let Some(first) = tabs.keys().next().cloned() else {
                    break;
                };
                tabs.remove(&first);
            }

            tabs.insert(key, tab);
        }

        self.proto
            .set_app_setting(&mut self.client, app_config::PRACTICE_TOOL_TABS, Value::Object(tabs));
    }

    /// Reads the open score's sync points: those of the picked project, else of the track.
    pub fn refresh_practice_tab_points(&mut self) {
        let points = if self.client.ext.practice.tab_id.is_empty() {
            Value::Null
        } else {
            let projects = stored(self);
            let picked = self.picked_project_index(&projects);
            self.captured_tab(picked.and_then(|i| projects[i].get("tab")))
                .and_then(|t| t.get("syncPoints").filter(|v| v.is_array()).cloned())
                .unwrap_or_else(|| json!([]))
        };
        self.practice_tab_sync.points = points;
    }

    /// The tab last used with the track just loaded, by the WebView's rule (restoreForReference):
    /// one synced to another track is of another song, and one not synced yet was opened for
    /// whatever comes next.
    fn restore_tab_for_track(&mut self) {
        let remembered = self.remembered_tab().cloned();
        let synced = self.practice_tab_sync.points.as_array().is_some_and(|p| !p.is_empty());

        if let Some(tab) = remembered {
            self.open_project_tab(&json!({ "tab": tab }));
        } else if synced || self.client.ext.practice.tab_wanted_track.is_some() {
            self.open_project_tab(&Value::Null);
        } else if !self.client.ext.practice.tab_id.is_empty() {
            self.save_project_tab();
        }
    }

    /// What the loaded track remembers of the tab last used with it.
    fn remembered_tab(&self) -> Option<&Value> {
        let track = self.client.ext.practice.file_path.trim().to_lowercase();
        self.client
            .ext
            .app_settings
            .get(app_config::PRACTICE_TOOL_TABS)
            .and_then(|v| v.get(format!("track:{track}")))
            .filter(|t| t.is_object())
    }

    /// The Tablature tab's Close, which the picked project follows.
    pub fn close_practice_tab(&mut self) {
        self.jam_ui.tab_closed = true;
        self.clear_practice_tab();
        self.save_project_tab();
    }

    /// The Tablature tab's part picker, which the picked project follows.
    pub fn choose_practice_tab_track(&mut self, track: usize) {
        self.client.ext.practice.tab_track_idx = track;
        self.save_project_tab();
    }

    fn write_practice_projects(&mut self, projects: Vec<Value>) {
        self.proto
            .set_app_setting(&mut self.client, PROJECTS_KEY, Value::Array(projects));
    }

    fn set_last_practice_project(&mut self, id: &str) {
        self.proto
            .set_app_setting(&mut self.client, LAST_PROJECT_KEY, json!(id));
    }

    pub fn delete_practice_project(&mut self, id: &str) {
        let mut projects = stored(self);
        projects.retain(|p| str_of(p, "id") != id);
        self.write_practice_projects(projects);

        if self.client.ext.setting_str(LAST_PROJECT_KEY, "") == id {
            self.set_last_practice_project("");
        }

        if self.pt_project_sel == id {
            self.pt_project_sel.clear();
        }
    }

    /// Whether the project's track can be opened without the user (maybeAutoLoadLastPracticeToolProject).
    pub fn can_recall_practice_project(&self, id: &str) -> bool {
        find(self, id).is_some_and(|p| str_of(&p, "filePath").is_empty() || can_reopen(str_of(&p, "filePath")))
    }

    /// Picking a project: open its track (unless it is the loaded one) and apply the rest once
    /// the engine reports the file loaded, as the WebView's pending recall does.
    pub fn recall_practice_project(&mut self, id: &str) {
        self.open_practice_project(id, true);
    }

    /// The last project, on the first visit. Nobody asked for its preset, so the one being
    /// played stays.
    pub fn reopen_practice_project(&mut self, id: &str) {
        self.open_practice_project(id, false);
    }

    fn open_practice_project(&mut self, id: &str, with_preset: bool) {
        let Some(proj) = find(self, id) else {
            return;
        };
        let path = str_of(&proj, "filePath").to_string();
        let preset_id = str_of(&proj, "presetId").to_string();
        let loaded = same_path(&path, &self.client.ext.practice.file_path);
        self.pt_project_sel = id.to_string();
        self.pt_project_name = crate::text_field::TextEdit::new(str_of(&proj, "name").trim());
        self.pt_project_include_preset = !preset_id.is_empty();
        self.pt_opened_without_preset = None;

        if !path.is_empty() && !loaded && !can_reopen(&path) {
            self.client.set_toast(format!(
                "{}: {}",
                tr("practice.trackFileUnavailable"),
                tr_args("practice.wasDraggedInSoOnly", &[("fileTitle", &file_title(&proj))])
            ));
            return;
        }

        // The active preset is left alone: loading it again would undo the edits made since.
        if !preset_id.is_empty() && preset_id != self.client.active_preset_id {
            if with_preset {
                self.request_preset_action(PendingPresetAction::LoadPreset(preset_id));
            } else {
                self.pt_opened_without_preset = Some((id.to_string(), self.client.active_preset_id.clone()));
            }
        }

        self.set_last_practice_project(id);

        if path.is_empty() {
            self.open_project_tab(&proj);
        } else if loaded {
            self.apply_practice_project(&proj);
        } else {
            self.client.ext.practice_load_failed = false;
            self.proto.send("loadPracticeToolFile", json!({ "path": path }));
            self.pt_pending_project = Some(proj);
        }
    }

    /// Opens the tablature a project was saved with, or closes the one that is open.
    fn open_project_tab(&mut self, proj: &Value) {
        let tab = proj.get("tab").filter(|t| !str_of(t, "tabId").is_empty());
        let track = tab
            .and_then(|t| t.get("trackIndex"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as usize;
        let id = tab.map_or("", |t| str_of(t, "tabId"));
        self.jam_ui.tab_closed = false;
        let pt = &mut self.client.ext.practice;

        if !id.is_empty() && pt.tab_id == id && !pt.tab_data_base64.is_empty() {
            pt.tab_track_idx = track;
            self.refresh_practice_tab_points();
            return;
        }

        self.clear_practice_tab();

        if !id.is_empty() {
            self.client.ext.practice.tab_wanted_track = Some(track);
            self.proto.send("requestPracticeToolTab", json!({ "id": id }));
        }
    }

    pub fn clear_practice_tab(&mut self) {
        let pt = &mut self.client.ext.practice;
        pt.tab_id.clear();
        pt.tab_file_name.clear();
        pt.tab_data_base64.clear();
        pt.tab_data_len = 0;
        pt.tab_tracks.clear();
        pt.tab_track_idx = 0;
        pt.tab_wanted_track = None;
        pt.tab_error.clear();
        self.practice_tab_sync.viewport = None;
        self.practice_tab_sync.points = Value::Null;
        self.sync_practice_tab_bounds();
    }

    /// The Links tab's Add: takes the two fields, and says what is wrong with an address it refuses.
    pub fn add_practice_project_link(&mut self) {
        let typed = self.jam_practice_link_url.text.trim().to_string();

        if typed.is_empty() {
            return;
        }

        let mut projects = stored(self);
        let selected = projects
            .iter_mut()
            .find(|p| is_project(p) && str_of(p, "id") == self.pt_project_sel);
        let Some(proj) = selected.and_then(|p| p.as_object_mut()) else {
            return;
        };
        let Some(url) = normalize_link_url(&typed) else {
            self.client.set_toast(format!(
                "{}: {}",
                tr("practice.notAWebAddress"),
                tr("practice.pasteALinkThatStarts")
            ));
            return;
        };

        if !proj.get("links").is_some_and(|v| v.is_array()) {
            proj.insert("links".into(), json!([]));
        }

        if let Some(links) = proj["links"].as_array_mut() {
            if links.len() >= MAX_LINKS {
                self.client.set_toast(format!(
                    "{}: {}",
                    tr("practice.tooManyLinks"),
                    tr_args("practice.aProjectCanKeepLinks", &[("value", &MAX_LINKS)])
                ));
                return;
            }

            let title: String = self
                .jam_practice_link_title
                .text
                .trim()
                .chars()
                .take(MAX_LINK_TITLE)
                .collect();
            links.push(json!({ "id": new_id("ptlink"), "title": title, "url": url }));
        }

        self.write_practice_projects(projects);
        self.jam_practice_link_title = crate::text_field::TextEdit::new("");
        self.jam_practice_link_url = crate::text_field::TextEdit::new("");
    }

    pub fn remove_practice_project_link(&mut self, link_id: &str) {
        let mut projects = stored(self);
        let selected = projects
            .iter_mut()
            .find(|p| is_project(p) && str_of(p, "id") == self.pt_project_sel);
        let Some(proj) = selected else {
            return;
        };

        if let Some(links) = proj.get_mut("links").and_then(|v| v.as_array_mut()) {
            links.retain(|v| str_of(v, "id") != link_id);

            if links.is_empty() {
                set(proj, "links", None);
            }

            self.write_practice_projects(projects);
        }
    }

    /// Called every poll: applies a pending recall once its track is the loaded one.
    pub fn apply_pending_practice_project(&mut self) {
        if self.client.ext.practice_load_failed {
            self.client.ext.practice_load_failed = false;
            self.pt_pending_project = None;
        }

        // A newly opened track (not a recall) starts a fresh session, suggests its title as the
        // project name and clears the picked project, as suggestPracticeToolProjectName does.
        let generation = self.client.ext.practice.file_generation;

        if generation != self.pt_last_file {
            self.pt_last_file = generation;
            let path = self.client.ext.practice.file_path.clone();

            if !self
                .pt_pending_project
                .as_ref()
                .is_some_and(|p| same_path(str_of(p, "filePath"), &path))
            {
                self.pt_pending_project = None;
                self.pt_project_sel.clear();
                let title = &self.client.ext.practice.title;
                let name = title.rsplit_once('.').map_or(title.as_str(), |(stem, _)| stem).trim();
                self.pt_project_name = crate::text_field::TextEdit::new(name);
                self.reset_practice_session();
                self.restore_tab_for_track();
            }
        }

        let ready = self
            .pt_pending_project
            .as_ref()
            .is_some_and(|p| same_path(str_of(p, "filePath"), &self.client.ext.practice.file_path));

        if ready && let Some(proj) = self.pt_pending_project.take() {
            self.apply_practice_project(&proj);
        }

        if std::mem::take(&mut self.client.ext.practice.tab_opened) {
            self.jam_ui.tab_closed = false;
            self.save_project_tab();
        }
    }

    fn apply_practice_project(&mut self, proj: &Value) {
        let n = |k: &str, d: f64| {
            proj.get(k)
                .and_then(|x| x.as_f64())
                .filter(|x| x.is_finite())
                .unwrap_or(d)
        };
        let pt = &mut self.client.ext.practice;
        pt.saved_loops.clear();

        for lv in proj.get("loops").and_then(|v| v.as_array()).into_iter().flatten() {
            let start = lv.get("startSec").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let end = lv.get("endSec").and_then(|x| x.as_f64()).unwrap_or(0.0);

            if end > start {
                let id = lv
                    .get("id")
                    .and_then(|x| x.as_str())
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| new_practice_loop_id(&pt.saved_loops));
                pt.saved_loops.push(PracticeLoopItem {
                    id,
                    name: lv
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.loop"))
                        .to_string(),
                    start_sec: start,
                    end_sec: end,
                    settings: lv.get("settings").and_then(PracticeLoopSettings::from_json),
                });
            }
        }

        pt.active_loop_idx = None;
        // A project saved before the EQ existed recalls the flat default, as sanitizePracticeToolEq does.
        let eq = proj.get("eq");
        let params = eq.and_then(|e| e.get("params"));
        let p = |k: &str, d: f64| params.and_then(|m| m.get(k)).and_then(|x| x.as_f64()).unwrap_or(d);
        let def = PracticeToolState::default();
        pt.eq_enabled = eq
            .and_then(|e| e.get("enabled"))
            .and_then(|x| x.as_bool())
            .unwrap_or(false);

        for i in 0..4 {
            pt.eq_bands_db[i] = p(EQ_GAIN_KEYS[i], 0.0);
            pt.eq_freqs[i] = p(EQ_FREQ_KEYS[i], def.eq_freqs[i]);
            pt.eq_qs[i] = p(EQ_Q_KEYS[i], def.eq_qs[i]);
        }

        pt.eq_low_shape = p("lowShape", 0.0) as i32;
        pt.eq_high_shape = p("highShape", 0.0) as i32;

        let active_id = str_of(proj, "activeLoopId");
        let active = pt
            .saved_loops
            .iter()
            .position(|l| !active_id.is_empty() && l.id == active_id);
        self.proto.send_practice_eq(&self.client.ext.practice);
        // The recalled set becomes this track's working set (persistLoopsForCurrentFile).
        self.proto.save_practice_loops(&mut self.client);
        self.clear_practice_marks();
        self.apply_practice_faders(&PracticeLoopSettings {
            gain: n("gain", 1.0),
            balance: n("balance", 0.0),
            speed: n("speed", 1.0),
            pitch_semitones: n("pitchSemitones", 0.0),
        });

        match active {
            Some(i) => {
                self.activate_practice_loop(i);
            }
            None => {
                self.let_go_of_practice_loop();
            }
        }

        self.open_project_tab(proj);
    }
}

#[cfg(test)]
mod tests;
