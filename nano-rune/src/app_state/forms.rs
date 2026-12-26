//! Dialogs that are filled in and then saved. Closing one with something changed in it asks first.

use super::*;

/// A dialog whose fields are lost when it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenForm {
    SavePreset,
    MultiRig,
    LibraryEdit,
    LibraryBulk,
    Riff,
    CustomEffect,
    Progression,
    Account,
    Publish,
    Pack,
    SharingAdmin,
    InputProfile,
}

impl AppState {
    /// What the form holds, as text to compare.
    fn form_fields(&self, form: OpenForm) -> String {
        let of = |edits: &[&TextEdit]| edits.iter().map(|e| e.text.trim()).collect::<Vec<_>>().join("\u{1f}");

        match form {
            OpenForm::SavePreset => {
                let mut tags: Vec<_> = self.save_preset_selected_tags.iter().collect();
                tags.sort();
                format!(
                    "{} {tags:?} {} {:?}",
                    of(&[&self.save_preset_name, &self.save_preset_desc, &self.save_preset_tags]),
                    self.save_preset_folder_id,
                    self.save_preset_designed_peak,
                )
            }
            OpenForm::MultiRig => {
                let mut tags: Vec<_> = self.multi_rig_save_selected_tags.iter().collect();
                tags.sort();
                let typed = of(&[
                    &self.multi_rig_save_name,
                    &self.multi_rig_save_desc,
                    &self.multi_rig_save_tags,
                ]);
                format!("{typed} {tags:?}")
            }
            OpenForm::LibraryEdit => self
                .lib_ui
                .edit
                .as_ref()
                .map(|d| d.request().1.to_string())
                .unwrap_or_default(),
            OpenForm::LibraryBulk => crate::ui::library::bulk::typed(self),
            OpenForm::Riff => crate::ui::jam::riff_fields(self),
            OpenForm::CustomEffect => {
                let d = &self.wasm_designer;
                format!("{} {}", of(&[&d.name, &d.desc, &d.tags]), d.category)
            }
            OpenForm::Progression => format!(
                "{} {:?}",
                of(&[&self.sg_custom_prog_name, &self.sg_custom_prog_chords]),
                self.sg_custom_prog_list
            ),
            OpenForm::Account => {
                let picked = self.sharing.account.avatar.is_some();
                format!("{} {picked}", of(&[&self.ts_profile_name, &self.ts_profile_bio]))
            }
            OpenForm::InputProfile => of(&[&self.input_levelling_name, &self.input_levelling_desc]),
            OpenForm::Publish => format!(
                "{} {:?}",
                of(&[&self.ts_publish_title, &self.ts_publish_desc]),
                self.ts_publish_selected_tags
            ),
            OpenForm::Pack => {
                let pack = &self.sharing.pack;
                let folder: Option<Vec<bool>> = pack
                    .folder
                    .as_ref()
                    .map(|(_, list)| list.iter().map(|e| e.checked).collect());
                format!(
                    "{} {:?} {folder:?} {}",
                    of(&[&self.ts_pack_title, &self.ts_pack_desc]),
                    pack.checked,
                    pack.picture.is_some()
                )
            }
            OpenForm::SharingAdmin => self.sharing.admin.as_ref().map_or(String::new(), |a| {
                let kept: Vec<bool> = a.items.iter().map(|i| i.kept).collect();
                format!(
                    "{} {:?} {kept:?} {} {}",
                    of(&[&a.title, &a.description, &a.note]),
                    a.tags,
                    a.featured,
                    a.picture.is_some()
                )
            }),
        }
    }

    /// What the form is for, by name.
    fn form_name(&self, form: OpenForm) -> String {
        match form {
            OpenForm::SavePreset => self.save_preset_name.text.clone(),
            OpenForm::MultiRig => self.multi_rig_save_name.text.clone(),
            OpenForm::LibraryEdit => self
                .lib_ui
                .edit
                .as_ref()
                .map(|d| d.name.text.clone())
                .unwrap_or_default(),
            OpenForm::LibraryBulk => crate::ui::library::bulk::open_subject(self),
            OpenForm::Riff => self.jam_riff_save_title.text.clone(),
            OpenForm::CustomEffect => self.wasm_designer.name.text.clone(),
            OpenForm::Progression => self.sg_custom_prog_name.text.clone(),
            OpenForm::Account => self.ts_profile_name.text.clone(),
            OpenForm::Publish => self.ts_publish_title.text.clone(),
            OpenForm::Pack => self.ts_pack_title.text.clone(),
            OpenForm::InputProfile => self.input_levelling_name.text.clone(),
            OpenForm::SharingAdmin => self
                .sharing
                .admin
                .as_ref()
                .map(|a| a.title.text.clone())
                .unwrap_or_default(),
        }
    }

    /// The form has just been filled: what it holds now is not a change.
    pub fn form_filled(&mut self, form: OpenForm) {
        let fields = self.form_fields(form);
        self.form_was.insert(form, fields);
    }

    pub fn form_changed(&self, form: OpenForm) -> bool {
        self.form_was
            .get(&form)
            .is_some_and(|was| *was != self.form_fields(form))
    }

    /// Cancel, × and Escape of a form.
    pub fn close_form(&mut self, form: OpenForm) {
        if !self.form_changed(form) {
            self.drop_form(form);
            return;
        }

        let name = self.form_name(form).trim().to_string();

        // Saving puts these online, or needs the level still to be played.
        if matches!(form, OpenForm::Publish | OpenForm::Pack | OpenForm::InputProfile) {
            self.ask_confirm(
                tr("common.unsavedChanges"),
                name,
                tr("common.discard"),
                ConfirmAction::DropForm(form),
            );
            return;
        }

        self.ask_to_save(
            tr_args("presets.saveTheChangesTo", &[("name", &name)]),
            SaveFirst::Form(form),
            ConfirmAction::DropForm(form),
        );
    }

    /// Closes it as it is.
    pub(super) fn drop_form(&mut self, form: OpenForm) {
        self.form_was.remove(&form);

        match form {
            OpenForm::SavePreset => {
                self.save_preset_modal_open = false;
                self.save_preset_folder_open = false;
                self.stay_put();
            }
            OpenForm::MultiRig => self.multi_rig_save_modal_open = false,
            OpenForm::LibraryEdit => self.lib_ui.edit = None,
            OpenForm::LibraryBulk => self.lib_ui.bulk = None,
            OpenForm::Riff => self.discard_riff_take(),
            OpenForm::CustomEffect => self.wasm_designer.open = false,
            OpenForm::Progression => self.sg_custom_prog_open = false,
            OpenForm::Account => self.ts_auth_modal_open = false,
            OpenForm::Publish => self.ts_publish_modal_open = false,
            OpenForm::Pack => self.close_pack_editor(),
            OpenForm::InputProfile => {
                self.input_levelling_modal_open = false;
                self.proto.stop_input_levelling_training();
            }
            OpenForm::SharingAdmin => self.close_sharing_admin(),
        }
    }

    /// Save, in the question asked on closing. The form stays when something in it is missing.
    pub(super) fn save_form(&mut self, form: OpenForm) {
        match form {
            OpenForm::SavePreset => crate::ui::control_bar::commit_save_preset_modal(self),
            OpenForm::MultiRig => self.save_multi_rig_mix(),
            OpenForm::LibraryEdit => crate::ui::library::edit::save(self),
            OpenForm::LibraryBulk => crate::ui::library::bulk::apply(self),
            OpenForm::Riff => crate::ui::jam::save_riff_window(self),
            OpenForm::CustomEffect => crate::ui::designers::save_custom_effect(self),
            OpenForm::Progression => crate::ui::jam::save_custom_progression(self),
            OpenForm::Account => self.save_sharing_profile(),
            OpenForm::SharingAdmin => self.save_sharing_admin(),
            OpenForm::Publish | OpenForm::Pack | OpenForm::InputProfile => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saving() -> AppState {
        let mut s = AppState::for_ui_tests();
        crate::ui::control_bar::open_save_modal(&mut s, true);
        assert!(s.save_preset_modal_open);
        s
    }

    #[test]
    fn an_untouched_form_closes_without_a_question() {
        let mut s = saving();
        assert!(s.escape(true));
        assert!(!s.save_preset_modal_open && s.confirm_modal.is_none());
    }

    #[test]
    fn a_changed_form_asks_and_cancel_keeps_it() {
        let mut s = saving();
        s.save_preset_name = TextEdit::new("Something else");
        s.escape(true);
        assert!(s.save_preset_modal_open && s.confirm_modal.is_some());

        s.escape(false);
        assert!(s.save_preset_modal_open && s.confirm_modal.is_none());
        assert_eq!(s.save_preset_name.text, "Something else");

        s.escape(true);
        s.go_on_without_saving();
        assert!(!s.save_preset_modal_open && s.confirm_modal.is_none());
    }

    #[test]
    fn saving_from_the_question_closes_the_form() {
        let mut s = saving();
        s.save_preset_name = TextEdit::new("Kept");
        s.escape(true);
        s.save_first();
        assert!(!s.save_preset_modal_open && s.confirm_modal.is_none());
    }

    #[test]
    fn a_publish_dialog_is_never_sent_by_the_question() {
        let mut s = AppState::for_ui_tests();
        s.ts_publish_modal_open = true;
        s.form_filled(OpenForm::Publish);
        s.ts_publish_title = TextEdit::new("New name");
        s.escape(true);
        assert!(s.confirm_modal.as_ref().is_some_and(|q| q.save.is_none()));
        s.go_on_without_saving();
        assert!(!s.ts_publish_modal_open);
    }
}
