use super::*;
use crate::model_ext::{PracticeLoopItem, RiffCaptureState, RiffItem};

/// What the Jam page's riff editor and Practice Tool hold on screen, beside the engine's own state.
#[derive(Default)]
pub struct JamUi {
    /// Categories as pills; `jam_riff_edit_categories` is the one being typed.
    pub riff_categories: Vec<String>,
    /// The dropped file's name, for the title of the take it becomes.
    pub import_title: String,
    /// The take that was there when New Riff opened: closing it asks only about a newer one.
    take_at_opening: String,
    /// The metronome window was opened from the riff editor, which follows it until it closes.
    pub riff_metro_sync: bool,
    /// The metronome's click when that window opened, to tell whether it was switched there.
    riff_metro_enabled: bool,
    /// Where the user last clicked in the practice track, for Jump Back.
    pub jump_back_point: Option<f64>,
    /// Jam has been shown since the app started.
    pub opened: bool,
    /// The backing track whose picture the pointer is on.
    pub hovered_track: String,
    /// A press on the practice waveform has turned into a sweep or a drag of an edge.
    pub sweeping: bool,
    /// The section marked on the practice waveform that no loop holds yet.
    pub loop_candidate: Option<(f64, f64)>,
    /// The loop deleted last, while it can be put back.
    pub deleted_loop: Option<DeletedLoop>,
    /// A Speed or Pitch slider moved and the engine has not been told yet.
    pub speed_moved_at: Option<Instant>,
    pub pitch_moved_at: Option<Instant>,
    /// The user closed the tablature, so saving a project drops the one it had.
    pub tab_closed: bool,
    /// Listens for the Scale Guide's progression being played, and counts its rounds.
    pub chord_ear: super::chord_ear::ChordEar,
    pub sg_rounds_done: u32,
    pub sg_round_of: String,
    /// The project whose links are on screen, to drop a half-typed link when it changes.
    pub links_project: String,
}

pub struct DeletedLoop {
    pub item: PracticeLoopItem,
    pub index: usize,
    pub at: Instant,
}

/// How long a deleted loop can be put back.
pub const UNDO_LOOP_FOR: Duration = Duration::from_secs(10);

/// "riff-7" for the seventh riff, or the imported file's name.
fn default_riff_title(riffs: &[RiffItem], import_title: &str) -> String {
    let name = import_title.trim();

    if name.is_empty() {
        format!("riff-{}", riffs.len() + 1)
    } else {
        name.to_string()
    }
}

impl AppState {
    /// The first visit to Jam opens on the player's own backing tracks, when there are any. It
    /// never searches: every player shares one daily allowance.
    pub(super) fn open_jam_once(&mut self) {
        if self.page != Page::Jam || self.jam_ui.opened || !self.client.have_state {
            return;
        }

        self.jam_ui.opened = true;
        let ext = &self.client.ext;

        if self.jam_section == JamSection::BackingSearch
            && !ext.backing_favorites.is_empty()
            && ext.backing_tracks.is_empty()
            && !ext.backing_loading
        {
            self.jam_section = JamSection::BackingFavs;
        }
    }

    /// Runs with each poll. True when something on screen changed.
    pub(super) fn poll_jam(&mut self) -> bool {
        let mut repaint = false;

        if let Some(imported) = self.client.ext.riffs.capture.new_take.take() {
            self.on_riff_take_ready(imported);
            repaint = true;
        }

        if self.jam_ui.riff_metro_sync {
            repaint |= self.sync_riff_timing_from_metronome();
        }

        repaint |= self.follow_strummed_chords();
        self.send_rested_practice_faders(false);

        if self.jam_ui.links_project != self.pt_project_sel {
            self.jam_ui.links_project = self.pt_project_sel.clone();
            self.jam_practice_link_title = TextEdit::new("");
            self.jam_practice_link_url = TextEdit::new("");
        }

        if self
            .jam_ui
            .deleted_loop
            .as_ref()
            .is_some_and(|d| d.at.elapsed() >= UNDO_LOOP_FOR)
        {
            self.jam_ui.deleted_loop = None;
            repaint = true;
        }

        // The preview's playhead moves.
        repaint | (self.jam_riff_capture_open && self.client.ext.riffs.capture.preview_at.is_some())
    }

    /// Opens New Riff: the metronome's tempo, and the last unsaved take if there is one.
    pub fn open_new_riff(&mut self) {
        let bpm = self.client.ext.metronome.bpm;
        let capture = &mut self.client.ext.riffs.capture;

        if !capture.editing_riff_id.is_empty() {
            *capture = RiffCaptureState {
                count_in_bars: capture.count_in_bars,
                ..Default::default()
            };
        }

        if bpm > 0.0 && !capture.active && !capture.armed && !capture.has_audio {
            capture.tempo_bpm = bpm.round().clamp(30.0, 300.0);
        }

        self.jam_ui.take_at_opening = self.client.ext.riffs.capture.take_id.clone();
        self.jam_ui.import_title.clear();
        self.reset_riff_save_fields();
        self.jam_riff_cap_tab = 0;
        self.jam_riff_capture_open = true;
    }

    fn reset_riff_save_fields(&mut self) {
        self.jam_riff_save_title = TextEdit::new(default_riff_title(
            &self.client.ext.riffs.riffs,
            &self.jam_ui.import_title,
        ));
        self.riff_save_tags = TextEdit::new("");
        self.riff_save_tag_list.clear();
        self.riff_save_notes = TextEdit::new("");
        self.jam_riff_edit_categories = TextEdit::new("");
        self.jam_ui.riff_categories.clear();
        self.jam_riff_edit_favorite = false;
        self.jam_riff_edit_used = false;
        self.jam_riff_edit_song = TextEdit::new("");
        self.jam_riff_edit_preset_id = self.client.active_preset_id.clone();
        self.jam_ui.riff_metro_sync = false;
    }

    /// A take is ready to name and save. An imported one opens the window it is saved from, with
    /// the last riff's categories and tags.
    fn on_riff_take_ready(&mut self, imported: bool) {
        self.reset_riff_save_fields();

        if imported {
            if let Some(last) = self.client.ext.riffs.riffs.last() {
                self.jam_ui.riff_categories = last.categories.clone();
                self.riff_save_tag_list = last.tags.clone();
            }

            // The file it came from is still there, so closing does not ask about it.
            self.jam_ui.take_at_opening = self.client.ext.riffs.capture.take_id.clone();
            self.jam_ui.import_title.clear();
            self.jam_riff_cap_tab = 0;
            self.jam_riff_capture_open = true;
        } else if self.client.ext.riffs.capture.from_auto_record {
            // What Auto Record holds moves on: closing asks, as about a take just recorded.
            self.jam_ui.take_at_opening.clear();
            self.jam_riff_cap_tab = 0;
            self.jam_riff_capture_open = true;
        }
    }

    /// Whether closing New Riff would lose something: it is recording, or a take was recorded
    /// since it opened and not saved.
    pub fn riff_take_at_risk(&self) -> bool {
        let c = &self.client.ext.riffs.capture;
        let new_take = c.has_audio && c.take_id != self.jam_ui.take_at_opening;
        self.jam_riff_capture_open && c.editing_riff_id.is_empty() && (c.active || new_take)
    }

    /// Cancel and × of New Riff and Edit Riff, and the shortcuts that would close them. New Riff
    /// asks first when a take would be lost.
    pub fn request_close_riff(&mut self) {
        if !self.riff_take_at_risk() {
            self.close_all_popovers();
        } else if self.client.ext.riffs.capture.active {
            // One still being recorded cannot be saved yet.
            self.ask_confirm(
                tr("riffs.unsavedTake"),
                tr("riffs.discardThisTake"),
                tr("common.discard"),
                ConfirmAction::DiscardRiffTake,
            );
        } else {
            self.ask_to_save(
                tr("riffs.thisTakeHasNotBeen"),
                SaveFirst::RiffTake,
                ConfirmAction::DiscardRiffTake,
            );
        }
    }

    /// The take waiting to be saved was thrown away. The engine lets go of Auto Record's, and of the
    /// playing it was made from.
    pub(super) fn discard_riff_take(&mut self) {
        let c = &self.client.ext.riffs.capture;

        if !c.active {
            self.proto
                .send("discardRiffTake", serde_json::json!({ "takeId": c.take_id }));
        }

        self.close_all_popovers();
    }

    /// Opens Edit Riff on one of a riff's takes, with everything the library holds about it.
    pub fn open_riff_editor(&mut self, riff_id: &str, take_id: &str) {
        let Some(riff) = self.client.ext.riffs.riffs.iter().find(|r| r.id == riff_id).cloned() else {
            return;
        };
        let take = riff.takes.iter().find(|t| t.id == take_id).or(riff.preferred_take());
        self.client.ext.riffs.capture.edit_take(riff_id, take);
        self.jam_riff_save_title = TextEdit::new(&riff.title);
        self.riff_save_tags = TextEdit::new("");
        self.riff_save_tag_list = riff.tags.clone();
        self.riff_save_notes = TextEdit::new(&riff.notes);
        self.jam_riff_edit_categories = TextEdit::new("");
        self.jam_ui.riff_categories = riff.categories.clone();
        self.jam_riff_edit_favorite = riff.favorite;
        self.jam_riff_edit_used = riff.used;
        self.jam_riff_edit_song = TextEdit::new(&riff.song_title);
        self.jam_riff_edit_preset_id = take.map(|t| t.preset_id.clone()).unwrap_or_default();
        self.jam_riff_edit_adv_open = take.is_some();
        self.jam_riff_repeat = true;
        self.jam_ui.riff_metro_sync = false;

        if let Some(t) = take {
            self.proto
                .send("loadRiffTakeForEdit", serde_json::json!({ "takeId": t.id }));
        }

        self.jam_riff_capture_open = true;
    }

    /// Opens the metronome on the take's tempo and meter, and follows it while it is open.
    pub fn open_metronome_for_riff(&mut self) {
        let capture = &self.client.ext.riffs.capture;
        let metro = &mut self.client.ext.metronome;
        metro.bpm = capture.tempo_bpm;
        metro.time_sig_num = capture.time_sig_num;
        metro.time_sig_den = capture.time_sig_den;

        if !capture.beat_pattern.is_empty() {
            metro.beat_pattern = crate::protocol_ext::beat_pattern_levels(&capture.beat_pattern);
        }

        self.proto.send_metronome(&self.client.ext.metronome);
        self.jam_ui.riff_metro_enabled = self.client.ext.metronome.enabled;
        self.jam_ui.riff_metro_sync = true;
        self.metronome_modal_open = true;
    }

    fn sync_riff_timing_from_metronome(&mut self) -> bool {
        let metro = &self.client.ext.metronome;
        let capture = &mut self.client.ext.riffs.capture;
        let before = (
            capture.tempo_bpm,
            capture.time_sig_num,
            capture.time_sig_den,
            capture.click_enabled,
        );

        if metro.bpm > 0.0 {
            capture.tempo_bpm = metro.bpm.round();
        }

        capture.time_sig_num = metro.time_sig_num.max(1);
        capture.time_sig_den = metro.time_sig_den.max(1);
        capture.beat_pattern = crate::protocol_ext::beat_pattern_wire(&metro.beat_pattern);

        if metro.enabled != self.jam_ui.riff_metro_enabled {
            self.jam_ui.riff_metro_enabled = metro.enabled;
            capture.click_enabled = metro.enabled;
        }

        self.jam_ui.riff_metro_sync = self.metronome_modal_open && self.jam_riff_capture_open;
        let changed = before
            != (
                capture.tempo_bpm,
                capture.time_sig_num,
                capture.time_sig_den,
                capture.click_enabled,
            );

        if changed && capture.preview_at.is_some() {
            self.send_riff_preview_region(true);
        }

        changed
    }

    /// The take's tempo or meter was changed in the editor: a playing preview follows it, and so
    /// does the metronome when the take has a click.
    pub fn riff_timing_changed(&mut self) {
        let capture = &self.client.ext.riffs.capture;

        if capture.preview_at.is_some() {
            self.send_riff_preview_region(true);
        } else if capture.click_enabled && !capture.editing_riff_id.is_empty() {
            self.proto.send(
                "setMetronome",
                serde_json::json!({
                    "bpm": capture.tempo_bpm,
                    "timeSigNum": capture.time_sig_num,
                    "timeSigDen": capture.time_sig_den,
                }),
            );
        }
    }

    /// Retunes the preview that is playing to the trim markers and Repeat.
    pub fn send_riff_preview_region(&mut self, with_click: bool) {
        let capture = &mut self.client.ext.riffs.capture;

        if capture.preview_at.is_none() {
            return;
        }

        // The engine plays from a start that moved at once, so the playhead goes there too.
        if capture.start_ratio != capture.preview_from {
            capture.preview_from = capture.start_ratio;
            capture.preview_at = Some(Instant::now());
        }

        let mut region = serde_json::json!({
            "startRatio": capture.start_ratio,
            "endRatio": capture.end_ratio,
            "repeat": self.jam_riff_repeat,
        });

        if with_click {
            region["metronomeClickEnabled"] = capture.click_enabled.into();
            region["tempoBpm"] = capture.tempo_bpm.into();
            region["timeSigNum"] = capture.time_sig_num.into();
            region["timeSigDen"] = capture.time_sig_den.into();

            if !capture.beat_pattern.is_empty() {
                region["beatPattern"] = capture.beat_pattern.clone().into();
            }
        }

        self.proto.send("setRiffPreviewRegion", region);
    }

    /// Starts recording as soon as the player plays: the engine counts in, then waits.
    pub fn arm_riff_capture(&mut self) {
        let c = &self.client.ext.riffs.capture;

        if c.active || c.armed {
            return;
        }

        let mut payload = serde_json::json!({
            "tempoBpm": c.tempo_bpm,
            "timeSigNum": c.time_sig_num,
            "timeSigDen": c.time_sig_den,
            "bars": 64,
            "countInBars": c.count_in_bars,
            "metronomeClickEnabled": c.click_enabled,
            "patternType": self.riff_cap_pattern_type,
        });
        let pattern = self.jam_riff_pattern_id.text.trim();

        if !pattern.is_empty() {
            payload["patternId"] = pattern.into();
        }

        self.proto.send("armRiffCapture", payload);
    }

    /// Stop on the record button: an armed take that never started is cancelled, a running one kept.
    pub fn stop_riff_recording(&mut self) {
        let c = &self.client.ext.riffs.capture;
        let cancel = c.armed && !c.active;
        self.proto
            .send("stopRiffCapture", serde_json::json!({ "canceled": cancel }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_visit_to_jam_opens_on_favourites_and_never_searches() {
        let open = |favourites: usize, results: usize| {
            let mut s = AppState::for_tests();
            s.client.have_state = true;
            s.client.ext.backing_favorites = vec![Default::default(); favourites];
            s.client.ext.backing_tracks = vec![Default::default(); results];
            s.open_jam_once();
            assert!(!s.jam_ui.opened, "not on another page");
            s.page = Page::Jam;
            s.open_jam_once();
            assert!(!s.client.ext.backing_loading);
            s
        };
        assert_eq!(open(0, 0).jam_section, JamSection::BackingSearch);
        assert_eq!(open(2, 3).jam_section, JamSection::BackingSearch);
        let mut s = open(2, 0);
        assert_eq!(s.jam_section, JamSection::BackingFavs);

        s.jam_section = JamSection::BackingSearch;
        s.open_jam_once();
        assert_eq!(s.jam_section, JamSection::BackingSearch, "only the first visit");
    }

    #[test]
    fn a_new_take_is_named_after_its_file_or_its_number() {
        let riffs = vec![RiffItem::default(); 6];
        assert_eq!(default_riff_title(&riffs, ""), "riff-7");
        assert_eq!(default_riff_title(&riffs, " Verse idea "), "Verse idea");
    }

    #[test]
    fn escape_leaves_new_riff_open_and_closes_the_editor() {
        let mut s = AppState::for_tests();
        s.jam_riff_capture_open = true;
        assert!(s.close_top_layer());
        assert!(s.jam_riff_capture_open);
        s.client.ext.riffs.capture.editing_riff_id = "r".into();
        assert!(s.close_top_layer());
        assert!(!s.jam_riff_capture_open);
    }
}
