//! Practice Tool projects: a named track + its loops + Volume/Balance/Speed/Pitch/EQ (and,
//! optionally, the selected preset), kept in the shared `practiceTool.projects` app setting in
//! the same shape the WebView's `practiceTool/projects.ts` reads and writes, so a project saved
//! in either UI recalls in the other.

mod links;
mod tabs;

pub use links::*;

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

pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub has_preset: bool,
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
            self.apply_practice_project(&proj, !with_preset);
        } else {
            self.client.ext.practice_load_failed = false;
            self.proto.send("loadPracticeToolFile", json!({ "path": path }));
            self.pt_pending_project = Some(proj);
            self.pt_pending_by_itself = !with_preset;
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
            self.apply_practice_project(&proj, self.pt_pending_by_itself);
        }

        if std::mem::take(&mut self.client.ext.practice.tab_opened) {
            self.jam_ui.tab_closed = false;
            self.save_project_tab();
        }
    }

    /// `by_itself`: nobody picked the project, so the track keeps the loops marked since it was
    /// saved, if it has any.
    fn apply_practice_project(&mut self, proj: &Value, by_itself: bool) {
        let n = |k: &str, d: f64| {
            proj.get(k)
                .and_then(|x| x.as_f64())
                .filter(|x| x.is_finite())
                .unwrap_or(d)
        };
        let pt = &mut self.client.ext.practice;
        let keep_loops = by_itself && !pt.saved_loops.is_empty();

        if !keep_loops {
            pt.saved_loops.clear();
        }

        let loops = proj.get("loops").and_then(|v| v.as_array()).filter(|_| !keep_loops);

        for lv in loops.into_iter().flatten() {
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
        if !keep_loops {
            self.proto.save_practice_loops(&mut self.client);
        }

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
