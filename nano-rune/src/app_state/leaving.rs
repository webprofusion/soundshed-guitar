//! Work that is not saved, before something would lose it: Save, Don't save or Cancel. Every
//! playing preset with changes is named in one question, and Save saves them one after another.

use super::*;
use std::collections::VecDeque;

/// What Save in the question keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SaveFirst {
    /// The playing presets in `Leaving`.
    Presets,
    Blend,
    Composite,
    Layout,
    RiffTake,
    /// The loop playing, before another one opens.
    Loop,
    /// What a dialog's fields hold.
    Form(OpenForm),
}

/// Playing presets with changes, and what was asked for: it goes on once they are all saved.
#[derive(Debug)]
pub struct Leaving {
    rigs: VecDeque<String>,
    then: ConfirmAction,
    /// When the engine was asked to bring the first one on screen; none once it is being saved.
    focusing: bool,
    /// None while the question is on screen.
    since: Option<Instant>,
    /// The engine's errors so far. One more while it saves means that it could not.
    errors: u32,
}

/// How long the engine is given to bring a preset on screen or to save it. After that nothing goes
/// on, so that a much later save does not load something the player has forgotten asking for.
const ANSWER_WITHIN: Duration = Duration::from_secs(10);

impl AppState {
    /// Asks what to do with work that `lose` drops.
    pub fn ask_to_save(&mut self, message: impl Into<String>, save: SaveFirst, lose: ConfirmAction) {
        self.ask_confirm(tr("common.unsavedChanges"), message, tr("common.save"), lose);

        if let Some(question) = &mut self.confirm_modal {
            question.danger = false;
            question.save = Some(save);
        }

        self.pending_focus_key = Some("confirm/save".to_string());
    }

    /// Playing presets with changes, the one on screen first: `rig`, or every one.
    fn changed_presets(&self, rig: Option<&str>) -> Vec<String> {
        let on_screen = &self.client.active_preset_id;
        let edit = &self.client.ext.composite_edit;
        let changed = |id: &String| {
            if id == on_screen {
                (self.client.active_preset_dirty && self.client.active_preset.is_some()) || (edit.active && edit.dirty)
            } else {
                self.client.rig_unsaved(id)
            }
        };
        let others = self.client.ext.mixer.active_preset_ids.iter();
        std::iter::once(on_screen)
            .chain(others.filter(|id| *id != on_screen))
            .filter(|id| rig.is_none_or(|rig| rig == *id) && changed(id))
            .cloned()
            .collect()
    }

    /// Runs `then`, which drops the changes of every playing preset, or of `rig` only. When there
    /// are any it asks first, and after Save it waits until the engine has them all.
    pub fn settle_edits_then(&mut self, rig: Option<&str>, then: ConfirmAction) {
        let rigs = self.changed_presets(rig);

        if rigs.is_empty() {
            self.execute_confirm_action(then);
            return;
        }

        let names: Vec<String> = rigs
            .iter()
            .map(|id| {
                if *id == self.client.active_preset_id {
                    self.client.preset_title().to_string()
                } else {
                    self.preset_name_of(id)
                }
            })
            .collect();
        let message = tr_args("presets.saveTheChangesTo", &[("name", &names.join(", "))]);
        self.ask_to_save(message, SaveFirst::Presets, then.clone());
        self.leaving = Some(Box::new(Leaving {
            rigs: rigs.into(),
            then,
            focusing: false,
            since: None,
            errors: 0,
        }));
    }

    /// Don't save, in the question on screen.
    pub fn go_on_without_saving(&mut self) {
        self.leaving = None;

        if let Some(question) = self.confirm_modal.take() {
            self.execute_confirm_action(question.action);
        }
    }

    /// Save, in the question on screen.
    pub fn save_first(&mut self) {
        let Some(question) = self.confirm_modal.take() else {
            return;
        };

        match question.save {
            Some(SaveFirst::Presets) => self.save_next_preset(),
            Some(SaveFirst::Blend) => crate::ui::designers::save_open_blend(self),
            Some(SaveFirst::Composite) => crate::ui::designers::save_open_composite(self),
            Some(SaveFirst::Layout) => crate::ui::designers::save_open_layout(self),
            Some(SaveFirst::RiffTake) => crate::ui::jam::save_new_riff(self),
            Some(SaveFirst::Loop) => {
                if let ConfirmAction::LoadLooperProject(id) = question.action {
                    self.open_loop_once_saved = id;
                    self.client.ext.looper.notice.clear();
                    self.proto.send("saveLooperProject", serde_json::json!({ "title": "" }));
                }
            }
            Some(SaveFirst::Form(form)) => self.save_form(form),
            None => {}
        }
    }

    fn save_next_preset(&mut self) {
        let Some(leaving) = &mut self.leaving else { return };

        let Some(id) = leaving.rigs.front().cloned() else {
            if let Some(done) = self.leaving.take() {
                self.execute_confirm_action(done.then);
            }

            return;
        };

        leaving.since = Some(Instant::now());
        leaving.errors = self.client.engine_errors;
        // Only the preset being edited can be saved: the engine has the changes of the others.
        leaving.focusing = id != self.client.active_preset_id;

        if leaving.focusing {
            self.proto.focus_mixer_preset(&id);
            return;
        }

        let composite = self.client.ext.composite_edit.active;
        // Saving may open a dialog, which closes the others and what they were waiting for.
        let leaving = self.leaving.take();
        self.save_active_preset();
        self.leaving = leaving;

        // A composite is stored in the order asked, before whatever comes next; nothing answers.
        if composite && !self.composite_editor.open {
            self.preset_was_saved();
        }
    }

    /// The engine has stored a preset. True when something was waiting for it.
    pub fn preset_was_saved(&mut self) -> bool {
        let now = self.client.active_preset_id.clone();
        let Some(leaving) = &mut self.leaving else { return false };

        if leaving.since.is_none() || leaving.focusing {
            return false;
        }

        let was = leaving.rigs.pop_front();

        // Saved as a copy, the rig plays on under the copy's id.
        if let ConfirmAction::RemoveRig(going) = &mut leaving.then
            && was.as_ref() == Some(going)
        {
            *going = now;
        }

        self.save_next_preset();
        true
    }

    /// The question or the save dialog was cancelled, or a save failed: everything stays as it is.
    pub fn stay_put(&mut self) {
        self.leaving = None;
        self.open_loop_once_saved.clear();
    }

    /// True when something changed.
    pub(super) fn poll_leaving(&mut self) -> bool {
        self.open_loop_when_saved();
        let asking = self.save_preset_modal_open || self.composite_editor.open;
        let Some(leaving) = &mut self.leaving else { return false };
        let Some(since) = leaving.since else { return false };

        if asking {
            leaving.since = Some(Instant::now());
        } else if since.elapsed() > ANSWER_WITHIN || leaving.errors != self.client.engine_errors {
            self.stay_put();
            // The engine still has the changes: show that again.
            self.proto.send("requestState", serde_json::json!({}));
            return true;
        }

        let on_screen = &self.client.active_preset_id;
        let arrived = leaving.rigs.front() == Some(on_screen)
            && self.client.active_preset.as_ref().is_some_and(|p| p.id == *on_screen);

        if leaving.focusing && arrived {
            self.save_next_preset();
            return true;
        }

        false
    }

    fn open_loop_when_saved(&mut self) {
        let looper = &self.client.ext.looper;

        if self.open_loop_once_saved.is_empty() || (looper.dirty && looper.notice.is_empty()) {
            return;
        }

        let id = std::mem::take(&mut self.open_loop_once_saved);

        // A notice is the save failing: the loop playing stays.
        if !self.client.ext.looper.dirty {
            self.execute_confirm_action(ConfirmAction::LoadLooperProject(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PresetSummary;

    /// "mine" is on screen and "b" plays beside it; both have changes.
    fn with_two_changed(source: &str) -> AppState {
        let mut s = AppState::for_ui_tests();
        let state = serde_json::json!({
            "activePresetIds": ["mine", "b"],
            "mixer": { "presets": { "mine": {}, "b": { "unsaved": true } } },
        });
        crate::protocol_ext::apply_extended_state(&state, &mut s.client);
        show(&mut s, "mine");
        s.client.active_preset_dirty = true;
        s.client.active_preset_created = false;
        s.client.preset_list = ["mine", "b"]
            .map(|id| PresetSummary {
                id: id.into(),
                name: id.to_uppercase(),
                source: source.into(),
                ..Default::default()
            })
            .into();
        s
    }

    fn show(s: &mut AppState, id: &str) {
        s.client.active_preset_id = id.into();
        s.client.active_preset.as_mut().unwrap().id = id.into();
    }

    fn leave(s: &mut AppState) {
        s.request_preset_action(PendingPresetAction::LoadPreset("next".into()));
    }

    fn gone_on(s: &AppState) -> bool {
        s.client.loading_preset_id == "next"
    }

    #[test]
    fn save_goes_on_only_once_every_changed_preset_is_stored() {
        let mut s = with_two_changed("user");
        leave(&mut s);
        let asked = s.confirm_modal.as_ref().expect("asks");
        assert!(asked.message.contains(", B"), "both are named: {}", asked.message);

        s.save_first();
        assert!(s.confirm_modal.is_none() && !gone_on(&s));
        s.client.active_preset_dirty = false;
        assert!(s.preset_was_saved());
        // The other one has to be on screen before it can be saved.
        assert!(!gone_on(&s) && !s.preset_was_saved());
        show(&mut s, "b");
        assert!(s.poll_leaving());
        assert!(!gone_on(&s));
        assert!(s.preset_was_saved());
        assert!(gone_on(&s) && s.leaving.is_none());
    }

    #[test]
    fn a_factory_preset_is_kept_as_a_copy_first_and_cancelling_that_stays_put() {
        let mut s = with_two_changed("factory");
        s.client.ext.mixer.slots.get_mut("b").unwrap().unsaved = false;
        leave(&mut s);
        s.save_first();
        assert!(s.save_preset_modal_open && s.leaving.is_some());
        assert!(!s.poll_leaving() && s.leaving.is_some(), "it waits for the dialog");
        assert!(s.close_top_layer());
        assert!(!s.save_preset_modal_open && s.leaving.is_none());
        assert!(!s.preset_was_saved() && !gone_on(&s));
        assert!(s.client.active_preset_dirty);
    }

    #[test]
    fn a_save_that_fails_stays_put() {
        let mut s = with_two_changed("user");
        leave(&mut s);
        s.save_first();
        let error = serde_json::json!({ "message": "disk full" });
        crate::protocol_ext::apply_extended_message("error", &error, &mut s.client);
        assert!(s.poll_leaving() && s.leaving.is_none());
        assert!(!s.preset_was_saved() && !gone_on(&s));
    }

    #[test]
    fn cancel_changes_nothing_and_dont_save_goes_on() {
        let mut s = with_two_changed("user");
        leave(&mut s);
        s.cancel_confirm();
        assert!(s.leaving.is_none() && s.client.active_preset_dirty && !gone_on(&s));

        leave(&mut s);
        s.go_on_without_saving();
        assert!(gone_on(&s) && s.leaving.is_none() && s.confirm_modal.is_none());
    }

    #[test]
    fn closing_the_app_asks_first() {
        let mut s = with_two_changed("user");
        s.client.pending_app_close = true;
        s.poll_engine();
        assert!(!s.client.pending_app_close);
        let asked = s.confirm_modal.as_ref().expect("asks");
        assert!(matches!(asked.action, ConfirmAction::CloseApp));
        s.cancel_confirm();
        assert!(s.leaving.is_none() && s.client.active_preset_dirty);
    }

    #[test]
    fn a_rig_saved_as_a_copy_is_the_one_taken_out() {
        let mut s = with_two_changed("factory");
        s.client.ext.mixer.active_preset_ids = vec!["mine".into(), "b".into()];
        s.request_rig_removal("mine");
        s.save_first();
        s.client.active_preset_dirty = false;
        show(&mut s, "copy");
        s.client.ext.mixer.active_preset_ids[0] = "copy".into();
        assert!(s.preset_was_saved());
        assert_eq!(s.client.ext.mixer.active_preset_ids, ["b"]);
    }

    #[test]
    fn another_loop_opens_only_once_the_one_playing_is_saved() {
        let mut s = AppState::for_ui_tests();
        let ask = |s: &mut AppState| {
            s.looper_projects_open = true;
            s.client.ext.looper.dirty = true;
            s.ask_to_save("", SaveFirst::Loop, ConfirmAction::LoadLooperProject("x".into()));
            s.save_first();
            s.poll_leaving();
            assert!(s.looper_projects_open);
        };
        ask(&mut s);
        s.client.ext.looper.dirty = false;
        s.poll_leaving();
        assert!(!s.looper_projects_open && s.open_loop_once_saved.is_empty());

        ask(&mut s);
        s.client.ext.looper.notice = "saveFailed".into();
        s.poll_leaving();
        assert!(s.looper_projects_open && s.open_loop_once_saved.is_empty());
    }
}
