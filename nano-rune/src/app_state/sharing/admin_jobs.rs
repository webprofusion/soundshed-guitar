//! The jobs of the moderators' edit window (`admin.rs`). Nothing here sends: see `flow.rs`.

use super::flow::{ApiCall, Io, Note};
use super::jobs::{Done, listing};
use crate::i18n::{tr, tr_args};
use crate::protocol_ext::url_encode;
use serde_json::{Value, json};

#[derive(Default)]
pub struct SaveInput {
    pub is_pack: bool,
    pub id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub image: Option<(String, Vec<u8>)>,
    /// What stays in the pack, when something was taken out.
    pub kept_items: Option<Vec<String>>,
    /// Set when it changes.
    pub featured: Option<bool>,
}

pub struct VerdictInput {
    pub is_pack: bool,
    pub id: String,
    pub title: String,
    /// approve, reject, unpublish or note.
    pub action: &'static str,
    pub notes: String,
    pub notify: bool,
}

fn kind_name(is_pack: bool) -> &'static str {
    tr(if is_pack { "common.pack" } else { "common.preset" })
}

/// The item or pack, then its creator's review setting.
pub async fn load(io: Io, is_pack: bool, id: String) -> Result<Done, String> {
    let reply = io
        .api(ApiCall::get(format!("/{}/{id}", listing(is_pack))))
        .await
        .map_err(|e| tr_args("common.loadFailed", &[("message", &e.message)]))?;
    let record = &reply[if is_pack { "pack" } else { "item" }];
    let creator_id = record["creatorUserId"].as_str().unwrap_or("").to_string();
    io.note(Note::AdminRecord(reply));

    if creator_id.is_empty() {
        let unknown = tr("toneSharing.theCreatorIsNotKnown").to_string();
        return Ok(Done::AdminCreator(creator_id, Err(unknown)));
    }

    let path = format!("/admin/creators/{}", url_encode(&creator_id));
    let creator = io
        .api(ApiCall::get(path))
        .await
        .map(|reply| reply["creator"].clone())
        .map_err(|e| {
            tr_args(
                "toneSharing.creatorReviewSettingUnavailable",
                &[("message", &e.message)],
            )
        });
    Ok(Done::AdminCreator(creator_id, creator))
}

pub async fn hold_creator(io: Io, creator_id: String, hold: bool) -> Result<Done, String> {
    let path = format!("/admin/creators/{}", url_encode(&creator_id));
    let creator = io
        .api(ApiCall::json("PUT", path, &json!({ "requiresReview": hold })))
        .await
        .map(|reply| reply["creator"].clone())
        .map_err(|e| tr_args("toneSharing.couldNotChangeIt", &[("message", &e.message)]));
    let said = creator.is_ok().then(|| {
        tr(if hold {
            "toneSharing.creatorHeldWhatTheyPublish"
        } else {
            "toneSharing.creatorReleasedWhatTheyPublish"
        })
    });
    Ok(Done::AdminHeld(creator_id, creator, said))
}

pub async fn save(io: Io, input: SaveInput) -> Result<Done, String> {
    let failed = |message: String| tr_args("common.saveFailed", &[("message", &message)]);
    let path = format!("/{}/{}", listing(input.is_pack), input.id);
    let mut body = json!({ "title": input.title, "description": input.description });
    io.status(tr("common.saving"));

    if input.is_pack {
        if let Some((mime, bytes)) = input.image {
            io.status(tr("toneSharing.uploadingImage"));
            body["thumbnailAssetId"] = json!(io.upload("thumbnail", &mime, bytes).await.map_err(failed)?);
        }
    } else {
        body["tags"] = json!(input.tags);
    }

    io.api(ApiCall::json("PATCH", &path, &body))
        .await
        .map_err(|e| failed(e.message))?;

    if let Some(kept) = input.kept_items {
        io.api(ApiCall::json(
            "POST",
            format!("{path}/items"),
            &json!({ "itemIds": kept }),
        ))
        .await
        .map_err(|e| failed(e.message))?;
    }

    if let Some(featured) = input.featured {
        io.api(ApiCall::json(
            "PATCH",
            format!("{path}/featured"),
            &json!({ "featured": featured }),
        ))
        .await
        .map_err(|e| failed(e.message))?;
    }

    let said = tr_args("toneSharing.updated", &[("kind", &kind_name(input.is_pack))]);
    Ok(Done::AdminChanged { said, deleted: None })
}

/// Sends a verdict; returns what to say of it. The creator is emailed when `notify` is set.
pub async fn send_verdict(
    io: &Io,
    is_pack: bool,
    id: &str,
    action: &str,
    notes: &str,
    notify: bool,
) -> Result<String, String> {
    let mut body = json!({ "action": action, "notifyAuthor": notify });

    if !notes.trim().is_empty() {
        body["notes"] = json!(notes.trim());
    }

    let path = format!("/{}/{id}/moderate", listing(is_pack));
    let reply: Value = io
        .api(ApiCall::json("POST", path, &body))
        .await
        .map_err(|e| e.message)?;
    let verdict = tr(match action {
        "approve" => "toneSharing.approved",
        "reject" => "toneSharing.rejected",
        "unpublish" => "toneSharing.unpublished",
        _ => "toneSharing.noteSent",
    });
    let told = if reply["authorNotified"].as_bool() == Some(true) {
        tr("toneSharing.theCreatorWasEmailed")
    } else {
        ""
    };
    Ok(format!("{verdict}.{told}"))
}

/// What is asked before something is taken down or turned down.
fn verdict_question(input: &VerdictInput, verb: &str) -> String {
    let consequence = tr(if input.action == "unpublish" {
        "toneSharing.itStopsBeingListedOr"
    } else {
        "toneSharing.itIsNotListedIf"
    });
    let telling = tr(match (input.notify, input.notes.is_empty()) {
        (true, false) => "toneSharing.theCreatorIsEmailedYour",
        (true, true) => "toneSharing.theCreatorIsEmailedWithout",
        (false, false) => "toneSharing.theCreatorIsNotEmailed",
        (false, true) => "toneSharing.theCreatorIsNotTold",
    });
    tr_args(
        "toneSharing.the",
        &[
            ("action", &verb),
            ("noun", &kind_name(input.is_pack).to_lowercase()),
            ("title", &input.title),
            ("consequence", &consequence),
            ("telling", &telling),
        ],
    )
}

pub async fn give_verdict(io: Io, input: VerdictInput) -> Result<Done, String> {
    let kind = kind_name(input.is_pack);

    if matches!(input.action, "unpublish" | "reject") {
        let verb = tr(if input.action == "unpublish" {
            "common.unpublish"
        } else {
            "common.reject"
        });

        if !io
            .confirm(&format!("{verb} {kind}"), verdict_question(&input, verb), verb)
            .await
        {
            return Ok(Done::AdminCancelled);
        }
    }

    let working = tr(match input.action {
        "approve" => "toneSharing.approving",
        "reject" => "toneSharing.rejecting",
        "unpublish" => "toneSharing.unpublishing",
        _ => "toneSharing.sendingNote",
    });
    io.status(format!("{working}..."));
    let said = send_verdict(&io, input.is_pack, &input.id, input.action, &input.notes, input.notify)
        .await
        .map_err(|message| tr_args("common.failed", &[("action", &working), ("message", &message)]))?;

    if input.action == "note" {
        return Ok(Done::AdminNoteSent(said, input.notes));
    }

    Ok(Done::AdminChanged {
        said: format!("{kind} \"{}\": {said}", input.title),
        deleted: None,
    })
}

pub async fn delete(io: Io, is_pack: bool, id: String, title: String) -> Result<Done, String> {
    let kind = kind_name(is_pack);
    let noun = kind.to_lowercase();
    let consequence = tr(if is_pack {
        "toneSharing.thePresetsInItAre"
    } else {
        "toneSharing.itIsRemovedFromEvery"
    });
    let question = tr_args(
        "toneSharing.deleteTheFromToneSharing",
        &[("noun", &noun), ("title", &title), ("consequence", &consequence)],
    );
    let heading = tr_args("common.delete2", &[("name", &kind)]);

    if !io.confirm(&heading, question, tr("common.delete")).await {
        return Ok(Done::AdminCancelled);
    }

    io.status(tr_args("toneSharing.deleting", &[("noun", &noun)]));
    io.api(ApiCall::bare("DELETE", format!("/{}/{id}", listing(is_pack))))
        .await
        .map_err(|e| tr_args("toneSharing.deleteFailed", &[("message", &e.message)]))?;
    Ok(Done::AdminChanged {
        said: tr_args("toneSharing.deleted", &[("kind", &kind)]),
        deleted: Some(id),
    })
}
