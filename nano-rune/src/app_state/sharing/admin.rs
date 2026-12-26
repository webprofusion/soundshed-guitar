//! The moderators' edit window for anyone's preset or pack (`toneSharingPanel/adminEdit.ts`): its
//! details, whether it is featured, a verdict with a note to its creator, and holding the creator
//! so that what they publish next waits for review. The server checks the role on every call.

use super::admin_jobs::{self, SaveInput, VerdictInput};
use super::*;

/// A preset of the pack, and whether it stays in it.
#[derive(Clone, Debug, PartialEq)]
pub struct AdminPackItem {
    pub id: String,
    pub title: String,
    pub kept: bool,
}

#[derive(Default)]
pub struct AdminUi {
    pub is_pack: bool,
    pub id: String,
    /// The record is here; until then nothing can be saved.
    pub loaded: bool,
    pub busy: bool,
    pub status: String,
    pub title: TextEdit,
    pub description: TextEdit,
    pub note: TextEdit,
    /// What is typed in the note is emailed to the creator.
    pub notify: bool,
    pub about: String,
    pub last_note: String,
    pub tags: Vec<String>,
    /// Tags to choose from: the standard ones and those it came with.
    pub all_tags: Vec<String>,
    pub picture: Option<Picture>,
    pub thumbnail_url: String,
    pub items: Vec<AdminPackItem>,
    pub featured: bool,
    was_featured: bool,
    saved_title: String,
    /// draft, pending_review, approved or rejected.
    pub moderation_status: String,
    creator_id: String,
    /// Whether the creator is held; none until that is known.
    pub held: Option<bool>,
    pub hold_busy: bool,
    pub hold_hint: String,
}

impl AdminUi {
    pub fn is_approved(&self) -> bool {
        self.moderation_status == "approved"
    }

    pub fn can_save(&self) -> bool {
        self.loaded && !self.busy
    }

    fn shown_title(&self) -> String {
        let typed = self.title.text.trim();

        if typed.is_empty() { &self.saved_title } else { typed }.to_string()
    }

    /// Fills the fields from the server's answer to a request for the item or pack.
    pub(super) fn show_record(&mut self, reply: &Value) {
        let record = &reply[if self.is_pack { "pack" } else { "item" }];
        let text = |key: &str| record[key].as_str().unwrap_or("").to_string();
        self.saved_title = text("title");
        self.title = TextEdit::new(&self.saved_title);
        self.description = TextEdit::new(text("description"));
        self.thumbnail_url = text("thumbnailUrl");
        self.creator_id = text("creatorUserId");
        self.featured = record["featured"].as_bool().unwrap_or(false);
        self.was_featured = self.featured;
        self.moderation_status = Some(text("moderationStatus"))
            .filter(|status| !status.is_empty())
            .unwrap_or_else(|| "approved".to_string());

        let names = [
            "creatorDisplayName",
            "creatorProfileHandle",
            "creatorEmail",
            "creatorUserId",
        ];
        let creator = names.into_iter().map(text).find(|name| !name.is_empty());
        self.about = tr_args(
            "toneSharing.statusCreator",
            &[
                ("status", &self.moderation_status.replace('_', " ")),
                (
                    "creator",
                    &creator.unwrap_or_else(|| tr("common.unknown").to_lowercase()),
                ),
            ],
        );
        self.last_note = last_note(&record["moderationNote"]);

        let list = |v: &Value| -> Vec<Value> { v.as_array().cloned().unwrap_or_default() };
        self.tags = list(&record["tags"])
            .iter()
            .filter_map(|t| t.as_str().map(String::from))
            .collect();
        let standard = crate::ui_shared::STANDARD_PRESET_TAGS;
        let own = self.tags.iter().filter(|t| !standard.contains(&t.as_str())).cloned();
        self.all_tags = standard.iter().map(|t| t.to_string()).chain(own).collect();
        self.all_tags.sort_by_key(|t| t.to_lowercase());

        let mut items = list(&reply["items"]);
        items.sort_by_key(|i| i["sortOrder"].as_i64().unwrap_or(0));
        self.items = items
            .iter()
            .map(|i| AdminPackItem {
                id: i["itemId"].as_str().unwrap_or("").to_string(),
                title: i["title"].as_str().unwrap_or("").to_string(),
                kept: true,
            })
            .collect();
        self.loaded = true;
        self.status.clear();
    }

    fn show_creator(&mut self, creator: Result<Value, String>) {
        self.hold_busy = false;

        match creator {
            Ok(creator) => {
                self.held = Some(creator["requiresReview"].as_bool().unwrap_or(false));
                self.hold_hint = creator_hint(&creator);
            }
            Err(why) => self.hold_hint = why,
        }
    }
}

/// Which verdicts make sense: only live content is unpublished, only waiting content rejected.
pub fn verdicts_for(status: &str) -> &'static [&'static str] {
    match status {
        "approved" => &["unpublish", "note"],
        "pending_review" => &["approve", "reject", "note"],
        _ => &["approve", "note"],
    }
}

/// The day of a server time ("2026-11-25 10:00:00").
fn server_day(time: &Value) -> &str {
    time.as_str().and_then(|t| t.get(..10)).unwrap_or("")
}

fn last_note(note: &Value) -> String {
    let Some(notes) = note["notes"].as_str().filter(|n| !n.trim().is_empty()) else {
        return String::new();
    };

    let action = match note["action"].as_str().unwrap_or("") {
        "approve" => tr("toneSharing.approved").to_lowercase(),
        "reject" => tr("toneSharing.rejected").to_lowercase(),
        "unpublish" => tr("toneSharing.unpublished").to_lowercase(),
        other => other.to_string(),
    };

    let day = server_day(&note["createdAt"]);
    let when = if day.is_empty() {
        String::new()
    } else {
        format!(", {day}")
    };
    tr_args(
        "toneSharing.lastNote",
        &[("action", &action), ("when", &when), ("notes", &notes)],
    )
}

fn creator_hint(creator: &Value) -> String {
    let day = server_day(&creator["setAt"]);
    let state = if creator["requiresReview"].as_bool() == Some(true) {
        let since = if day.is_empty() {
            String::new()
        } else {
            tr_args("toneSharing.since", &[("since", &day)])
        };
        tr_args("toneSharing.everythingTheyPublishWaitsIn", &[("since", &since)])
    } else {
        tr("toneSharing.whatTheyPublishGoesLive").to_string()
    };
    let counts = |key: &str, noun: &str| {
        let labels = [
            ("approved", "live"),
            ("pending_review", "waiting"),
            ("draft", "draft"),
            ("rejected", "rejected"),
        ];
        let parts: Vec<String> = labels
            .iter()
            .filter_map(|(status, label)| {
                let n = creator[key][status].as_i64().filter(|n| *n > 0)?;
                Some(format!("{n} {label}"))
            })
            .collect();
        (!parts.is_empty()).then(|| format!("{noun}: {}", parts.join(", ")))
    };
    let counts: Vec<String> = [
        counts("items", tr("common.presets")),
        counts("packs", tr("common.packs")),
    ]
    .into_iter()
    .flatten()
    .collect();

    if counts.is_empty() {
        state
    } else {
        format!("{state} {}.", counts.join(" · "))
    }
}

impl AppState {
    pub fn moderate_shared(&mut self, is_pack: bool, id: &str, approve: bool, notes: &str) {
        if self.is_sharing_moderator() {
            let (id, notes) = (id.to_string(), notes.to_string());
            self.start_job(
                Kind::Moderate,
                Flow::new(move |io| jobs::moderate(io, is_pack, id, approve, notes)),
            );
        }
    }

    pub fn feature_shared(&mut self, is_pack: bool, id: &str, featured: bool) {
        if self.is_sharing_moderator() {
            let id = id.to_string();
            self.start_job(
                Kind::Moderate,
                Flow::new(move |io| jobs::set_featured(io, is_pack, id, featured)),
            );
        }
    }

    pub fn open_sharing_admin(&mut self, is_pack: bool, id: &str) {
        if !self.is_sharing_moderator() {
            return;
        }

        self.sharing.admin = Some(Box::new(AdminUi {
            is_pack,
            id: id.to_string(),
            notify: true,
            busy: self.is_running(Kind::Admin),
            status: tr("common.loading2").to_string(),
            hold_hint: tr("toneSharing.loadingCreator").to_string(),
            ..Default::default()
        }));
        self.form_filled(OpenForm::SharingAdmin);
        let id = id.to_string();
        self.start_job(Kind::AdminLoad, Flow::new(move |io| admin_jobs::load(io, is_pack, id)));
    }

    /// The window stays while it saves.
    pub fn close_sharing_admin(&mut self) {
        if self.sharing.admin.as_ref().is_some_and(|a| !a.busy) {
            self.sharing.admin = None;
            self.stop_admin_load();
        }
    }

    fn stop_admin_load(&mut self) {
        if self.is_running(Kind::AdminLoad) {
            self.sharing.running[Kind::AdminLoad.slot()] = None;
        }
    }

    pub fn save_sharing_admin(&mut self) {
        let Some(ui) = self.sharing.admin.as_mut().filter(|a| a.can_save()) else {
            return;
        };
        let title = ui.title.text.trim().to_string();

        if title.is_empty() {
            ui.status = tr("toneSharing.titleIsRequired").to_string();
            return;
        }

        let input = SaveInput {
            is_pack: ui.is_pack,
            id: ui.id.clone(),
            title,
            description: ui.description.text.trim().to_string(),
            tags: ui.tags.clone(),
            image: ui.picture.as_ref().map(Picture::upload),
            // Sent only when something was taken out.
            kept_items: ui
                .items
                .iter()
                .any(|i| !i.kept)
                .then(|| ui.items.iter().filter(|i| i.kept).map(|i| i.id.clone()).collect()),
            featured: (ui.featured != ui.was_featured).then_some(ui.featured),
        };
        self.start_job(Kind::Admin, Flow::new(|io| admin_jobs::save(io, input)));
    }

    pub fn send_sharing_verdict(&mut self, action: &'static str) {
        let Some(ui) = self.sharing.admin.as_mut().filter(|a| a.can_save()) else {
            return;
        };
        let notes = ui.note.text.trim().to_string();

        if action == "note" && notes.is_empty() {
            ui.status = tr("toneSharing.writeANoteToSend").to_string();
            return;
        }

        let input = VerdictInput {
            is_pack: ui.is_pack,
            id: ui.id.clone(),
            title: ui.shown_title(),
            action,
            notes,
            notify: ui.notify,
        };
        self.start_job(Kind::Admin, Flow::new(|io| admin_jobs::give_verdict(io, input)));
    }

    /// Asks first, then deletes anyone's preset or pack: from the window, its card or its view.
    pub fn delete_shared_as_admin(&mut self, is_pack: bool, id: &str, title: &str) {
        if self.is_sharing_moderator() {
            let (id, title) = (id.to_string(), title.to_string());
            self.start_job(
                Kind::Admin,
                Flow::new(move |io| admin_jobs::delete(io, is_pack, id, title)),
            );
        }
    }

    pub fn delete_from_sharing_admin(&mut self) {
        if let Some(ui) = self.sharing.admin.as_ref().filter(|a| a.can_save()) {
            let (is_pack, id, title) = (ui.is_pack, ui.id.clone(), ui.shown_title());
            self.delete_shared_as_admin(is_pack, &id, &title);
        }
    }

    pub fn hold_sharing_creator(&mut self, hold: bool) {
        if self.sharing.running[Kind::AdminHold.slot()].is_some() {
            self.client.set_toast(tr("toneSharing.working"));
            return;
        }

        let Some(ui) = self.sharing.admin.as_mut() else {
            return;
        };

        if ui.held.is_none() || ui.hold_busy || ui.creator_id.is_empty() {
            return;
        }

        ui.hold_busy = true;
        ui.hold_hint = tr(if hold {
            "toneSharing.holdingTheCreatorForReview"
        } else {
            "toneSharing.releasingTheCreator"
        })
        .to_string();
        let creator = ui.creator_id.clone();
        self.start_job(
            Kind::AdminHold,
            Flow::new(move |io| admin_jobs::hold_creator(io, creator, hold)),
        );
    }

    pub(super) fn set_admin_busy(&mut self, busy: bool) {
        if let Some(ui) = &mut self.sharing.admin {
            ui.busy = busy;
        }
    }

    pub(super) fn show_admin_creator(&mut self, id: &str, creator: Result<Value, String>) {
        if let Some(ui) = self.sharing.admin.as_mut().filter(|a| a.creator_id == id) {
            ui.show_creator(creator);
        }
    }

    pub(super) fn show_admin_note_sent(&mut self, said: String, notes: &str) {
        if let Some(ui) = &mut self.sharing.admin {
            let now = crate::layout_rules::iso_now();
            ui.note = TextEdit::new("");
            ui.last_note = last_note(&json!({ "action": "note", "notes": notes, "createdAt": now }));
            ui.status = said;
        }
    }

    /// Something of someone's changed or is gone: the lists are read again, and the pack on view.
    pub(super) fn after_admin_change(&mut self, said: String, deleted: Option<&str>) {
        self.sharing.admin = None;
        self.stop_admin_load();
        self.client.set_toast(said);

        if let Some(pack) = &self.client.ext.community_pack_detail {
            if deleted == Some(pack.id.as_str()) {
                self.client.ext.community_pack_detail = None;
            } else {
                let item = crate::model_ext::CommunityItem {
                    id: pack.id.clone(),
                    kind: "pack".to_string(),
                    title: pack.title.clone(),
                    description: pack.description.clone(),
                    creator_name: pack.creator_name.clone(),
                    thumbnail_url: pack.thumbnail_url.clone(),
                    preset_count: pack.preset_count,
                    ..Default::default()
                };
                self.proto.ts_fetch_pack_detail(&mut self.client, &item);
            }
        }

        self.reload_sharing_lists();
    }
}
