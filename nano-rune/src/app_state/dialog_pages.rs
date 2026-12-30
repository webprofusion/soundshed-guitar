//! The large dialogs, which a small window shows as pages: in the page's place between the bars, or
//! over the bars too for the editors that need the height. They open and close by the same flags as
//! in a large window, where they are dialogs over the page.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogPage {
    PresetDetails,
    GlobalEq,
    Midi,
    Publish,
    Pack,
    PackDetail,
    CommunityDetails,
    Blend,
    AddModels,
    CustomEffect,
    Composite,
    LayoutDesigner,
    ResourcePicker,
}

impl DialogPage {
    /// Those first that can open others.
    const ALL: [Self; 13] = [
        Self::PresetDetails,
        Self::GlobalEq,
        Self::Midi,
        Self::Publish,
        Self::Pack,
        Self::PackDetail,
        Self::CommunityDetails,
        Self::Blend,
        Self::AddModels,
        Self::CustomEffect,
        Self::Composite,
        Self::LayoutDesigner,
        Self::ResourcePicker,
    ];

    /// Whether it takes the bars' room as well, and leaves only the navigation.
    pub fn is_full_height(self) -> bool {
        matches!(self, Self::CustomEffect | Self::Composite | Self::LayoutDesigner)
    }
}

/// Where the navigation goes once the pages in the way have closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Destination {
    Page(Page),
    Tuner,
    Settings,
    /// The page under them, which has changed already.
    Under,
}

/// What a small window keeps about its dialog pages.
#[derive(Default)]
pub struct DialogPages {
    /// Those open, the last opened at the end.
    stack: Vec<DialogPage>,
    /// The page under them.
    under: Option<Page>,
    /// Under way to somewhere else, with this many still to close: a question may be open.
    leaving: Option<(Destination, usize)>,
    /// The preset loaded when they were last looked at.
    preset_id: String,
}

impl AppState {
    fn dialog_is_open(&self, page: DialogPage) -> bool {
        match page {
            DialogPage::PresetDetails => self.preset_details_id.is_some(),
            DialogPage::GlobalEq => self.global_eq_open,
            DialogPage::Midi => self.midi_modal_open,
            DialogPage::Publish => self.ts_publish_modal_open,
            DialogPage::Pack => self.ts_pack_modal_open,
            DialogPage::PackDetail => self.client.ext.community_pack_detail.is_some(),
            DialogPage::CommunityDetails => self.client.ext.community_item_detail.is_some(),
            DialogPage::Blend => self.blend_editor.open,
            DialogPage::AddModels => {
                self.blend_editor.open && self.blend_editor.edit.as_ref().is_some_and(|e| e.pick.is_some())
            }
            DialogPage::CustomEffect => self.wasm_designer.open,
            DialogPage::Composite => self.composite_editor.open,
            DialogPage::LayoutDesigner => self.layout_designer.open,
            DialogPage::ResourcePicker => self.resource_picker.is_some(),
        }
    }

    /// The dialogs shown as pages, the one on top last. None in a large window.
    pub fn dialog_pages(&self) -> Vec<DialogPage> {
        if self.is_wide() {
            return Vec::new();
        }

        let known = &self.dialog_page_state.stack;
        let new = DialogPage::ALL.iter().filter(|p| !known.contains(p));
        known
            .iter()
            .chain(new)
            .copied()
            .filter(|p| self.dialog_is_open(*p))
            .collect()
    }

    /// The dialog on show in the page's place.
    pub fn dialog_page(&self) -> Option<DialogPage> {
        self.dialog_pages().pop()
    }

    /// Closes one as its close button does, which may ask about changes first.
    pub fn close_dialog(&mut self, page: DialogPage) {
        match page {
            DialogPage::PresetDetails => self.preset_details_id = None,
            DialogPage::GlobalEq => self.global_eq_open = false,
            DialogPage::Midi => {
                self.midi_modal_open = false;
                self.midi_add_target_open = false;
                self.midi_edit_slot_id = None;
                self.after_midi_modal_closed();
            }
            DialogPage::Publish => self.close_form(OpenForm::Publish),
            DialogPage::Pack => self.close_form(OpenForm::Pack),
            DialogPage::PackDetail => self.client.ext.community_pack_detail = None,
            DialogPage::CommunityDetails => {
                self.client.ext.community_item_detail = None;
                self.client.ext.community_item_detail_data = crate::model_ext::CommunityItemDetailData::default();
            }
            DialogPage::Blend | DialogPage::AddModels => crate::ui::designers::request_close_blend_editor(self),
            DialogPage::CustomEffect => self.close_form(OpenForm::CustomEffect),
            DialogPage::Composite => crate::ui::designers::request_close_composite_editor(self),
            DialogPage::LayoutDesigner => crate::ui::designers::request_close_layout_designer(self),
            DialogPage::ResourcePicker => crate::ui::resource_picker::revert_picker(self),
        }
    }

    /// What a button of the navigation does: closes the dialogs shown as pages, and goes there. One
    /// with changes asks first, and the way there goes on with the answer.
    pub fn go_to(&mut self, to: Destination) {
        self.close_all_popovers();

        if self.dialog_page().is_none() {
            self.arrive(to, false);
            return;
        }

        self.dialog_page_state.leaving = Some((to, 0));
        self.keep_leaving();
    }

    /// `from_dialog`: the way there led out of a dialog, so the button of the page under it does not
    /// put that page away too.
    fn arrive(&mut self, to: Destination, from_dialog: bool) {
        match to {
            Destination::Page(page) => self.page = page,
            Destination::Tuner if !(from_dialog && self.tuner_open()) => self.toggle_tuner(),
            Destination::Settings if !(from_dialog && self.page == Page::Settings) => self.toggle_settings(),
            Destination::Tuner | Destination::Settings | Destination::Under => {}
        }

        self.dialog_page_state.under = Some(self.page);
    }

    fn keep_leaving(&mut self) {
        let Some((to, _)) = self.dialog_page_state.leaving else {
            return;
        };

        while let Some(top) = self.dialog_page() {
            let count = self.dialog_pages().len();
            self.close_dialog(top);

            if self.dialog_pages().len() >= count {
                self.dialog_page_state.leaving = Some((to, count));
                return;
            }
        }

        self.dialog_page_state.leaving = None;
        self.arrive(to, true);
    }

    /// Follows the dialogs as they open and close, once a poll. Returns whether what is shown
    /// changed.
    pub(crate) fn sync_dialog_pages(&mut self) -> bool {
        let mut closed = false;

        // The preset strip beside a page can load another preset, and so can MIDI over a dialog.
        if self.dialog_page_state.preset_id != self.client.active_preset_id {
            let now = self.client.active_preset_id.clone();
            let before = std::mem::replace(&mut self.dialog_page_state.preset_id, now);
            // The first to load takes no other's place.
            closed = !before.is_empty() && crate::ui::resource_picker::drop_picker(self);
        }

        self.sync_open_pages() || closed
    }

    fn sync_open_pages(&mut self) -> bool {
        let open = self.dialog_pages();

        if let Some((_, count)) = self.dialog_page_state.leaving {
            if self.confirm_modal.is_some() || (self.layout_designer.open && self.layout_designer.saving) {
                return false;
            }

            if open.len() < count {
                self.keep_leaving();
                self.dialog_page_state.stack = self.dialog_pages();
                return true;
            }

            // Cancelled: it stays, and so does the way there.
            self.dialog_page_state.leaving = None;
        }

        let state = &mut self.dialog_page_state;
        let same = !open.is_empty() && open == state.stack;
        let opened = open.last().is_some_and(|top| !state.stack.contains(top));
        let before = state.under.replace(self.page);
        state.stack = open;

        if opened {
            return self.put_menus_away();
        }

        let Some(before) = before.filter(|before| same && *before != self.page) else {
            return false;
        };

        // Something else chose a page, which the dialog would hide.
        let to = if self.page == Page::Tuner {
            Destination::Under
        } else {
            Destination::Page(std::mem::replace(&mut self.page, before))
        };
        self.dialog_page_state.under = Some(self.page);
        self.go_to(to);
        true
    }

    /// The menus a dialog can be opened from, which would lie over it as a page.
    fn put_menus_away(&mut self) -> bool {
        let menus = [
            &mut self.preset_chooser_open,
            &mut self.preset_extra_menu_open,
            &mut self.controls_sheet_open,
            &mut self.options_sheet_open,
            &mut self.command_palette_open,
        ];
        let mut any = self.preset_chooser_menu.take().is_some();

        for menu in menus {
            any |= std::mem::take(menu);
        }

        any
    }

    /// Puts it on top when it opens next, on something else than before.
    pub(super) fn forget_dialog_page(&mut self, page: DialogPage) {
        self.dialog_page_state.stack.retain(|p| *p != page);
    }

    /// A phone on its side, where a dialog's page has little more height than a few rows.
    pub fn is_short(&self) -> bool {
        !self.is_wide() && self.viewport[1] < 440.0
    }

    /// Whether a page is low and has the width to put its parts side by side.
    pub fn is_low_page(&self) -> bool {
        self.is_short() && self.compact_strip_width() >= 560.0
    }

    /// The space a dialog leaves round its title, body and buttons: little where height is short.
    pub fn dialog_pad(&self, pad: f32) -> f32 {
        if self.is_short() { (pad * 0.4).round() } else { pad }
    }

    /// The width a dialog's content has: the page's where it is one.
    pub fn dialog_w(&self, w: f32) -> f32 {
        if self.is_wide() {
            self.fit_w(w)
        } else {
            self.compact_strip_width()
        }
    }
}
