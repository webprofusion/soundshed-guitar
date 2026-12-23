//! Tone sharing dialogs: their state, and the jobs behind them. `jobs.rs` holds what each job
//! does, `flow.rs` how it waits; here the jobs are started, fed and finished.

mod admin;
mod admin_jobs;
mod chain_check;
mod flow;
mod jobs;
mod picture;
#[cfg(test)]
mod tests;

use super::*;
pub use admin::{AdminUi, verdicts_for};
use flow::{Ask, Flow, Note, Reply};
use jobs::{Done, ItemDetails, Member, PackInput, ProfileInput, PublishInput};
pub use jobs::{FolderEntry, MyItem, SavedPreset};
pub use picture::Picture;
use serde_json::{Value, json};

/// How long the engine or the server may take over one step.
const REPLY_TIMEOUT: Duration = Duration::from_secs(180);

type Job = Flow<Result<Done, String>>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    PublishCheck,
    PackLoad,
    Publish,
    PackSave,
    Profile,
    Moderate,
    AdminLoad,
    AdminHold,
    Admin,
}

impl Kind {
    /// A dialog reading its list may be reopened on another; only one job writes at a time.
    fn slot(self) -> usize {
        usize::from(matches!(self, Self::PublishCheck | Self::PackLoad | Self::AdminLoad))
    }
}

enum Waiting {
    /// For the reply with this request id.
    Reply(String, Ask, Instant),
    Confirm,
    Terms,
}

struct Running {
    kind: Kind,
    job: Job,
    waiting: Option<Waiting>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PictureFor {
    Pack,
    Avatar,
    /// The pack in the moderators' window.
    AdminPack,
}

#[derive(Default)]
pub struct PublishUi {
    pub status: String,
    pub busy: bool,
    /// It can't be published as it is; `status` says why.
    pub blocked: bool,
    /// The user's item published from this preset before: publishing again updates it.
    pub existing_title: Option<String>,
    /// Make a new pack with it once it is published.
    pub new_pack: bool,
}

#[derive(Default)]
pub struct PackUi {
    pub status: String,
    pub busy: bool,
    pub loading: bool,
    load_failed: bool,
    /// The ids in the pack, in its order; some may not be among the user's own items.
    pub checked: Vec<String>,
    /// The folder's name and presets, when the pack is made from one.
    pub folder: Option<(String, Vec<FolderEntry>)>,
    pub picture: Option<Picture>,
}

impl PackUi {
    pub fn can_save(&self) -> bool {
        !self.busy && !self.loading && !self.load_failed
    }
}

#[derive(Default)]
pub struct AccountUi {
    pub status: String,
    pub busy: bool,
    pub avatar: Option<Picture>,
    /// Whose profile the fields hold, "" for nobody's.
    profile_of: String,
}

#[derive(Default)]
pub struct SharingUi {
    running: [Option<Running>; 2],
    requests: u64,
    confirmed: bool,
    picking: Option<(String, PictureFor)>,
    pub my_items: Vec<MyItem>,
    pub publish: PublishUi,
    pub pack: PackUi,
    pub account: AccountUi,
    pub admin: Option<Box<AdminUi>>,
    pub terms_open: bool,
    pub terms_ticked: bool,
    /// The preset folder whose menu is open, and where.
    pub folder_menu: Option<(String, f32, f32)>,
    /// The featured pack the arrows have moved the strip to.
    pub strip_at: usize,
}

/// The address that opens an item or pack for anyone.
pub fn share_link(is_pack: bool, id: &str) -> String {
    let kind = if is_pack { "pack" } else { "item" };
    format!("{}{kind}/{id}", app_config::LINK_TONE_SHARING_SHARE)
}

impl AppState {
    pub fn is_signed_in_to_sharing(&self) -> bool {
        self.client.ext.has_sharing_session()
    }

    pub fn is_sharing_moderator(&self) -> bool {
        self.client
            .ext
            .community_user
            .as_ref()
            .is_some_and(|u| u.role == "admin")
    }

    /// Copies the link to an item or pack, and shows it.
    pub fn copy_share_link(&mut self, is_pack: bool, id: &str) {
        let link = share_link(is_pack, id);

        if crate::ui::resource_rows::copy_text_to_clipboard(&link) {
            let copied = tr(if is_pack {
                "toneSharing.packShareLinkCopied"
            } else {
                "toneSharing.shareLinkCopied"
            });
            self.client.set_toast(format!("{copied}: {link}"));
        } else {
            self.client
                .set_toast(format!("{} {link}", tr("toneSharing.copyThisLinkByHand")));
        }
    }

    pub fn open_sharing_account(&mut self) {
        self.reset_profile_fields();
        self.sharing.account.status.clear();
        self.client.ext.community_auth_error.clear();
        self.ts_auth_modal_open = true;
    }

    fn reset_profile_fields(&mut self) {
        let user = self.client.ext.community_user.clone().unwrap_or_default();
        self.ts_profile_name = TextEdit::new(&user.display_name);
        self.ts_profile_bio = TextEdit::new(&user.bio);
        self.sharing.account.avatar = None;
        self.sharing.account.profile_of = user.id;
    }

    fn sharing_member(&self) -> Option<Member> {
        let user = self.client.ext.community_user.as_ref()?;
        let settings = &self.client.ext.app_settings;
        let consent = settings.get(app_config::TONE_SHARING_PUBLISH_CONSENT);
        Some(Member {
            id: user.id.clone(),
            local_consent: consent.cloned().unwrap_or_default(),
        })
    }

    // ── Publish ────────────────────────────────────────────────────────────
    /// Opens the publish dialog's checks for the active preset.
    pub fn check_sharing_publish(&mut self) {
        self.sharing.publish = PublishUi {
            busy: self.is_running(Kind::Publish),
            ..Default::default()
        };
        self.proto.ts_fetch_my_packs(&self.client);
        let (preset, known) = (self.client.active_preset_id.clone(), self.sharing.my_items.clone());
        self.start_job(
            Kind::PublishCheck,
            Flow::new(|io| jobs::check_publish(io, preset, known)),
        );
    }

    pub fn publish_active_preset(&mut self) {
        let ui = &self.sharing.publish;

        if ui.busy || ui.blocked || self.is_running(Kind::Publish) {
            return;
        }

        let preset_id = self.client.active_preset_id.clone();
        let refused = if preset_id.is_empty() {
            Some("toneSharing.noPresetSelected")
        } else if self.client.ext.community_user.is_none() {
            Some("toneSharing.signInFirst")
        } else {
            None
        };
        let Some(member) = self.sharing_member().filter(|_| refused.is_none()) else {
            self.sharing.publish.status = tr(refused.unwrap_or("toneSharing.signInFirst")).to_string();
            return;
        };
        let input = PublishInput {
            member,
            preset_id,
            details: ItemDetails {
                title: self.ts_publish_title.text.trim().to_string(),
                description: self.ts_publish_desc.text.trim().to_string(),
                tags: self.ts_publish_selected_tags.clone(),
            },
            unsaved_edits: self.client.active_preset_dirty,
            my_items: self.sharing.my_items.clone(),
            pack_id: if self.sharing.publish.new_pack {
                String::new()
            } else {
                self.ts_publish_pack_id.clone()
            },
        };
        self.start_job(Kind::Publish, Flow::new(|io| jobs::publish_preset(io, input)));
    }

    // ── Packs ──────────────────────────────────────────────────────────────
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

    // ── Pictures and profile ───────────────────────────────────────────────
    /// Asks for a picture file; the engine answers `packImagePicked`.
    pub fn pick_sharing_picture(&mut self, target: PictureFor) {
        let id = self.next_sharing_request();
        self.proto.send("browsePackImage", json!({ "requestId": id }));
        self.sharing.picking = Some((id, target));
    }

    fn picture_picked(&mut self, target: PictureFor, m: &Value) {
        let text = |key: &str| m[key].as_str().unwrap_or("");

        if m["cancelled"].as_bool() == Some(true) {
            return;
        }

        let picture = if text("error").is_empty() {
            let bytes = crate::protocol_ext::decode_base64_bytes(text("base64"));
            Picture::read(self.assets.image_cache(), text("fileName"), text("mimeType"), bytes)
        } else {
            Err(text("error").to_string())
        };

        let (slot, status) = match target {
            PictureFor::Pack => (&mut self.sharing.pack.picture, &mut self.sharing.pack.status),
            PictureFor::Avatar => (&mut self.sharing.account.avatar, &mut self.sharing.account.status),
            PictureFor::AdminPack => match &mut self.sharing.admin {
                Some(ui) => (&mut ui.picture, &mut ui.status),
                None => return,
            },
        };

        match picture {
            Ok(picture) => {
                *slot = Some(picture);
                status.clear();
            }
            Err(why) => *status = why,
        }
    }

    fn sharing_profile_loaded(&self) -> bool {
        let user = self.client.ext.community_user.as_ref();
        user.is_some_and(|u| u.id == self.sharing.account.profile_of)
    }

    pub fn save_sharing_profile(&mut self) {
        if self.sharing.account.busy || self.is_running(Kind::Profile) {
            return;
        }

        // Without the profile as it is, saving would overwrite it with empty fields.
        if !self.sharing_profile_loaded() {
            self.sharing.account.status = tr("toneSharing.signInToEditYour").to_string();
            return;
        }

        let input = ProfileInput {
            display_name: self.ts_profile_name.text.trim().to_string(),
            bio: self.ts_profile_bio.text.trim().to_string(),
            avatar: self.sharing.account.avatar.as_ref().map(Picture::upload),
        };
        self.sharing.account.status = tr("common.savingProfile").to_string();
        self.start_job(Kind::Profile, Flow::new(|io| jobs::save_profile(io, input)));
    }

    // ── Running the jobs ───────────────────────────────────────────────────
    fn is_running(&self, kind: Kind) -> bool {
        self.sharing.running[kind.slot()]
            .as_ref()
            .is_some_and(|r| r.kind == kind)
    }

    fn set_job_busy(&mut self, kind: Kind, busy: bool) {
        match kind {
            Kind::Publish => self.sharing.publish.busy = busy,
            Kind::PackSave => self.sharing.pack.busy = busy,
            Kind::Profile => self.sharing.account.busy = busy,
            Kind::PackLoad => self.sharing.pack.loading = busy,
            Kind::Admin => self.set_admin_busy(busy),
            Kind::PublishCheck | Kind::Moderate | Kind::AdminLoad | Kind::AdminHold => {}
        }
    }

    fn start_job(&mut self, kind: Kind, job: Job) {
        let slot = kind.slot();

        if slot == 0 && self.sharing.running[0].is_some() {
            self.client.set_toast(tr("toneSharing.working"));
            return;
        }

        self.set_job_busy(kind, true);
        self.sharing.running[slot] = Some(Running {
            kind,
            job,
            waiting: None,
        });
        self.run_job(slot);
    }

    fn next_sharing_request(&mut self) -> String {
        self.sharing.requests += 1;
        format!("{}{}", crate::protocol_ext::SHARING_REQUEST, self.sharing.requests)
    }

    /// Hands the jobs what has arrived and runs them on. True when something changed.
    pub(super) fn poll_sharing(&mut self) -> bool {
        // The account can be opened before the service has said who is signed in.
        if self.ts_auth_modal_open && self.client.ext.community_user.is_some() && !self.sharing_profile_loaded() {
            self.reset_profile_fields();
        }

        let replies = std::mem::take(&mut self.client.ext.sharing_replies);
        let mut changed = !replies.is_empty();

        for m in &replies {
            let id = m["requestId"].as_str().unwrap_or("");

            if let Some((_, target)) = self.sharing.picking.take_if(|(picking, _)| picking == id) {
                self.picture_picked(target, m);
                continue;
            }

            for slot in 0..self.sharing.running.len() {
                let Some(running) = &mut self.sharing.running[slot] else {
                    continue;
                };

                if let Some(Waiting::Reply(_, ask, _)) = running
                    .waiting
                    .take_if(|w| matches!(w, Waiting::Reply(waiting, _, _) if waiting == id))
                {
                    let reply = read_reply(&self.client, &ask, m);
                    running.job.reply(reply);

                    if m["status"].as_i64() == Some(401) {
                        // Tells whether the session has ended, and signs out here if it has.
                        self.proto.ts_auth_me(&mut self.client);
                    }
                }
            }
        }

        for slot in 0..self.sharing.running.len() {
            changed |= self.run_job(slot);
        }

        changed
    }

    /// The user's answer or a missed reply, for a job that waits for one.
    fn settle_wait(&mut self, waiting: &Waiting) -> Option<Reply> {
        match waiting {
            Waiting::Reply(_, ask, since) if since.elapsed() > REPLY_TIMEOUT => {
                let why = tr("toneSharing.timedOutWaitingForThe").to_string();
                Some(match ask {
                    Ask::Preset(_) => Reply::Preset(None),
                    Ask::Archives(_) => Reply::Archives(Err(why)),
                    _ => Reply::Api(Err(flow::ApiError {
                        message: why,
                        ..Default::default()
                    })),
                })
            }
            Waiting::Reply(..) => None,
            // However the dialog was closed, it is a no unless its button was pressed.
            Waiting::Confirm => {
                let open = self
                    .confirm_modal
                    .as_ref()
                    .is_some_and(|c| matches!(c.action, ConfirmAction::SharingYes));
                (!open).then(|| Reply::Answer(std::mem::take(&mut self.sharing.confirmed)))
            }
            Waiting::Terms => {
                (!self.sharing.terms_open).then(|| Reply::Answer(std::mem::take(&mut self.sharing.confirmed)))
            }
        }
    }

    /// Runs a job until it waits again or ends. True when it moved.
    fn run_job(&mut self, slot: usize) -> bool {
        let Some(mut running) = self.sharing.running[slot].take() else {
            return false;
        };

        if let Some(waiting) = &running.waiting {
            let Some(reply) = self.settle_wait(waiting) else {
                self.sharing.running[slot] = Some(running);
                return false;
            };
            running.job.reply(reply);
            running.waiting = None;
        }

        let step = running.job.step();

        for note in running.job.take_notes() {
            self.take_sharing_note(running.kind, note);
        }

        match step {
            Ok(result) => {
                self.set_job_busy(running.kind, false);
                self.finish_job(running.kind, result);
            }
            Err(ask) => {
                running.waiting = ask.map(|ask| self.carry_out(ask));
                self.sharing.running[slot] = Some(running);
            }
        }

        true
    }

    fn carry_out(&mut self, ask: Ask) -> Waiting {
        match &ask {
            Ask::Confirm { title, message, ok } => {
                self.sharing.confirmed = false;
                self.ask_confirm(title, message, ok, ConfirmAction::SharingYes);
                return Waiting::Confirm;
            }
            Ask::Terms => {
                self.sharing.confirmed = false;
                self.sharing.terms_ticked = false;
                self.sharing.terms_open = true;
                return Waiting::Terms;
            }
            _ => {}
        }

        let id = self.next_sharing_request();

        match &ask {
            Ask::Api(call) => self.proto.send_sharing_call(
                &self.client,
                &id,
                call.method,
                &call.path,
                &call.content_type,
                &call.body,
            ),
            Ask::Preset(preset) => self
                .proto
                .send("getPresetById", json!({ "presetId": preset, "requestId": id })),
            // `saved`: the preset as last saved, not with the edits it has now.
            Ask::Archives(preset) => self.proto.send(
                "buildToneSharingPresetArchives",
                json!({ "presetId": preset, "requestId": id, "saved": true }),
            ),
            Ask::Confirm { .. } | Ask::Terms => {}
        }

        Waiting::Reply(id, ask, Instant::now())
    }

    /// The answer to a `ConfirmAction::SharingYes` question, or to the terms.
    pub fn answer_sharing_yes(&mut self) {
        self.sharing.confirmed = true;
        self.sharing.terms_open = false;
    }

    fn set_sharing_status(&mut self, kind: Kind, text: String) {
        match kind {
            Kind::Publish | Kind::PublishCheck if self.ts_publish_modal_open => self.sharing.publish.status = text,
            Kind::PackSave | Kind::PackLoad if self.ts_pack_modal_open => self.sharing.pack.status = text,
            Kind::Profile if self.ts_auth_modal_open => self.sharing.account.status = text,
            Kind::Admin | Kind::AdminLoad if self.sharing.admin.is_some() => {
                self.sharing.admin.iter_mut().for_each(|ui| ui.status = text.clone())
            }
            Kind::PublishCheck | Kind::PackLoad | Kind::AdminLoad => {}
            _ => self.client.set_toast(text),
        }
    }

    fn take_sharing_note(&mut self, kind: Kind, note: Note) {
        match note {
            Note::Status(text) => self.set_sharing_status(kind, text),
            Note::Consent(value) => {
                self.proto
                    .set_app_setting(&mut self.client, app_config::TONE_SHARING_PUBLISH_CONSENT, value)
            }
            Note::PackId(id) => self.ts_pack_edit_id = id,
            Note::AdminRecord(reply) => self.sharing.admin.iter_mut().for_each(|ui| ui.show_record(&reply)),
            Note::Uploaded { preset_id, item } => {
                let entries = self.sharing.pack.folder.iter_mut().flat_map(|(_, entries)| entries);

                for entry in entries.filter(|e| e.preset.id == preset_id) {
                    entry.item_id = Some(item.id.clone());
                    entry.refresh = false;
                }

                self.sharing.my_items.retain(|i| i.id != item.id);
                self.sharing.my_items.push(item);
            }
        }
    }

    fn finish_job(&mut self, kind: Kind, result: Result<Done, String>) {
        let done = match result {
            Ok(done) => done,
            Err(why) => {
                self.sharing.pack.load_failed |= kind == Kind::PackLoad;
                self.set_sharing_status(kind, why);
                return;
            }
        };

        match done {
            Done::PublishChecked { items, problem } => {
                let id = &self.client.active_preset_id;
                let mine = items.iter().find(|i| !id.is_empty() && i.source_preset_id == *id);
                let ui = &mut self.sharing.publish;
                ui.existing_title = mine.map(|i| i.title.clone());
                ui.blocked = !problem.is_empty();

                if !ui.busy {
                    ui.status = match &ui.existing_title {
                        _ if ui.blocked => problem,
                        Some(title) => tr_args("toneSharing.alreadyOnToneSharingAs", &[("title", title)]),
                        None => String::new(),
                    };
                }

                self.sharing.my_items = items;
            }
            Done::Published {
                item_id,
                live,
                updated,
                pack,
            } => self.after_publish(&item_id, live, updated, pack),
            Done::PackLoaded(load) => {
                if let Some((title, description)) = load.details {
                    self.ts_pack_title = TextEdit::new(&title);
                    self.ts_pack_desc = TextEdit::new(&description);
                }

                self.sharing.my_items = load.items;
                self.sharing.pack.checked = load.checked;
                self.sharing.pack.status.clear();
            }
            Done::FolderLoaded(items, entries) => {
                self.sharing.my_items = items;
                self.sharing.pack.status.clear();

                if let Some((_, slot)) = &mut self.sharing.pack.folder {
                    *slot = entries;
                }
            }
            Done::PackDraftSaved => {
                self.set_sharing_status(kind, tr("toneSharing.draftSaved").to_string());
                self.reload_sharing_lists();
            }
            Done::PackPublished(outcome) => {
                self.ts_pack_modal_open = false;
                self.client.set_toast(outcome);
                self.reload_sharing_lists();
            }
            Done::ProfileSaved(user) => {
                self.client.ext.set_community_user(&user);
                self.reset_profile_fields();
                self.set_sharing_status(kind, tr("common.profileSaved").to_string());
                self.reload_sharing_lists();
            }
            Done::AdminCreator(id, creator) => self.show_admin_creator(&id, creator),
            Done::AdminHeld(id, creator, said) => {
                self.show_admin_creator(&id, creator);
                said.into_iter().for_each(|said| self.client.set_toast(said));
            }
            Done::AdminNoteSent(said, notes) => self.show_admin_note_sent(said, &notes),
            Done::AdminChanged { said, deleted } => self.after_admin_change(said, deleted.as_deref()),
            Done::AdminCancelled => {}
            Done::Moderated(said) | Done::Featured(said) => {
                self.client.set_toast(said);
                self.reload_sharing_lists();
            }
        }
    }

    fn after_publish(&mut self, item_id: &str, live: bool, updated: bool, pack: Option<Result<(), String>>) {
        self.ts_publish_modal_open = false;
        let link = share_link(false, item_id);
        let copied = crate::ui::resource_rows::copy_text_to_clipboard(&link);
        let note = tr(match (live, copied) {
            (true, true) => "toneSharing.shareLinkCopied2",
            (true, false) => "toneSharing.openTheItemCardAnd",
            (false, true) => "toneSharing.shareLinkCopiedItOpens",
            (false, false) => "toneSharing.openTheItemCardAndPress",
        });
        let outcome = tr(match (updated, live) {
            (true, true) => "toneSharing.publishedPresetUpdated",
            (true, false) => "toneSharing.presetUpdatedAndSubmittedFor",
            (false, true) => "toneSharing.presetPublished",
            (false, false) => "toneSharing.presetSubmittedForReviewIt",
        });

        let said = match pack {
            None => format!("{outcome}{note}"),
            Some(Ok(())) => tr_args(
                "toneSharing.addedToThePack",
                &[("outcome", &outcome), ("shareNote", &note)],
            ),
            Some(Err(why)) => tr_args(
                "toneSharing.thePackUpdateFailed",
                &[("outcome", &outcome), ("message", &why), ("shareNote", &note)],
            ),
        };

        self.client.set_toast(format!("{said} {link}"));
        self.reload_sharing_lists();

        if self.sharing.publish.new_pack {
            self.open_pack_editor(None, item_id);
        }
    }

    /// Fetches the community lists again after something in them changed.
    pub(super) fn reload_sharing_lists(&mut self) {
        self.proto.ts_fetch_my_packs(&self.client);
        self.client.ext.community_featured.clear();
        self.client.ext.community_page = 1;
        let section = self.tones_community_section.wire_key();
        let query = self.tones_community_search.text.clone();
        self.proto.fetch_community(&mut self.client, section, &query);
    }
}

fn read_reply(client: &ClientState, ask: &Ask, m: &Value) -> Reply {
    let text = |key: &str| m[key].as_str().unwrap_or("");

    match ask {
        Ask::Preset(_) => Reply::Preset(
            Some(&m["preset"])
                .filter(|p| p.is_object())
                .map(|p| chain_check::read_saved_preset(client, p)),
        ),
        Ask::Archives(_) if text("publicBase64").is_empty() => {
            let why = [text("error"), text("message"), tr("app.emptyArchiveGenerated")];
            Reply::Archives(Err(why.into_iter().find(|t| !t.is_empty()).unwrap_or("").to_string()))
        }
        Ask::Archives(_) => {
            let bytes = |key: &str| crate::protocol_ext::decode_base64_bytes(text(key));
            Reply::Archives(Ok((bytes("publicBase64"), bytes("privateBase64"))))
        }
        _ => Reply::Api(flow::read_api_reply(
            m["status"].as_i64().unwrap_or(0),
            text("error"),
            text("bodyText"),
        )),
    }
}
