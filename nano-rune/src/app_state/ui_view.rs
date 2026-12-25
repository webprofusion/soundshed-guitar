//! The page and tabs to come back to, in the engine's `uiViewState` record with the web UI's keys
//! and ids (`navigation.ts`, `settings/tabs.ts`, `tonesPanel/tabs.ts`).

use super::*;
use serde_json::{Value, json};

const MAIN_PANEL: &str = "/mainPanel";
const PLAY_VIEW: &str = "/playView";
const COMPACT_STAGE: &str = "/compactStage";
const TONES_TAB: &str = "/tonesTab";
const EQUIPMENT_TAB: &str = "/settings/equipmentTab";
const ADVANCED_TAB: &str = "/settings/advancedTab";
const KEYS: [&str; 6] = [
    MAIN_PANEL,
    PLAY_VIEW,
    COMPACT_STAGE,
    TONES_TAB,
    EQUIPMENT_TAB,
    ADVANCED_TAB,
];

type Shown = (Page, TonesTab, SettingsTab, CollectionsSubTab);

#[derive(Default)]
pub(super) struct UiViewSync {
    /// The record as the engine last reported it, or as last sent.
    record: BTreeMap<&'static str, String>,
    sent: crate::model_ext::SentValues,
    /// What this UI showed when it last looked; none until the first record has come.
    shown: Option<Shown>,
}

fn tones_id(tab: TonesTab) -> &'static str {
    match tab {
        TonesTab::Community => "community",
        TonesTab::YourPresets => "local",
        TonesTab::Tone3000 => "tone3000",
        TonesTab::Library => "models",
    }
}

fn equipment_id(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::General => "settings",
        SettingsTab::AudioMidi => "audio-midi",
        SettingsTab::DspPerf => "performance",
        SettingsTab::Ui => "ui",
        SettingsTab::Collections => "library",
        SettingsTab::Help => "help",
    }
}

/// None for the tab the web UI has not got.
fn advanced_id(tab: CollectionsSubTab) -> Option<&'static str> {
    match tab {
        CollectionsSubTab::Composites => Some("composites"),
        CollectionsSubTab::Blends => Some("blends"),
        CollectionsSubTab::Layouts => Some("layouts"),
        CollectionsSubTab::CustomEffects => None,
    }
}

impl AppState {
    fn shown_view(&self) -> Shown {
        (self.page, self.tones_tab, self.settings_tab, self.settings_col_subtab)
    }

    /// What the record says of the page now shown. Play's own two keys keep their values on the
    /// other pages, as does the compact stage in a full-size window.
    fn page_record(&self) -> Vec<(&'static str, &'static str)> {
        let (panel, view, stage) = match self.page {
            Page::Chain => ("visualizer", Some("visualizer"), Some("chain")),
            Page::Effect => ("visualizer", Some("visualizer"), Some("detail")),
            Page::Setlist => ("visualizer", Some("pads"), Some("detail")),
            Page::Tones => ("sharing", None, None),
            Page::Jam => ("jam", None, None),
            Page::Settings => ("settings", None, None),
        };

        let mut out = vec![(MAIN_PANEL, panel)];
        out.extend(view.map(|v| (PLAY_VIEW, v)));
        out.extend(stage.filter(|_| !self.is_wide()).map(|v| (COMPACT_STAGE, v)));
        out
    }

    /// The page the record names, or none when this UI has no such page.
    fn page_from_record(&self) -> Option<Page> {
        let get = |key: &str| self.ui_view.record.get(key).map(String::as_str);
        let on_chain = get(COMPACT_STAGE) != Some("detail");

        let play = match get(PLAY_VIEW) {
            Some("pads") if self.is_wide() || !on_chain => Page::Setlist,
            _ if on_chain => Page::Chain,
            _ => Page::Effect,
        };

        match get(MAIN_PANEL)? {
            "visualizer" => Some(play),
            "jam" if !self.client.ext.is_jam_experience_enabled() => Some(play),
            "jam" => Some(Page::Jam),
            "sharing" => Some(Page::Tones),
            "settings" => Some(Page::Settings),
            _ => None,
        }
    }

    /// The size of the window this UI opens in. The page to come back to can depend on it, and the
    /// record may have come before it was known.
    pub fn open_at_size(&mut self, size: [f32; 2]) {
        self.viewport = size;

        if let Some(page) = self.page_from_record() {
            self.page = page;
            self.ui_view.shown = Some(self.shown_view());
        }
    }

    /// Saves the page or tab the user went to, then follows what the engine reports. Returns
    /// whether the view changed.
    pub(super) fn sync_ui_view_state(&mut self) -> bool {
        self.save_ui_view();

        let Some(view) = self.client.pending_ui_view_state.take() else {
            return false;
        };
        let mut news = Vec::new();

        for key in KEYS {
            if let Some(value) = view.pointer(key).filter(|v| v.is_string())
                && self.ui_view.sent.accepts(key, value)
                && let Some(text) = value.as_str()
                && self.ui_view.record.get(key).map(String::as_str) != Some(text)
            {
                self.ui_view.record.insert(key, text.to_string());
                news.push(key);
            }
        }

        let before = self.shown_view();

        if news.iter().any(|k| [MAIN_PANEL, PLAY_VIEW, COMPACT_STAGE].contains(k))
            && let Some(page) = self.page_from_record()
            && page != self.page
        {
            if page == Page::Settings {
                self.page_before_settings = self.page;
            }

            self.page = page;
        }

        let named = |key: &str| self.ui_view.record.get(key).filter(|_| news.contains(&key));

        if let Some(id) = named(TONES_TAB) {
            use TonesTab::*;
            let known = [Community, YourPresets, Tone3000, Library];
            self.tones_tab = known.into_iter().find(|t| tones_id(*t) == id).unwrap_or(self.tones_tab);
        }

        if let Some(id) = named(EQUIPMENT_TAB) {
            use SettingsTab::*;
            let known = [General, AudioMidi, DspPerf, Ui, Collections, Help];
            self.settings_tab = known
                .into_iter()
                .find(|t| equipment_id(*t) == id)
                .unwrap_or(self.settings_tab);
        }

        if let Some(id) = named(ADVANCED_TAB) {
            use CollectionsSubTab::*;
            let known = [Composites, Blends, Layouts];
            self.settings_col_subtab = known
                .into_iter()
                .find(|t| advanced_id(*t) == Some(id))
                .unwrap_or(self.settings_col_subtab);
        }

        self.ui_view.shown = Some(self.shown_view());
        before != self.shown_view()
    }

    /// Whether the player has been to a Settings tab before, in any of the UIs.
    pub(super) fn settings_tab_chosen(&self) -> bool {
        self.ui_view.record.contains_key(EQUIPMENT_TAB)
    }

    fn save_ui_view(&mut self) {
        let patch = self.take_ui_view_patch();

        if patch.as_object().is_some_and(|p| !p.is_empty()) {
            self.proto.send("uiViewStateChanged", json!({ "patch": patch }));
        }
    }

    /// The keys that the user's last move changed, taken as sent.
    pub(super) fn take_ui_view_patch(&mut self) -> Value {
        let mut patch = json!({});
        let now = self.shown_view();

        let Some(was) = self.ui_view.shown.filter(|was| *was != now) else {
            return patch;
        };
        self.ui_view.shown = Some(now);
        let mut moved = Vec::new();

        if was.0 != now.0 {
            moved.extend(self.page_record());
        }

        if was.1 != now.1 {
            moved.push((TONES_TAB, tones_id(now.1)));
        }

        if was.2 != now.2 {
            moved.push((EQUIPMENT_TAB, equipment_id(now.2)));
        }

        if was.3 != now.3 {
            moved.extend(advanced_id(now.3).map(|id| (ADVANCED_TAB, id)));
        }

        for (key, value) in moved {
            if self.ui_view.record.get(key).map(String::as_str) == Some(value) {
                continue;
            }

            self.ui_view.record.insert(key, value.to_string());
            self.ui_view.sent.sent(key, json!(value));

            match key.strip_prefix("/settings/") {
                Some(tab) => patch["settings"][tab] = json!(value),
                None => patch[&key[1..]] = json!(value),
            }
        }

        patch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(view: Value) -> AppState {
        let mut s = AppState::for_tests();
        report(&mut s, view);
        s
    }

    fn report(s: &mut AppState, view: Value) -> bool {
        s.client.pending_ui_view_state = Some(view);
        s.sync_ui_view_state()
    }

    #[test]
    fn opens_where_the_web_ui_was_and_sends_nothing() {
        let mut s = opened(json!({
            "mainPanel": "sharing", "playView": "pads", "presetTab": "logs", "tonesTab": "models",
            "settings": { "equipmentTab": "audio-midi", "libraryTab": "advanced", "advancedTab": "blends" },
        }));
        assert_eq!((s.page, s.tones_tab), (Page::Tones, TonesTab::Library));
        assert_eq!(s.settings_tab, SettingsTab::AudioMidi);
        assert_eq!(s.settings_col_subtab, CollectionsSubTab::Blends);
        assert_eq!(s.take_ui_view_patch(), json!({}));

        assert_eq!(
            opened(json!({ "mainPanel": "visualizer", "playView": "pads" })).page,
            Page::Setlist
        );
        assert_eq!(opened(json!({ "mainPanel": "settings" })).page, Page::Settings);
    }

    #[test]
    fn settings_opens_on_audio_in_the_standalone_app_until_a_tab_is_chosen() {
        let open = |standalone: bool, view: Value| {
            let mut s = opened(view);
            s.client.ext.environment.audio_device_settings = standalone;
            s.toggle_settings();
            s.settings_tab
        };
        assert_eq!(open(true, json!({})), SettingsTab::AudioMidi);
        assert_eq!(open(false, json!({})), SettingsTab::General);
        let chosen = json!({ "settings": { "equipmentTab": "ui" } });
        assert_eq!(open(true, chosen), SettingsTab::Ui);
    }

    #[test]
    fn an_unknown_value_is_ignored_and_left_alone() {
        let mut s = opened(json!({
            "mainPanel": "mixer", "tonesTab": "shop", "settings": { "equipmentTab": "new" },
            "rune": { "page": "jam" },
        }));
        assert_eq!((s.page, s.tones_tab), (Page::Chain, TonesTab::Community));
        assert_eq!(s.take_ui_view_patch(), json!({}));

        s.settings_tab = SettingsTab::Ui;
        assert_eq!(s.take_ui_view_patch(), json!({ "settings": { "equipmentTab": "ui" } }));
    }

    #[test]
    fn only_what_the_user_changed_is_sent() {
        let mut s = opened(json!({ "mainPanel": "visualizer", "playView": "visualizer" }));
        s.page = Page::Setlist;
        assert_eq!(s.take_ui_view_patch(), json!({ "playView": "pads" }));
        s.page = Page::Tones;
        s.tones_tab = TonesTab::YourPresets;
        assert_eq!(
            s.take_ui_view_patch(),
            json!({ "mainPanel": "sharing", "tonesTab": "local" })
        );

        // The Jam section and Custom Effects have no place in the record.
        s.jam_section = JamSection::ScaleGuide;
        s.settings_col_subtab = CollectionsSubTab::CustomEffects;
        assert_eq!(s.take_ui_view_patch(), json!({}));
    }

    #[test]
    fn the_compact_stage_is_kept_in_a_small_window_only() {
        let mut s = AppState::for_tests();
        s.viewport = [390.0, 844.0];
        report(
            &mut s,
            json!({ "mainPanel": "visualizer", "playView": "pads", "compactStage": "chain" }),
        );
        assert_eq!(s.page, Page::Chain);
        assert_eq!(s.take_ui_view_patch(), json!({}));
        s.page = Page::Effect;
        assert_eq!(
            s.take_ui_view_patch(),
            json!({ "playView": "visualizer", "compactStage": "detail" })
        );
    }

    #[test]
    fn a_small_window_comes_back_to_its_chain() {
        let mut s = AppState::for_tests();
        s.viewport = [1280.0, 820.0];
        report(
            &mut s,
            json!({ "mainPanel": "visualizer", "playView": "pads", "compactStage": "chain" }),
        );
        assert_eq!(s.page, Page::Setlist);
        s.open_at_size([740.0, 420.0]);
        assert_eq!(s.page, Page::Chain);
        assert_eq!(s.take_ui_view_patch(), json!({}));
    }

    #[test]
    fn every_report_is_followed_but_not_one_older_than_a_move() {
        let mut s = opened(json!({ "mainPanel": "visualizer" }));
        assert!(report(&mut s, json!({ "mainPanel": "jam" })));
        assert_eq!(s.page, Page::Jam);

        // The user moves on, and a report from before that arrives.
        s.page = Page::Tones;
        assert!(!report(&mut s, json!({ "mainPanel": "jam" })));
        assert_eq!(s.page, Page::Tones);
        report(&mut s, json!({ "mainPanel": "sharing" }));
        assert!(report(&mut s, json!({ "mainPanel": "jam" })));
        assert_eq!(s.page, Page::Jam);
    }
}
