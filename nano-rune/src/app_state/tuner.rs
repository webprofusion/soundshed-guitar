//! The tuner: a dialog in a large window, and a page of its own in a small one, where a dialog would
//! cover nearly all of the page under it. It listens only while it is open.

use super::*;
use serde_json::json;

impl AppState {
    pub fn tuner_open(&self) -> bool {
        self.tuner_modal_open || self.page == Page::Tuner
    }

    pub fn toggle_tuner(&mut self) {
        if self.tuner_open() {
            self.close_all_popovers();
            self.close_tuner();
        } else {
            self.open_tuner();
        }
    }

    pub fn open_tuner(&mut self) {
        self.close_all_popovers();

        if self.tuner_open() {
            return;
        }

        self.show_tuner();
        self.tuner_running = true;
        let tuner = &self.client.ext.tuner;
        let (hz, live) = (tuner.reference_hz, tuner.live_mode);
        self.proto.tuner_action("start", json!({ "referenceFrequency": hz }));
        self.proto.tuner_action("setLiveMode", json!({ "liveMode": live }));
    }

    pub fn close_tuner(&mut self) {
        self.hide_tuner();
        self.stop_tuner();
    }

    /// The page to come back to from one opened now: never the tuner's, which would come back silent.
    pub fn page_to_come_back_to(&self) -> Page {
        match (self.page, self.page_before_tuner) {
            (Page::Tuner, Page::Settings) => self.page_before_settings,
            (Page::Tuner, before) => before,
            (page, _) => page,
        }
    }

    fn show_tuner(&mut self) {
        if self.is_wide() {
            self.tuner_modal_open = true;
        } else {
            self.page_before_tuner = self.page;
            self.page = Page::Tuner;
        }
    }

    fn hide_tuner(&mut self) {
        self.tuner_modal_open = false;
        self.tuner_ref_edit = TextEdit::new("");

        if self.page == Page::Tuner {
            self.page = self.page_before_tuner;
        }
    }

    fn stop_tuner(&mut self) {
        self.tuner_running = false;
        self.client.ext.tuner.intonation.reset_readings();
        self.client.ext.tuner_cent_history.clear();
        self.proto.tuner_action("stop", json!({}));
    }

    /// Follows a tuner turned on or off elsewhere (a pedal, a key, the DAW), a move to another page,
    /// and a window resized past the size the page is for. Returns whether what is shown changed.
    pub(super) fn sync_tuner(&mut self) -> bool {
        if let Some(open) = self.client.ext.pending_tuner_modal.take()
            && self.tuner_open() != open
        {
            if open {
                self.show_tuner();
            } else {
                self.hide_tuner();
            }

            self.tuner_running = open;
            return true;
        }

        if !self.tuner_open() {
            if self.tuner_running {
                self.stop_tuner();
            }

            return false;
        }

        if (self.page == Page::Tuner) == self.is_wide() {
            self.hide_tuner();
            self.show_tuner();
            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(size: [f32; 2]) -> AppState {
        let mut s = AppState::for_ui_tests();
        s.viewport = size;
        s
    }

    #[test]
    fn a_small_window_has_a_page_for_it_and_a_large_one_a_dialog() {
        for (size, page) in [([800.0, 360.0], true), ([1280.0, 820.0], false)] {
            let mut s = window(size);
            s.page = Page::Tones;
            s.toggle_tuner();
            assert!(s.tuner_open());
            assert_eq!((s.page == Page::Tuner, s.tuner_modal_open), (page, !page));
            s.toggle_tuner();
            assert!(!s.tuner_open() && !s.tuner_running);
            assert_eq!(s.page, Page::Tones);
        }
    }

    #[test]
    fn it_stops_when_another_page_is_chosen_and_not_when_a_menu_opens() {
        let mut s = window([800.0, 360.0]);
        s.open_tuner();
        s.close_all_popovers();
        s.options_sheet_open = true;
        s.sync_tuner();
        assert!(s.tuner_open() && s.tuner_running);
        s.page = Page::Jam;
        s.sync_tuner();
        assert!(!s.tuner_running);
        assert_eq!(s.page, Page::Jam);
    }

    #[test]
    fn it_moves_between_the_page_and_the_dialog_with_the_window() {
        let mut s = window([800.0, 360.0]);
        s.page = Page::Jam;
        s.open_tuner();
        s.viewport = [1280.0, 820.0];
        assert!(s.sync_tuner());
        assert_eq!((s.page, s.tuner_modal_open, s.tuner_running), (Page::Jam, true, true));
        s.viewport = [800.0, 360.0];
        assert!(s.sync_tuner());
        assert_eq!(
            (s.page, s.tuner_modal_open, s.tuner_running),
            (Page::Tuner, false, true)
        );
        assert!(!s.sync_tuner());
    }

    #[test]
    fn a_pedal_opens_and_closes_it() {
        let mut s = window([800.0, 360.0]);
        s.page = Page::Jam;
        s.client.ext.pending_tuner_modal = Some(true);
        assert!(s.sync_tuner());
        assert_eq!(s.page, Page::Tuner);
        s.client.ext.pending_tuner_modal = Some(false);
        assert!(s.sync_tuner());
        assert_eq!((s.page, s.tuner_running), (Page::Jam, false));
    }

    #[test]
    fn settings_opened_from_it_go_back_to_the_page_before() {
        let mut s = window([800.0, 360.0]);
        s.page = Page::Jam;
        s.open_tuner();
        s.toggle_settings();
        s.toggle_settings();
        assert_eq!(s.page, Page::Jam);

        // And from Settings, which the tuner itself goes back to.
        s.toggle_settings();
        s.open_tuner();
        s.toggle_settings();
        assert_eq!(s.page, Page::Settings);
        s.toggle_settings();
        assert_eq!(s.page, Page::Jam);
    }

    #[test]
    fn escape_leaves_an_effect_for_the_chain_only_where_it_took_its_place() {
        let mut s = window([800.0, 360.0]);
        s.page = Page::Effect;
        assert!(s.escape(false));
        assert_eq!(s.page, Page::Chain);
        assert!(!s.escape(false));

        let mut s = window([1280.0, 820.0]);
        s.page = Page::Effect;
        assert!(!s.escape(false));
    }

    #[test]
    fn escape_goes_back() {
        let mut s = window([800.0, 360.0]);
        s.page = Page::Tones;
        s.open_tuner();
        assert!(s.escape(false));
        assert_eq!((s.page, s.tuner_running), (Page::Tones, false));
    }
}
