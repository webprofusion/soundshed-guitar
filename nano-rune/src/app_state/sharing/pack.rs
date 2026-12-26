//! The pack editor's dialog: opening it, closing it and saving what it holds.

use super::jobs::PackInput;
use super::*;

impl AppState {
    fn open_pack_dialog(&mut self, pack_id: &str, title: &str, description: &str) {
        self.ts_pack_edit_id = pack_id.to_string();
        self.ts_pack_title = TextEdit::new(title);
        self.ts_pack_desc = TextEdit::new(description);
        self.sharing.pack = PackUi {
            busy: self.is_running(Kind::PackSave),
            loading: true,
            status: tr("common.loading2").to_string(),
            ..Default::default()
        };
        self.ts_pack_modal_open = true;
        self.form_filled(OpenForm::Pack);
    }

    /// Opens the pack editor: on a pack, or on a new one with `item_id` in it if that is given.
    pub fn open_pack_editor(&mut self, pack: Option<&crate::model_ext::CommunityItem>, item_id: &str) {
        let id = pack.map_or("", |p| p.id.as_str()).to_string();
        self.open_pack_dialog(
            &id,
            pack.map_or("", |p| p.title.as_str()),
            pack.map_or("", |p| p.description.as_str()),
        );
        let item_id = item_id.to_string();
        self.start_job(Kind::PackLoad, Flow::new(|io| jobs::load_pack(io, id, item_id)));
    }

    /// Opens the pack editor on a new pack of a preset folder's presets.
    pub fn open_folder_pack(&mut self, folder_name: &str, preset_ids: &[String]) {
        if self.client.ext.community_user.is_none() {
            self.tones_tab = TonesTab::Community;
            self.page = Page::Tones;
            self.open_sharing_account();
            self.client.set_toast(tr("library.signInToCreateA"));
            return;
        }

        let presets: Vec<SavedPreset> = preset_ids
            .iter()
            .filter_map(|id| self.client.find_preset_summary(id))
            .map(|p| SavedPreset {
                id: p.id.clone(),
                name: p.name.clone(),
                description: p.description.clone(),
                tags: p.tags.clone(),
                origin_item_id: p.tone_sharing_item_id.clone(),
                ..Default::default()
            })
            .collect();
        self.open_pack_dialog("", folder_name, "");
        self.sharing.pack.folder = Some((folder_name.to_string(), Vec::new()));
        self.sharing.pack.status = tr("toneSharing.loadingYourPresetsOnTone").to_string();
        self.start_job(Kind::PackLoad, Flow::new(|io| jobs::load_folder(io, presets)));
    }

    /// Whether the pack editor may close; it stays while it saves.
    pub fn close_pack_editor(&mut self) {
        if !self.sharing.pack.busy {
            self.ts_pack_modal_open = false;
            self.sharing.running[Kind::PackLoad.slot()] = None;
        }
    }

    pub fn save_sharing_pack(&mut self, publish: bool) {
        if !self.sharing.pack.can_save() || self.is_running(Kind::PackSave) {
            return;
        }

        let title = self.ts_pack_title.text.trim().to_string();
        let pack = &self.sharing.pack;
        let folder: Option<Vec<FolderEntry>> = pack.folder.as_ref().map(|(_, entries)| {
            let chosen = entries.iter().filter(|e| e.checked && !e.blocked);
            chosen.cloned().collect()
        });
        let none_chosen = folder.as_ref().map_or(pack.checked.is_empty(), Vec::is_empty);
        let refused = if self.client.ext.community_user.is_none() {
            "toneSharing.signInFirst"
        } else if title.is_empty() {
            "toneSharing.packTitleIsRequired"
        } else if none_chosen {
            "toneSharing.selectAtLeastOnePreset"
        } else {
            ""
        };
        let Some(member) = self.sharing_member().filter(|_| refused.is_empty()) else {
            self.sharing.pack.status = tr(refused).to_string();
            return;
        };
        let input = PackInput {
            member,
            pack_id: self.ts_pack_edit_id.clone(),
            title,
            description: self.ts_pack_desc.text.trim().to_string(),
            image: self.sharing.pack.picture.as_ref().map(Picture::upload),
            publish,
            item_ids: self.sharing.pack.checked.clone(),
            folder,
            my_items: self.sharing.my_items.clone(),
        };
        self.sharing.pack.status = tr(match (publish, input.pack_id.is_empty()) {
            (false, _) => "toneSharing.savingPack",
            (true, true) => "toneSharing.publishingPack",
            (true, false) => "toneSharing.submittingPackForApproval",
        })
        .to_string();
        self.start_job(Kind::PackSave, Flow::new(|io| jobs::save_pack(io, input)));
    }
}
