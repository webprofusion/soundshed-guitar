//! The tone sharing jobs that write to the server, step for step as the WebView's
//! `toneSharingPanel/` (publish.ts, packEditor.ts, folderPack.ts, consent.ts, account.ts,
//! assets.ts). Nothing here sends: see `flow.rs`.

use super::admin_jobs::send_verdict;
use super::flow::{ApiCall, ApiError, Io, Note};
use crate::i18n::{tr, tr_args};
use crate::layout_rules::iso_now;
use serde_json::{Value, json};

/// `TONE_SHARING_PUBLISH_CONSENT_VERSION` in toneSharingPanel/state.ts.
pub const PUBLISH_CONSENT_VERSION: i64 = 1;

/// One of the user's own items on tone sharing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MyItem {
    pub id: String,
    pub title: String,
    /// The local preset it was published from; empty on items from before that was kept.
    pub source_preset_id: String,
    pub moderation_status: String,
}

impl MyItem {
    pub fn parse(v: &Value) -> Option<Self> {
        let text = |key: &str| v[key].as_str().unwrap_or("").to_string();
        Some(Self {
            id: v["id"].as_str().filter(|id| !id.is_empty())?.to_string(),
            title: text("title"),
            source_preset_id: text("sourcePresetId"),
            moderation_status: text("moderationStatus"),
        })
    }

    fn list(reply: &Value) -> Vec<Self> {
        let items = reply["items"].as_array().or_else(|| reply.as_array());
        items.into_iter().flatten().filter_map(Self::parse).collect()
    }
}

/// A preset as last saved, and what stops it from being published.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    /// It has an input, an output and an effect.
    pub has_chain: bool,
    /// The first fault in its signal chain (`chain_check.rs`); empty when it has none.
    pub chain_problem: String,
    /// The item it was installed from; empty for the user's own.
    pub origin_item_id: String,
}

impl SavedPreset {
    pub fn title(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ItemDetails {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
}

/// The signed-in user, and the consent the settings remember (`toneSharing.publishConsent`).
#[derive(Clone, Debug, Default)]
pub struct Member {
    pub id: String,
    pub local_consent: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    /// The publish dialog's facts: the user's items, and why this preset can't be published.
    PublishChecked {
        items: Vec<MyItem>,
        problem: String,
    },
    Published {
        item_id: String,
        live: bool,
        updated: bool,
        /// The pack it was to go in, and the error if it did not.
        pack: Option<Result<(), String>>,
    },
    PackLoaded(PackLoad),
    FolderLoaded(Vec<MyItem>, Vec<FolderEntry>),
    PackDraftSaved,
    PackPublished(String),
    ProfileSaved(Value),
    Moderated(String),
    Featured(String),
    /// The creator of what the moderators' window shows, by id, and how they are held.
    AdminCreator(String, Result<Value, String>),
    /// The same after changing it, and what to say of that.
    AdminHeld(String, Result<Value, String>, Option<&'static str>),
    /// What to say, and the note.
    AdminNoteSent(String, String),
    AdminChanged {
        said: String,
        deleted: Option<String>,
    },
    AdminCancelled,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackLoad {
    pub items: Vec<MyItem>,
    pub details: Option<(String, String)>,
    /// The ids in the pack, in its order.
    pub checked: Vec<String>,
}

/// A preset of the folder a pack is made from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderEntry {
    pub preset: SavedPreset,
    /// The user's item it already is.
    pub item_id: Option<String>,
    /// Its item gets the preset's content again when the pack is saved.
    pub refresh: bool,
    /// Installed from somebody else's item, so it can't be uploaded as the user's own.
    pub blocked: bool,
    pub checked: bool,
}

pub struct PublishInput {
    pub member: Member,
    pub preset_id: String,
    pub details: ItemDetails,
    pub unsaved_edits: bool,
    /// The user's items as last seen, should the list not load.
    pub my_items: Vec<MyItem>,
    /// A draft pack to add it to; empty for none.
    pub pack_id: String,
}

#[derive(Default)]
pub struct PackInput {
    pub member: Member,
    /// The pack being edited; empty for a new one.
    pub pack_id: String,
    pub title: String,
    pub description: String,
    pub image: Option<(String, Vec<u8>)>,
    pub publish: bool,
    pub item_ids: Vec<String>,
    /// The checked presets, when the pack is made from a folder.
    pub folder: Option<Vec<FolderEntry>>,
    pub my_items: Vec<MyItem>,
}

pub struct ProfileInput {
    pub display_name: String,
    pub bio: String,
    /// A new picture (type and bytes); None leaves the one there is.
    pub avatar: Option<(String, Vec<u8>)>,
}

fn message(error: ApiError) -> String {
    error.message
}

/// Whether the server put it live at once; a held creator's tones wait for review. An older
/// server says nothing.
fn is_live(published: &Value) -> bool {
    published["moderationStatus"].as_str().unwrap_or("approved") == "approved"
}

/// Makes sure the user has accepted the Share Preset Terms, asking when they have not.
pub async fn ensure_consent(io: &Io, member: &Member) -> Result<(), String> {
    let local_copy = |status: &Value| {
        let at = status["acceptedAt"].as_str().map_or_else(iso_now, String::from);
        json!({ "version": status["version"], "acceptedAt": at, "userId": member.id })
    };
    let remote = io.api(ApiCall::get("/share-consent/status")).await.map_err(message)?;

    if remote["accepted"].as_bool() == Some(true) {
        let local = &member.local_consent;
        let user = local["userId"].as_str().unwrap_or("");
        let known = !local["acceptedAt"].as_str().unwrap_or("").is_empty()
            && local["version"].as_f64().unwrap_or(0.0) >= remote["version"].as_f64().unwrap_or(0.0)
            && (user.is_empty() || user == member.id);

        if !known {
            io.note(Note::Consent(local_copy(&remote)));
        }

        return Ok(());
    }

    if !io.terms().await {
        return Err(tr("toneSharing.toneSharingConsentIsRequired").to_string());
    }

    let accept = json!({ "version": PUBLISH_CONSENT_VERSION });
    let stored = io
        .api(ApiCall::json("POST", "/share-consent/accept", &accept))
        .await
        .map_err(message)?;
    io.note(Note::Consent(local_copy(&stored)));
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemMatch {
    /// Published from this very preset.
    Preset(MyItem),
    /// An older item with the same name and no link to a preset: a guess to confirm.
    Title(MyItem),
}

impl ItemMatch {
    fn item(&self) -> &MyItem {
        match self {
            Self::Preset(item) | Self::Title(item) => item,
        }
    }
}

/// The user's item this preset already is (`findPublishedItemForPreset` in itemUpload.ts).
pub fn find_published_item(preset: &SavedPreset, items: &[MyItem], include_rejected: bool) -> Option<ItemMatch> {
    if let Some(item) = items
        .iter()
        .find(|i| !preset.id.is_empty() && i.source_preset_id == preset.id)
    {
        return Some(ItemMatch::Preset(item.clone()));
    }

    let title = preset.title().trim().to_lowercase();

    if title.is_empty() {
        return None;
    }

    items
        .iter()
        .filter(|i| i.source_preset_id.is_empty() && i.title.trim().to_lowercase() == title)
        .filter(|i| include_rejected || i.moderation_status != "rejected")
        .min_by_key(|i| match i.moderation_status.as_str() {
            "approved" => 0,
            "draft" => 2,
            "rejected" => 3,
            _ => 1,
        })
        .map(|i| ItemMatch::Title(i.clone()))
}

/// The preset's body for `/items` (a new item) or `/items/{id}` (the user's existing one).
fn item_call(existing: Option<&str>, preset_id: &str, details: &ItemDetails, public: &str, private: &str) -> ApiCall {
    let mut body = json!({
        "title": details.title,
        "description": details.description,
        "payloadAssetId": public,
        "privatePayloadAssetId": private,
        "sourcePresetId": preset_id,
    });

    if existing.is_some() || !details.tags.is_empty() {
        body["tags"] = json!(details.tags);
    }

    match existing {
        Some(id) => ApiCall::json("PATCH", format!("/items/{id}"), &body),
        None => {
            body["type"] = json!("preset");
            ApiCall::json("POST", "/items", &body)
        }
    }
}

/// Uploads the preset's archives and makes, or updates, its item. An item made this way is a
/// draft until it is published. Returns it, and whether one that was there was updated.
async fn upload_preset(
    io: &Io,
    preset_id: &str,
    details: &ItemDetails,
    existing: Option<&str>,
) -> Result<(MyItem, bool), String> {
    let (public, private) = io.archives(preset_id).await?;

    if public.is_empty() || private.is_empty() {
        return Err(tr("app.emptyArchiveGenerated").to_string());
    }

    let public = io.upload("item_payload", "application/zip", public).await?;
    let private = io.upload("item_payload", "application/zip", private).await?;
    let reply = io
        .api(item_call(existing, preset_id, details, &public, &private))
        .await
        .map_err(message)?;
    let item = MyItem::parse(&reply["item"]).ok_or_else(|| tr("toneSharing.serverReturnedNoItem").to_string())?;
    let updated = existing.is_some() || reply["updated"].as_bool() == Some(true);
    Ok((item, updated))
}

async fn my_items(io: &Io) -> Result<Vec<MyItem>, String> {
    let reply = io.api(ApiCall::get("/items/me/list")).await.map_err(message)?;
    Ok(MyItem::list(&reply))
}

/// Why a preset can't be published, "" when it can.
fn publish_problem(preset: &SavedPreset) -> String {
    if !preset.has_chain {
        tr("toneSharing.presetMustHaveASignal").to_string()
    } else if !preset.chain_problem.is_empty() {
        tr_args("toneSharing.cantPublishYet", &[("chainProblem", &preset.chain_problem)])
    } else {
        String::new()
    }
}

/// Reads what the publish dialog shows as it opens.
pub async fn check_publish(io: Io, preset_id: String, known: Vec<MyItem>) -> Result<Done, String> {
    let problem = io
        .preset(&preset_id)
        .await
        .map(|preset| publish_problem(&preset))
        .unwrap_or_default();
    let items = my_items(&io).await.unwrap_or(known);
    Ok(Done::PublishChecked { items, problem })
}

pub async fn publish_preset(io: Io, input: PublishInput) -> Result<Done, String> {
    let not_published = || Err(tr("toneSharing.notPublished").to_string());
    let failed = |message: String| tr_args("toneSharing.publishFailed", &[("message", &message)]);
    let Some(preset) = io.preset(&input.preset_id).await else {
        return Err(tr("toneSharing.noPresetSelected").to_string());
    };
    let mut details = input.details;

    if details.title.is_empty() {
        details.title = preset.title().to_string();
    }

    if details.description.is_empty() {
        details.description = preset.description.clone();
    }

    // The chain is checked before consent is asked for, so nobody agrees to publish a preset that
    // is then refused.
    let problem = publish_problem(&preset);

    if !problem.is_empty() {
        return Err(problem);
    }

    if input.unsaved_edits
        && !io
            .confirm(
                tr("common.unsavedChanges"),
                tr("toneSharing.publishUploadsTheSavedVersion").to_string(),
                tr("toneSharing.publishSavedVersion"),
            )
            .await
    {
        return not_published();
    }

    if let Err(why) = ensure_consent(&io, &input.member).await {
        return Err(tr_args("toneSharing.publishCancelled", &[("message", &why)]));
    }

    let items = my_items(&io).await.unwrap_or(input.my_items);
    let existing = find_published_item(&preset, &items, true);

    if let Some(ItemMatch::Title(item)) = &existing {
        let question = tr_args("toneSharing.youAlreadyHaveOnTone", &[("title", &item.title)]);

        if !io
            .confirm(tr("toneSharing.updatePublishedPreset"), question, tr("common.update"))
            .await
        {
            return not_published();
        }
    }

    io.status(tr(if existing.is_some() {
        "toneSharing.updatingPreset"
    } else {
        "toneSharing.uploadingPreset"
    }));
    let existing = existing.as_ref().map(|m| m.item().id.as_str());
    let (item, updated) = upload_preset(&io, &input.preset_id, &details, existing)
        .await
        .map_err(failed)?;
    let published = io
        .api(ApiCall::bare("POST", format!("/items/{}/publish", item.id)))
        .await
        .map_err(|e| failed(e.message))?;
    let pack = if input.pack_id.is_empty() {
        None
    } else {
        Some(add_to_pack(&io, &input.pack_id, &item.id).await)
    };
    Ok(Done::Published {
        item_id: item.id,
        live: is_live(&published),
        updated,
        pack,
    })
}

/// The ids in a pack, in its order.
fn pack_item_ids(reply: &Value) -> Vec<String> {
    let items = reply["items"].as_array().into_iter().flatten();
    items
        .filter_map(|it| it["itemId"].as_str().or_else(|| it["id"].as_str()).map(String::from))
        .collect()
}

async fn add_to_pack(io: &Io, pack_id: &str, item_id: &str) -> Result<(), String> {
    let pack = io
        .api(ApiCall::get(format!("/packs/{pack_id}")))
        .await
        .map_err(message)?;
    let mut ids = pack_item_ids(&pack);

    if !ids.iter().any(|id| id == item_id) {
        ids.push(item_id.to_string());
    }

    let body = json!({ "itemIds": ids });
    io.api(ApiCall::json("POST", format!("/packs/{pack_id}/items"), &body))
        .await
        .map(|_| ())
        .map_err(message)
}

/// Reads the pack editor's list, and the pack itself when one is being edited.
pub async fn load_pack(io: Io, pack_id: String, pre_checked: String) -> Result<Done, String> {
    let failed = |message: String| tr_args("common.loadFailed", &[("message", &message)]);
    let mut load = PackLoad::default();

    if !pack_id.is_empty() {
        let reply = io
            .api(ApiCall::get(format!("/packs/{pack_id}")))
            .await
            .map_err(|e| failed(e.message))?;
        let text = |key: &str| reply["pack"][key].as_str().unwrap_or("").to_string();

        // Without its title and list the save would empty them.
        if !reply["pack"].is_object() || !reply["items"].is_array() {
            return Err(failed(tr("toneSharing.invalidPackResponse").to_string()));
        }

        load.details = Some((text("title"), text("description")));
        load.checked = pack_item_ids(&reply);
    }

    if !pre_checked.is_empty() && !load.checked.contains(&pre_checked) {
        load.checked.push(pre_checked);
    }

    load.items = my_items(&io).await.map_err(failed)?;
    Ok(Done::PackLoaded(load))
}

/// Pairs a folder's presets with the user's items they already are (`matchFolderPresetsToItems`).
pub fn match_folder(presets: Vec<SavedPreset>, items: &[MyItem]) -> Vec<FolderEntry> {
    presets
        .into_iter()
        .map(|preset| {
            let origin = preset.origin_item_id.clone();

            if !origin.is_empty() {
                let own = items.iter().any(|i| i.id == origin);
                return FolderEntry {
                    preset,
                    item_id: own.then_some(origin),
                    refresh: false,
                    blocked: !own,
                    checked: own,
                };
            }

            let item_id = find_published_item(&preset, items, false).map(|m| m.item().id.clone());
            FolderEntry {
                preset,
                refresh: item_id.is_some(),
                item_id,
                blocked: false,
                checked: true,
            }
        })
        .collect()
}

/// Reads the folder's presets in full, one that won't load being taken as it is listed.
pub async fn load_folder(io: Io, presets: Vec<SavedPreset>) -> Result<Done, String> {
    let items = my_items(&io)
        .await
        .map_err(|message| tr_args("common.loadFailed", &[("message", &message)]))?;
    let mut full = Vec::with_capacity(presets.len());

    for listed in presets {
        let origin = listed.origin_item_id.clone();
        let mut preset = io.preset(&listed.id).await.unwrap_or(listed);
        preset.origin_item_id = origin;
        full.push(preset);
    }

    let entries = match_folder(full, &items);
    Ok(Done::FolderLoaded(items, entries))
}

/// Uploads the checked presets that need it, as drafts or onto their items, and returns the
/// item of each. All are checked first, so a faulty one does not leave half a folder uploaded.
async fn upload_folder(io: &Io, entries: &[FolderEntry], drafts: &mut Vec<String>) -> Result<Vec<String>, String> {
    let pending = |e: &&FolderEntry| e.item_id.is_none() || e.refresh;

    if let Some(e) = entries.iter().filter(pending).find(|e| !e.preset.has_chain) {
        return Err(tr_args(
            "toneSharing.hasNoEffectsInIts",
            &[("preset", &e.preset.title())],
        ));
    }

    if let Some(e) = entries
        .iter()
        .filter(pending)
        .find(|e| !e.preset.chain_problem.is_empty())
    {
        return Err(tr_args(
            "toneSharing.cantBePublishedFixIt",
            &[("preset", &e.preset.title()), ("chainProblem", &e.preset.chain_problem)],
        ));
    }

    let count = entries.iter().filter(pending).count();
    let mut uploaded = 0;
    let mut ids = Vec::with_capacity(entries.len());

    for entry in entries {
        if let (Some(id), false) = (&entry.item_id, entry.refresh) {
            ids.push(id.clone());
            continue;
        }

        uploaded += 1;
        let doing = tr(if entry.item_id.is_some() {
            "toneSharing.updating"
        } else {
            "toneSharing.uploading"
        });
        io.status(tr_args(
            "toneSharing.presetOf",
            &[
                ("itemId", &doing),
                ("uploaded", &uploaded),
                ("count", &count),
                ("preset", &entry.preset.title()),
            ],
        ));
        let details = ItemDetails {
            title: entry.preset.title().to_string(),
            description: entry.preset.description.clone(),
            tags: entry.preset.tags.clone(),
        };
        let (mut item, _) = upload_preset(io, &entry.preset.id, &details, entry.item_id.as_deref()).await?;

        if item.moderation_status.is_empty() {
            item.moderation_status = "draft".to_string();
        }

        drafts.retain(|id| *id != item.id);

        if item.moderation_status == "draft" {
            drafts.push(item.id.clone());
        }

        ids.push(item.id.clone());
        io.note(Note::Uploaded {
            preset_id: entry.preset.id.clone(),
            item,
        });
    }

    Ok(ids)
}

pub async fn save_pack(io: Io, input: PackInput) -> Result<Done, String> {
    let action = tr(if input.publish { "common.publish" } else { "common.save" });
    let failed = |message: String| tr_args("common.failed", &[("action", &action), ("message", &message)]);
    let mut pack_id = input.pack_id;

    // A creator has one pack per title: making the same pack again updates the one already there.
    if pack_id.is_empty() {
        let mine = io
            .api(ApiCall::get("/packs/me/list"))
            .await
            .map_err(|e| tr_args("toneSharing.couldNotCheckYourPacks", &[("message", &e.message)]))?;
        let wanted = input.title.trim().to_lowercase();
        let title = |pack: &Value| pack["title"].as_str().unwrap_or("").to_string();
        let same = mine["packs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| title(p).trim().to_lowercase() == wanted);

        if let Some(pack) = same {
            let question = tr_args("toneSharing.youAlreadyHaveAPack", &[("title", &title(pack))]);
            let update = io
                .confirm(tr("toneSharing.updatePack"), question, tr("common.update"))
                .await;

            if !update {
                return Err(tr("toneSharing.notSaved").to_string());
            }

            pack_id = pack["id"].as_str().unwrap_or("").to_string();
            io.note(Note::PackId(pack_id.clone()));
        }
    }

    let updating = !pack_id.is_empty();
    let uploads = |e: &FolderEntry| e.item_id.is_none() || e.refresh;

    if input.folder.iter().flatten().any(uploads)
        && let Err(why) = ensure_consent(&io, &input.member).await
    {
        return Err(tr_args(
            "toneSharing.cancelled",
            &[("publish", &action), ("message", &why)],
        ));
    }

    io.status(tr(if updating {
        "common.saving"
    } else {
        "toneSharing.creatingPack"
    }));
    let mut drafts: Vec<String> = input
        .my_items
        .iter()
        .filter(|i| i.moderation_status == "draft")
        .map(|i| i.id.clone())
        .collect();

    let item_ids = match &input.folder {
        Some(entries) => upload_folder(&io, entries, &mut drafts).await.map_err(failed)?,
        None => input.item_ids,
    };

    let mut body = json!({ "title": input.title, "description": input.description });

    if let Some((mime, bytes)) = input.image {
        body["thumbnailAssetId"] = json!(io.upload("thumbnail", &mime, bytes).await.map_err(failed)?);
    }

    if updating {
        io.api(ApiCall::json("PATCH", format!("/packs/{pack_id}"), &body))
            .await
            .map_err(|e| failed(e.message))?;
    } else {
        let made = match io.api(ApiCall::json("POST", "/packs", &body)).await {
            Ok(made) => made,
            // Made since the check above (another device): save again and it is updated.
            Err(e) if e.code == "PACK_EXISTS" && e.details["packId"].is_string() => {
                io.note(Note::PackId(e.details["packId"].as_str().unwrap_or("").to_string()));
                return Err(failed(tr_args(
                    "toneSharing.pressAgainToUpdateIt",
                    &[("message", &e.message), ("publish", &action)],
                )));
            }
            Err(e) => return Err(failed(e.message)),
        };

        pack_id = made["pack"]["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| failed(tr("toneSharing.serverReturnedNoPackId").to_string()))?
            .to_string();
        io.note(Note::PackId(pack_id.clone()));
    }

    let items = json!({ "itemIds": item_ids });
    io.api(ApiCall::json("POST", format!("/packs/{pack_id}/items"), &items))
        .await
        .map_err(|e| failed(e.message))?;

    if !input.publish {
        return Ok(Done::PackDraftSaved);
    }

    // A draft item in the pack would never reach the moderators, so it goes with the pack.
    for id in item_ids.iter().filter(|id| drafts.contains(id)) {
        io.api(ApiCall::bare("POST", format!("/items/{id}/publish")))
            .await
            .map_err(|e| failed(e.message))?;
    }

    let published = io
        .api(ApiCall::bare("POST", format!("/packs/{pack_id}/publish")))
        .await
        .map_err(|e| failed(e.message))?;
    let outcome = tr(match (updating, is_live(&published)) {
        (true, true) => "toneSharing.publishedPackUpdated",
        (true, false) => "toneSharing.packUpdatedAndSubmittedFor",
        (false, true) => "toneSharing.packPublished",
        (false, false) => "toneSharing.packSubmittedForReviewIt",
    });
    Ok(Done::PackPublished(outcome.to_string()))
}

pub async fn save_profile(io: Io, input: ProfileInput) -> Result<Done, String> {
    let failed = |message: String| tr_args("toneSharing.profileSaveFailed", &[("message", &message)]);
    let mut body = json!({ "displayName": input.display_name, "bio": input.bio });

    if let Some((mime, bytes)) = input.avatar {
        io.status(tr("toneSharing.uploadingAvatar"));
        body["avatarAssetId"] = json!(io.upload("thumbnail", &mime, bytes).await.map_err(failed)?);
    }

    let reply = io
        .api(ApiCall::json("PATCH", "/auth/profile", &body))
        .await
        .map_err(|e| failed(e.message))?;

    if !reply["user"].is_object() {
        return Err(failed(tr("toneSharing.profileResponseMissingUser").to_string()));
    }

    Ok(Done::ProfileSaved(reply["user"].clone()))
}

pub(super) fn listing(is_pack: bool) -> &'static str {
    if is_pack { "packs" } else { "items" }
}

/// A moderator's approve or reject; the creator is emailed.
pub async fn moderate(io: Io, is_pack: bool, id: String, approve: bool, notes: String) -> Result<Done, String> {
    let action = if approve { "approve" } else { "reject" };
    send_verdict(&io, is_pack, &id, action, &notes, true)
        .await
        .map(Done::Moderated)
        .map_err(|message| tr_args("toneSharing.moderationFailed", &[("message", &message)]))
}

pub async fn set_featured(io: Io, is_pack: bool, id: String, featured: bool) -> Result<Done, String> {
    let body = json!({ "featured": featured });
    io.api(ApiCall::json(
        "PATCH",
        format!("/{}/{id}/featured", listing(is_pack)),
        &body,
    ))
    .await
    .map_err(|e| tr_args("toneSharing.featureChangeFailed", &[("message", &e.message)]))?;
    let said = tr(if featured {
        "toneSharing.featuredOnTheHomePage"
    } else {
        "toneSharing.removedFromTheHomePage"
    });
    Ok(Done::Featured(said.to_string()))
}
