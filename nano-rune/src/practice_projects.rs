//! Practice Tool projects: a named track + its loops + Volume/Balance/Speed/Pitch/EQ (and,
//! optionally, the selected preset), kept in the shared `practiceTool.projects` app setting in
//! the same shape the WebView's `practiceTool/projects.ts` reads and writes, so a project saved
//! in either UI recalls in the other.

use crate::app_config;
use crate::app_state::AppState;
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

fn stored(s: &AppState) -> Vec<Value> {
    s.client
        .ext
        .app_settings
        .get(PROJECTS_KEY)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter(|p| p.get("id").and_then(|x| x.as_str()).is_some_and(|x| !x.is_empty()))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// Saved projects for the bar's picker, in stored order; a `♪` marks one that recalls a preset.
pub fn list(s: &AppState) -> Vec<ProjectSummary> {
    stored(s)
        .iter()
        .map(|p| ProjectSummary {
            id: str_of(p, "id").to_string(),
            name: str_of(p, "name").to_string(),
            has_preset: !str_of(p, "presetId").is_empty(),
        })
        .collect()
}

/// Links stored on the currently selected practice project (`practiceTool.projects[].links`).
pub fn selected_project_links(s: &AppState) -> Vec<(String, String, String)> {
    if s.pt_project_sel.is_empty() {
        return Vec::new();
    }

    stored(s)
        .into_iter()
        .find(|p| str_of(p, "id") == s.pt_project_sel)
        .and_then(|p| p.get("links").and_then(|v| v.as_array()).cloned())
        .map(|arr| {
            arr.into_iter()
                .filter_map(|v| {
                    let url = v.get("url").and_then(|x| x.as_str())?.trim().to_string();

                    if url.is_empty() {
                        return None;
                    }

                    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let title = v
                        .get("title")
                        .and_then(|x| x.as_str())
                        .filter(|t| !t.trim().is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| url.clone());
                    Some((id, title, url))
                })
                .collect()
        })
        .unwrap_or_default()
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

impl AppState {
    /// The bar's Save: stores the loaded track as the named project, replacing a project of the
    /// same name (keeping its links, which are edited on the project, not captured).
    pub fn save_practice_project(&mut self) {
        let pt = &self.client.ext.practice;
        let name = self.pt_project_name.text.trim().to_string();

        if pt.file_path.is_empty() {
            self.client.set_toast(tr("practice.loadATrackFirst"));
            return;
        }

        if name.is_empty() {
            self.client.set_toast(tr("practice.nameTheProjectFirst"));
            return;
        }

        let mut projects = stored(self);
        let existing = projects
            .iter()
            .position(|p| str_of(p, "name").eq_ignore_ascii_case(&name));

        if existing.is_none() && projects.len() >= MAX_PROJECTS {
            self.client
                .set_toast(tr_args("practice.projectLimitReached", &[("max", &MAX_PROJECTS)]));
            return;
        }

        let id = existing
            .map(|i| str_of(&projects[i], "id").to_string())
            .unwrap_or_else(|| {
                format!(
                    "ptproj-{:x}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0)
                )
            });
        let file_title = if pt.title.is_empty() {
            pt.file_path.rsplit(['\\', '/']).next().unwrap_or("").to_string()
        } else {
            pt.title.clone()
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
        let mut proj = json!({
            "id": id,
            "name": name,
            "filePath": pt.file_path,
            "fileTitle": file_title,
            "durationSec": pt.duration_sec,
            "loops": loops,
            "activeLoopId": pt.active_loop_idx.and_then(|i| pt.saved_loops.get(i)).map(|l| Value::String(l.id.clone())).unwrap_or(Value::Null),
            "gain": pt.gain,
            "balance": pt.balance,
            "speed": pt.speed,
            "pitchSemitones": ((pt.pitch_st as f64 + self.pt_pitch_fine) * 10.0).round() / 10.0,
            "eq": eq_json(pt),
            "savedAt": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        });

        if self.pt_project_include_preset && !self.client.active_preset_id.is_empty() {
            let pid = self.client.active_preset_id.clone();
            proj["presetId"] = json!(pid);

            if let Some(ps) = self.client.find_preset_summary(&pid) {
                proj["presetName"] = json!(ps.name);
            }
        }

        match existing {
            Some(i) => {
                if let Some(links) = projects[i].get("links").cloned() {
                    proj["links"] = links;
                }

                projects[i] = proj;
            }
            None => projects.push(proj),
        }

        self.proto
            .set_app_setting(&mut self.client, PROJECTS_KEY, Value::Array(projects));
        self.proto
            .set_app_setting(&mut self.client, LAST_PROJECT_KEY, json!(id));
        self.pt_project_sel = id;
        self.client
            .set_toast(tr_args("practice.savedProject", &[("name", &name)]));
    }

    pub fn delete_practice_project(&mut self, id: &str) {
        let projects: Vec<Value> = stored(self).into_iter().filter(|p| str_of(p, "id") != id).collect();
        self.proto
            .set_app_setting(&mut self.client, PROJECTS_KEY, Value::Array(projects));

        if self.pt_project_sel == id {
            self.pt_project_sel.clear();
            self.proto
                .set_app_setting(&mut self.client, LAST_PROJECT_KEY, json!(""));
        }
    }

    /// Picking a project: open its track (unless it is the loaded one) and apply the rest once
    /// the engine reports the file loaded, as the WebView's pending recall does.
    pub fn recall_practice_project(&mut self, id: &str) {
        let Some(proj) = stored(self).into_iter().find(|p| str_of(p, "id") == id) else {
            return;
        };
        self.pt_project_sel = id.to_string();
        self.pt_project_name = crate::text_field::TextEdit::new(str_of(&proj, "name"));
        self.pt_project_include_preset = !str_of(&proj, "presetId").is_empty();
        self.proto
            .set_app_setting(&mut self.client, LAST_PROJECT_KEY, json!(id));
        let path = str_of(&proj, "filePath").to_string();

        if !str_of(&proj, "presetId").is_empty() {
            self.proto.load_preset(str_of(&proj, "presetId"));
        }

        if same_path(&path, &self.client.ext.practice.file_path) {
            self.apply_practice_project(&proj);
        } else if !path.is_empty() {
            self.client.ext.practice_load_failed = false;
            self.proto.send("loadPracticeToolFile", json!({ "path": path }));
            self.pt_pending_project = Some(proj);
        }
    }

    pub fn add_practice_project_link(&mut self, title: String, url: String) {
        if self.pt_project_sel.is_empty() {
            return;
        }

        let mut projects = stored(self);
        let Some(proj) = projects.iter_mut().find(|p| str_of(p, "id") == self.pt_project_sel) else {
            return;
        };
        let id = format!(
            "ptlink-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        let arr = proj
            .as_object_mut()
            .map(|o| o.entry("links").or_insert_with(|| Value::Array(Vec::new())))
            .and_then(|v| v.as_array_mut());

        if let Some(links) = arr {
            if links.len() >= 30 {
                self.client.set_toast(tr("practice.linkLimitReached30"));
                return;
            }

            links.push(json!({ "id": id, "title": title, "url": url }));
            self.proto
                .set_app_setting(&mut self.client, PROJECTS_KEY, Value::Array(projects));
        }
    }

    pub fn remove_practice_project_link(&mut self, link_id: &str) {
        if self.pt_project_sel.is_empty() {
            return;
        }

        let mut projects = stored(self);
        let Some(proj) = projects.iter_mut().find(|p| str_of(p, "id") == self.pt_project_sel) else {
            return;
        };

        if let Some(links) = proj.get_mut("links").and_then(|v| v.as_array_mut()) {
            links.retain(|v| v.get("id").and_then(|x| x.as_str()) != Some(link_id));
            self.proto
                .set_app_setting(&mut self.client, PROJECTS_KEY, Value::Array(projects));
        }
    }

    /// Called every poll: applies a pending recall once its track is the loaded one.
    pub fn apply_pending_practice_project(&mut self) {
        if self.client.ext.practice_load_failed {
            self.client.ext.practice_load_failed = false;
            self.pt_pending_project = None;
        }

        // A newly opened track (not a recall) suggests its title as the project name and clears
        // the picked project, as suggestPracticeToolProjectName does.
        if self.client.ext.practice.file_path != self.pt_last_file {
            self.pt_last_file = self.client.ext.practice.file_path.clone();

            if let Some(pending) = &self.pt_pending_project {
                if !same_path(str_of(pending, "filePath"), &self.pt_last_file) {
                    self.pt_pending_project = None;
                }
            }

            if self.pt_pending_project.is_none() && !self.pt_last_file.is_empty() {
                let owned = stored(self).iter().any(|p| {
                    str_of(p, "id") == self.pt_project_sel && same_path(str_of(p, "filePath"), &self.pt_last_file)
                });

                if !owned {
                    self.pt_project_sel.clear();
                    self.pt_project_name = crate::text_field::TextEdit::new(&self.client.ext.practice.title);
                }
            }
        }

        let ready = self
            .pt_pending_project
            .as_ref()
            .is_some_and(|p| same_path(str_of(p, "filePath"), &self.client.ext.practice.file_path));

        if ready {
            if let Some(proj) = self.pt_pending_project.take() {
                self.apply_practice_project(&proj);
            }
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

        pt.gain = n("gain", 1.0);
        pt.balance = n("balance", 0.0);
        pt.speed = n("speed", 1.0);
        let raw_pitch = (n("pitchSemitones", 0.0).clamp(-12.0, 12.0) * 10.0).round() / 10.0;
        pt.pitch_st = raw_pitch.trunc() as i32;
        self.pt_pitch_fine = ((raw_pitch - raw_pitch.trunc()) * 10.0).round() / 10.0;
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
        pt.active_loop_idx = pt
            .saved_loops
            .iter()
            .position(|l| !active_id.is_empty() && l.id == active_id);
        let active = pt
            .active_loop_idx
            .map(|i| (pt.saved_loops[i].start_sec, pt.saved_loops[i].end_sec));
        let (gain, balance, speed) = (pt.gain, pt.balance, pt.speed);
        let pitch = ((pt.pitch_st as f64 + self.pt_pitch_fine) * 10.0).round() / 10.0;

        match active {
            Some((a, b)) => {
                pt.looping = true;
                pt.loop_start_sec = a;
                pt.loop_end_sec = b;
            }
            None => pt.looping = false,
        }

        self.proto.set_practice_tool_gain(gain);
        self.proto.set_practice_tool_balance(balance);
        self.proto
            .practice_cmd("setPracticeToolSpeed", json!({ "ratio": speed }));
        self.proto
            .practice_cmd("setPracticeToolPitch", json!({ "semitones": pitch }));
        self.proto.send_practice_eq(&self.client.ext.practice);

        match active {
            Some((a, b)) => {
                self.proto.practice_cmd(
                    "setPracticeToolLoopRegion",
                    json!({ "startSec": a, "endSec": b, "restart": false }),
                );
                self.proto
                    .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
            }
            None => {
                self.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                self.proto
                    .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
            }
        }

        // The recalled set becomes this track's working set (persistLoopsForCurrentFile).
        self.proto.save_practice_loops(&mut self.client);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_links_persist_on_the_selected_project() {
        let mut s = AppState::for_tests();
        loaded(&mut s, "C:/Music/song.wav");
        s.pt_project_name = crate::text_field::TextEdit::new("Solo Study");
        s.save_practice_project();
        assert!(!s.pt_project_sel.is_empty());
        s.add_practice_project_link("Lesson".into(), "https://example.com/lesson".into());
        let links = selected_project_links(&s);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].1, "Lesson");
        assert_eq!(links[0].2, "https://example.com/lesson");
        let link_id = links[0].0.clone();
        s.remove_practice_project_link(&link_id);
        assert!(selected_project_links(&s).is_empty());
    }

    fn loaded(s: &mut AppState, path: &str) {
        let pt = &mut s.client.ext.practice;
        pt.file_path = path.to_string();
        pt.title = "Song".to_string();
        pt.duration_sec = 200.0;
    }

    #[test]
    fn a_saved_project_recalls_its_loops_and_settings() {
        let mut s = AppState::for_tests();
        loaded(&mut s, "C:/Music/song.wav");
        s.apply_pending_practice_project();
        assert_eq!(
            s.pt_project_name.text, "Song",
            "a new track suggests its title as the name"
        );
        {
            let pt = &mut s.client.ext.practice;
            pt.saved_loops = vec![PracticeLoopItem {
                id: "loop-a".into(),
                name: "Solo".into(),
                start_sec: 10.0,
                end_sec: 20.0,
                settings: None,
            }];
            pt.active_loop_idx = Some(0);
            pt.speed = 0.75;
            pt.pitch_st = -2;
            pt.gain = 1.4;
            pt.eq_enabled = true;
            pt.eq_bands_db[1] = 3.0;
        }
        s.pt_project_name = crate::text_field::TextEdit::new("Practice");
        s.save_practice_project();
        let saved = list(&s);
        assert_eq!(saved.len(), 1);
        let id = saved[0].id.clone();
        let stored = s.client.ext.app_settings.get(PROJECTS_KEY).cloned().unwrap();
        assert_eq!(stored[0]["activeLoopId"], json!("loop-a"));
        assert_eq!(stored[0]["eq"]["params"]["lowMidGain"], json!(3.0));

        // Saving again under the same name replaces it rather than adding one.
        s.save_practice_project();
        assert_eq!(list(&s).len(), 1);

        // A fresh session with another track open: recall waits for the file, then applies.
        let mut t = AppState::for_tests();
        t.client.ext.app_settings.insert(PROJECTS_KEY.into(), stored);
        loaded(&mut t, "C:/Music/other.wav");
        t.recall_practice_project(&id);
        assert!(t.pt_pending_project.is_some());
        assert!(t.client.ext.practice.saved_loops.is_empty());
        loaded(&mut t, "c:/music/SONG.wav");
        t.apply_pending_practice_project();
        let pt = &t.client.ext.practice;
        assert!(t.pt_pending_project.is_none());
        assert_eq!(pt.saved_loops.len(), 1);
        assert_eq!(pt.active_loop_idx, Some(0));
        assert!(pt.looping);
        assert_eq!((pt.speed, pt.pitch_st, pt.gain), (0.75, -2, 1.4));
        assert!(pt.eq_enabled);
        assert_eq!(pt.eq_bands_db[1], 3.0);
        assert_eq!(t.pt_project_name.text, "Practice");

        t.delete_practice_project(&id);
        assert!(list(&t).is_empty());
        assert!(t.pt_project_sel.is_empty());
    }
}
