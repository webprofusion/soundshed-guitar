//! The tablature kept with a practice project, and with each track (`practiceTool.tabs`).

use super::*;

/// The tracks practiceTool.tabs remembers a tab for, as tabState.ts has it.
const MAX_REMEMBERED_TABS: usize = 300;

impl AppState {
    /// The tablature a project keeps: the open one, with the sync points already stored for it.
    /// With none open, the one it had, unless the user closed it.
    pub(super) fn captured_tab(&self, saved: Option<&Value>) -> Option<Value> {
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
    pub(super) fn restore_tab_for_track(&mut self) {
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

    /// Opens the tablature a project was saved with, or closes the one that is open.
    pub(super) fn open_project_tab(&mut self, proj: &Value) {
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
}
