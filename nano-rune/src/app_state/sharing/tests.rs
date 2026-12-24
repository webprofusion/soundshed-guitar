use super::jobs::{self, Done, ItemDetails, ItemMatch, Member, PackInput, ProfileInput, PublishInput};
use super::*;
use crate::app_config::effect_guids as guid;
use flow::ApiError;

/// Each request ("METHOD path") with its body, the notes on the way, and the result.
type Outcome = (Vec<(String, Value)>, Vec<Note>, Result<Done, String>);

/// Runs a job to its end against `answer`, which plays the server, the engine and the user.
fn run(mut job: Flow<Result<Done, String>>, mut answer: impl FnMut(&Ask) -> Reply) -> Outcome {
    let (mut calls, mut notes) = (Vec::new(), Vec::new());

    for _ in 0..100 {
        let step = job.step();
        notes.extend(job.take_notes());

        match step {
            Ok(result) => return (calls, notes, result),
            Err(ask) => {
                let ask = ask.expect("a waiting job has asked for something");

                if let Ask::Api(call) = &ask {
                    let body = serde_json::from_slice(&call.body).unwrap_or(Value::Null);
                    calls.push((format!("{} {}", call.method, call.path), body));
                }

                job.reply(answer(&ask));
            }
        }
    }

    panic!("the job never ended");
}

fn member() -> Member {
    Member {
        id: "me".into(),
        local_consent: Value::Null,
    }
}

fn preset(id: &str) -> SavedPreset {
    SavedPreset {
        id: id.into(),
        name: format!("Preset {id}"),
        has_chain: true,
        ..Default::default()
    }
}

/// A server that has the user's consent, these items and packs, and accepts everything.
fn server(items: Value, packs: Value) -> impl FnMut(&Ask) -> Reply {
    let mut uploads = 0;
    move |ask| match ask {
        Ask::Preset(id) => Reply::Preset(Some(preset(id))),
        Ask::Archives(_) => Reply::Archives(Ok((vec![1], vec![2, 3]))),
        Ask::Confirm { .. } | Ask::Terms => Reply::Answer(true),
        Ask::Api(call) => Reply::Api(Ok(match (call.method, call.path.as_str()) {
            ("GET", "/share-consent/status") => json!({ "accepted": true, "version": 1, "acceptedAt": "t" }),
            ("GET", "/items/me/list") => json!({ "items": items }),
            ("GET", "/packs/me/list") => json!({ "packs": packs }),
            ("GET", _) => {
                json!({ "pack": { "title": "T", "description": "D" }, "items": [{ "itemId": "b" }, { "itemId": "gone" }] })
            }
            ("POST", "/uploads/init") => {
                uploads += 1;
                json!({ "uploadId": format!("u{uploads}") })
            }
            ("POST", "/uploads/complete") => json!({ "assetId": format!("asset{uploads}") }),
            ("POST", "/items") => json!({ "item": { "id": "new", "moderationStatus": "draft" } }),
            ("PATCH", "/auth/profile") => json!({ "user": { "id": "me" } }),
            ("PATCH", path) if path.starts_with("/items/") => json!({ "item": { "id": &path[7..] } }),
            ("POST", "/packs") => json!({ "pack": { "id": "np" } }),
            _ => json!({}),
        })),
    }
}

fn paths(calls: &[(String, Value)]) -> Vec<&str> {
    calls.iter().map(|(path, _)| path.as_str()).collect()
}

fn body<'a>(calls: &'a [(String, Value)], path: &str) -> &'a Value {
    let call = calls.iter().find(|(p, _)| p == path);
    &call.unwrap_or_else(|| panic!("no {path} in {:?}", paths(calls))).1
}

fn writes(calls: &[(String, Value)]) -> Vec<&str> {
    paths(calls).into_iter().filter(|p| !p.starts_with("GET")).collect()
}

fn publish(unsaved_edits: bool, pack_id: &str) -> Flow<Result<Done, String>> {
    let input = PublishInput {
        member: member(),
        preset_id: "p1".into(),
        details: ItemDetails {
            title: "My tone".into(),
            description: "Bright".into(),
            tags: vec!["clean".into()],
        },
        unsaved_edits,
        my_items: Vec::new(),
        pack_id: pack_id.into(),
    };
    Flow::new(|io| jobs::publish_preset(io, input))
}

const UPLOAD: [&str; 3] = ["POST /uploads/init", "PUT /uploads/u1", "POST /uploads/complete"];

#[test]
fn a_new_preset_is_uploaded_made_and_published() {
    let (calls, _, result) = run(publish(false, "pk"), server(json!([]), json!([])));
    assert_eq!(
        paths(&calls),
        [
            "GET /share-consent/status",
            "GET /items/me/list",
            UPLOAD[0],
            UPLOAD[1],
            UPLOAD[2],
            "POST /uploads/init",
            "PUT /uploads/u2",
            "POST /uploads/complete",
            "POST /items",
            "POST /items/new/publish",
            "GET /packs/pk",
            "POST /packs/pk/items",
        ]
    );
    assert_eq!(
        body(&calls, "POST /items"),
        &json!({
            "type": "preset", "title": "My tone", "description": "Bright", "tags": ["clean"],
            "payloadAssetId": "asset1", "privatePayloadAssetId": "asset2", "sourcePresetId": "p1",
        })
    );
    // The pack keeps what it had.
    assert_eq!(
        body(&calls, "POST /packs/pk/items"),
        &json!({ "itemIds": ["b", "gone", "new"] })
    );
    assert_eq!(
        result,
        Ok(Done::Published {
            item_id: "new".into(),
            live: true,
            updated: false,
            pack: Some(Ok(())),
        })
    );
}

#[test]
fn publishing_again_updates_the_same_item() {
    let items = json!([{ "id": "old", "title": "Else", "sourcePresetId": "p1", "moderationStatus": "approved" }]);
    let (calls, _, result) = run(publish(false, ""), server(items, json!([])));
    assert!(paths(&calls).contains(&"PATCH /items/old"));
    assert!(!paths(&calls).contains(&"POST /items"), "no second copy");
    assert!(matches!(result, Ok(Done::Published { updated: true, .. })));
}

#[test]
fn nothing_is_written_when_a_question_is_answered_no() {
    let no = |questions: &'static str| {
        let mut asked = Vec::new();
        let items = json!([{ "id": "old", "title": "preset p1 " }]);
        let mut server = server(items, json!([]));
        let (calls, _, result) = run(publish(true, ""), |ask| match ask {
            Ask::Confirm { title, .. } => {
                asked.push(title.clone());
                Reply::Answer(title != questions)
            }
            other => server(other),
        });
        assert_eq!(writes(&calls), Vec::<&str>::new());
        assert_eq!(result, Err(tr("toneSharing.notPublished").to_string()));
        asked.len()
    };
    // First that the edits are not in it, then that it replaces the item of the same name.
    assert_eq!(no(tr("common.unsavedChanges")), 1);
    assert_eq!(no(tr("toneSharing.updatePublishedPreset")), 2);
}

#[test]
fn the_terms_are_asked_for_and_accepted_once() {
    let consent = |agree: bool| {
        let mut server = server(json!([]), json!([]));
        run(publish(false, ""), move |ask| match ask {
            Ask::Terms => Reply::Answer(agree),
            Ask::Api(call) if call.path == "/share-consent/status" => {
                Reply::Api(Ok(json!({ "accepted": false, "version": 0 })))
            }
            Ask::Api(call) if call.path == "/share-consent/accept" => {
                Reply::Api(Ok(json!({ "accepted": true, "version": 1, "acceptedAt": "now" })))
            }
            other => server(other),
        })
    };
    let (calls, notes, _) = consent(true);
    assert_eq!(body(&calls, "POST /share-consent/accept"), &json!({ "version": 1 }));
    assert!(notes.contains(&Note::Consent(
        json!({ "version": 1, "acceptedAt": "now", "userId": "me" })
    )));
    let (calls, _, result) = consent(false);
    assert_eq!(writes(&calls), Vec::<&str>::new());
    assert!(
        result
            .unwrap_err()
            .contains(tr("toneSharing.toneSharingConsentIsRequired"))
    );
}

#[test]
fn a_faulty_chain_is_refused_before_the_terms() {
    let (calls, _, result) = run(publish(false, ""), |ask| match ask {
        Ask::Preset(id) => Reply::Preset(Some(SavedPreset {
            chain_problem: "The amp is after the cab.".into(),
            ..preset(id)
        })),
        other => panic!("asked for {other:?}"),
    });
    assert!(calls.is_empty());
    assert!(result.unwrap_err().contains("The amp is after the cab."));
}

fn pack_input(pack_id: &str, publish: bool) -> PackInput {
    PackInput {
        member: member(),
        pack_id: pack_id.into(),
        title: "My pack".into(),
        description: "All of them".into(),
        publish,
        item_ids: vec!["a".into(), "b".into()],
        ..Default::default()
    }
}

#[test]
fn a_new_pack_is_made_before_it_is_published() {
    let mut input = pack_input("", true);
    input.my_items = vec![
        MyItem {
            id: "a".into(),
            moderation_status: "draft".into(),
            ..Default::default()
        },
        MyItem {
            id: "b".into(),
            moderation_status: "approved".into(),
            ..Default::default()
        },
    ];
    let (calls, notes, result) = run(Flow::new(|io| jobs::save_pack(io, input)), server(json!([]), json!([])));
    assert_eq!(
        paths(&calls),
        [
            "GET /packs/me/list",
            "POST /packs",
            "POST /packs/np/items",
            "POST /items/a/publish",
            "POST /packs/np/publish",
        ]
    );
    assert_eq!(
        body(&calls, "POST /packs"),
        &json!({ "title": "My pack", "description": "All of them" })
    );
    assert!(notes.contains(&Note::PackId("np".into())));
    assert!(matches!(result, Ok(Done::PackPublished(_))));
}

#[test]
fn an_edited_pack_is_patched_and_keeps_its_picture() {
    let (calls, _, result) = run(
        Flow::new(|io| jobs::save_pack(io, pack_input("pk", false))),
        server(json!([]), json!([])),
    );
    assert_eq!(paths(&calls), ["PATCH /packs/pk", "POST /packs/pk/items"]);
    assert!(body(&calls, "PATCH /packs/pk").get("thumbnailAssetId").is_none());
    assert_eq!(result, Ok(Done::PackDraftSaved));
}

#[test]
fn a_pack_of_the_same_title_is_updated_only_if_the_user_says_so() {
    let mine = json!([{ "id": "had", "title": " my PACK" }]);
    let (calls, _, _) = run(
        Flow::new(|io| jobs::save_pack(io, pack_input("", false))),
        server(json!([]), mine.clone()),
    );
    assert_eq!(writes(&calls), ["PATCH /packs/had", "POST /packs/had/items"]);
    let mut server = server(json!([]), mine);
    let (calls, _, result) = run(
        Flow::new(|io| jobs::save_pack(io, pack_input("", false))),
        |ask| match ask {
            Ask::Confirm { .. } => Reply::Answer(false),
            other => server(other),
        },
    );
    assert_eq!(writes(&calls), Vec::<&str>::new());
    assert_eq!(result, Err(tr("toneSharing.notSaved").to_string()));
}

#[test]
fn an_edited_pack_opens_with_all_it_holds() {
    let mine = json!([{ "id": "b", "title": "B" }, { "id": "c", "title": "C" }]);
    let (calls, _, result) = run(
        Flow::new(|io| jobs::load_pack(io, "pk".into(), String::new())),
        server(mine, json!([])),
    );
    assert_eq!(writes(&calls), Vec::<&str>::new());
    let Ok(Done::PackLoaded(load)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(load.details, Some(("T".into(), "D".into())));
    assert_eq!(load.checked, ["b", "gone"], "also one that is not in the user's list");
    assert_eq!(load.items.len(), 2);
}

#[test]
fn a_folder_pack_uploads_what_is_not_there_yet() {
    let mut presets = vec![preset("p1"), preset("p2"), preset("p3")];
    presets[1].origin_item_id = "theirs".into();
    let items = [MyItem {
        id: "old".into(),
        source_preset_id: "p3".into(),
        moderation_status: "approved".into(),
        ..Default::default()
    }];
    let entries = jobs::match_folder(presets, &items);
    assert!(entries[0].checked && entries[0].item_id.is_none());
    assert!(entries[1].blocked && !entries[1].checked, "somebody else's preset");
    assert!(entries[2].refresh && entries[2].item_id.as_deref() == Some("old"));

    let mut input = pack_input("", false);
    input.folder = Some(entries.into_iter().filter(|e| e.checked).collect());
    let (calls, notes, _) = run(Flow::new(|io| jobs::save_pack(io, input)), server(json!([]), json!([])));
    let sent = paths(&calls);
    assert!(sent.contains(&"POST /items") && sent.contains(&"PATCH /items/old"));
    assert_eq!(
        body(&calls, "POST /packs/np/items"),
        &json!({ "itemIds": ["new", "old"] })
    );
    let uploaded = notes.iter().filter(|n| matches!(n, Note::Uploaded { .. })).count();
    assert_eq!(uploaded, 2);
}

#[test]
fn the_profile_is_patched_with_a_new_picture_only() {
    let save = |avatar| {
        let input = ProfileInput {
            display_name: "Ann".into(),
            bio: "Line 1\nLine 2".into(),
            avatar,
        };
        run(
            Flow::new(|io| jobs::save_profile(io, input)),
            server(json!([]), json!([])),
        )
        .0
    };
    let plain = json!({ "displayName": "Ann", "bio": "Line 1\nLine 2" });
    let calls = save(None);
    assert_eq!(calls, [("PATCH /auth/profile".to_string(), plain)]);
    let calls = save(Some(("image/png".to_string(), vec![1, 2, 3])));
    assert_eq!(
        body(&calls, "POST /uploads/init"),
        &json!({ "kind": "thumbnail", "mimeType": "image/png", "byteSize": 3 })
    );
    assert_eq!(body(&calls, "PATCH /auth/profile")["avatarAssetId"], "asset1");
}

#[test]
fn moderators_send_a_verdict_with_its_reason() {
    let (calls, ..) = run(
        Flow::new(|io| jobs::moderate(io, true, "pk".into(), false, " Too loud ".into())),
        server(json!([]), json!([])),
    );
    assert_eq!(
        body(&calls, "POST /packs/pk/moderate"),
        &json!({ "action": "reject", "notes": "Too loud", "notifyAuthor": true })
    );
    let (calls, ..) = run(
        Flow::new(|io| jobs::set_featured(io, false, "i".into(), true)),
        server(json!([]), json!([])),
    );
    assert_eq!(body(&calls, "PATCH /items/i/featured"), &json!({ "featured": true }));
}

#[test]
fn an_item_is_matched_by_its_preset_then_by_name() {
    let item = |id: &str, title: &str, source: &str, status: &str| MyItem {
        id: id.into(),
        title: title.into(),
        source_preset_id: source.into(),
        moderation_status: status.into(),
    };
    let items = [
        item("r", "Preset p1", "", "rejected"),
        item("a", "PRESET P1", "", "approved"),
        item("other", "Preset p1", "p9", "approved"),
    ];
    let found = jobs::find_published_item(&preset("p1"), &items, true);
    assert_eq!(found, Some(ItemMatch::Title(items[1].clone())));
    let found = jobs::find_published_item(&preset("p9"), &items, true);
    assert_eq!(found, Some(ItemMatch::Preset(items[2].clone())));
    assert_eq!(jobs::find_published_item(&preset("p1"), &items[..1], false), None);
}

#[test]
fn a_reply_is_read_by_its_envelope() {
    assert_eq!(
        flow::read_api_reply(200, "", r#"{"ok":true,"data":{"a":1}}"#),
        Ok(json!({ "a": 1 }))
    );
    let refused = r#"{"ok":false,"error":{"code":"PACK_EXISTS","message":"There is one","details":{"packId":"x"}}}"#;
    let error = flow::read_api_reply(409, "", refused).unwrap_err();
    assert_eq!(
        (error.code.as_str(), error.message.as_str()),
        ("PACK_EXISTS", "There is one")
    );
    assert_eq!(error.details["packId"], "x");
    assert!(matches!(
        flow::read_api_reply(0, "", ""),
        Err(ApiError { status: 0, .. })
    ));
}

fn chain(nodes: &[(&str, &str)]) -> Value {
    let mut ids = vec!["in".to_string()];
    let mut list = vec![json!({ "id": "in", "type": "input" })];

    for (id, kind) in nodes {
        ids.push(id.to_string());
        list.push(json!({ "id": id, "type": kind, "resource": { "resourceType": "ir", "resourceId": "x" } }));
    }

    ids.push("out".into());
    list.push(json!({ "id": "out", "type": "output" }));
    let edges: Vec<Value> = ids.windows(2).map(|w| json!({ "from": w[0], "to": w[1] })).collect();
    json!({ "nodes": list, "edges": edges })
}

#[test]
fn a_drive_after_the_cab_is_a_chain_problem() {
    let client = ClientState::default();
    let read = |graph: Value| {
        chain_check::read_saved_preset(
            &client,
            &json!({ "id": "p", "name": "P", "graph": graph, "tags": ["a"] }),
        )
    };
    let good = read(chain(&[
        ("d", guid::OVERDRIVE),
        ("a", guid::AMP_BUILTIN),
        ("c", guid::CAB_IR),
    ]));
    assert!(good.has_chain);
    assert_eq!(good.chain_problem, "");
    assert_eq!(good.tags, ["a"]);
    let bad = read(chain(&[
        ("c", guid::CAB_SIMPLE),
        ("d", guid::OVERDRIVE),
        ("a", guid::AMP_BUILTIN),
    ]));
    assert!(
        bad.chain_problem.contains(tr("effects.theCab")),
        "{}",
        bad.chain_problem
    );
    let one = tr_args("effects.moreChainProblem", &[("count", &1), ("total", &"")]);
    assert!(bad.chain_problem.ends_with(&one), "{}", bad.chain_problem);
    assert!(!read(chain(&[])).has_chain, "nothing between input and output");

    let scenes =
        json!([{ "id": "s1", "title": "Lead", "graph": chain(&[("c", guid::CAB_SIMPLE), ("d", guid::FUZZ)]) }]);
    let raw = json!({ "id": "p", "name": "P", "scenes": scenes });
    let in_scene = chain_check::read_saved_preset(&client, &raw);
    assert!(in_scene.has_chain, "a preset saved with scenes has no graph of its own");
    assert!(in_scene.chain_problem.contains("Lead"), "{}", in_scene.chain_problem);
}

fn signed_in() -> AppState {
    let mut s = AppState::for_tests();
    s.client
        .ext
        .set_community_user(&json!({ "id": "me", "displayName": "Ann", "bio": "Hi" }));
    s
}

/// Answers the request the write job waits for.
fn answer(s: &mut AppState, reply: Value) {
    let id = match &s.sharing.running[0].as_ref().unwrap().waiting {
        Some(Waiting::Reply(id, ..)) => id.clone(),
        _ => panic!("no request is waiting"),
    };

    let m = json!({ "requestId": id, "status": 200, "bodyText": json!({ "ok": true, "data": reply }).to_string() });
    s.client.ext.sharing_replies.push(m);
    s.poll_sharing();
}

#[test]
fn saving_the_profile_shows_the_saved_one() {
    let mut s = signed_in();
    s.open_sharing_account();
    assert_eq!(s.ts_profile_bio.text, "Hi");
    s.ts_profile_name = TextEdit::new("Bea");
    s.save_sharing_profile();
    assert!(s.sharing.account.busy);
    answer(
        &mut s,
        json!({ "user": { "id": "me", "displayName": "Bea", "bio": "Hi" } }),
    );
    assert!(!s.sharing.account.busy);
    assert_eq!(s.sharing.account.status, tr("common.profileSaved"));
    assert_eq!(s.client.ext.community_user.as_ref().unwrap().display_name, "Bea");
}

#[test]
fn a_profile_that_is_not_loaded_is_never_saved() {
    let mut s = AppState::for_tests();
    s.open_sharing_account();
    s.save_sharing_profile();
    assert!(s.sharing.running[0].is_none());

    // The profile arrives while the dialog is open: its fields are filled before it can be saved.
    let user = json!({ "id": "me", "displayName": "Ann", "bio": "Hi" });
    s.client.ext.set_community_user(&user);
    s.save_sharing_profile();
    assert!(s.sharing.running[0].is_none());
    s.poll_sharing();
    assert_eq!(
        (s.ts_profile_name.text.as_str(), s.ts_profile_bio.text.as_str()),
        ("Ann", "Hi")
    );
}

#[test]
fn closing_the_terms_is_a_no() {
    let mut s = signed_in();
    s.client.active_preset_id = "p1".into();
    s.ts_publish_modal_open = true;
    s.publish_active_preset();

    let id = match &s.sharing.running[0].as_ref().unwrap().waiting {
        Some(Waiting::Reply(id, Ask::Preset(_), _)) => id.clone(),
        _ => panic!("the preset is read first"),
    };

    let preset = json!({ "id": "p1", "name": "P", "graph": chain(&[("a", guid::AMP_BUILTIN)]) });
    s.client
        .ext
        .sharing_replies
        .push(json!({ "requestId": id, "preset": preset }));
    s.poll_sharing();
    answer(&mut s, json!({ "accepted": false, "version": 0 }));
    assert!(s.sharing.terms_open);
    s.sharing.terms_open = false;
    s.poll_sharing();
    assert!(s.sharing.running[0].is_none());
    assert!(!s.sharing.publish.busy);
    assert!(
        s.sharing
            .publish
            .status
            .contains(tr("toneSharing.toneSharingConsentIsRequired"))
    );
}

#[test]
fn a_question_is_answered_by_its_button_only() {
    for press in [true, false] {
        let mut s = signed_in();
        let job = Flow::new(|io| async move {
            let yes = io.confirm("t", "m".into(), "ok").await;
            Ok(Done::Moderated(yes.to_string()))
        });
        s.start_job(Kind::Moderate, job);
        assert!(s.confirm_modal.is_some());

        if press {
            let action = s.confirm_modal.take().unwrap().action;
            s.execute_confirm_action(action);
        } else {
            s.confirm_modal = None;
        }

        s.poll_sharing();
        assert_eq!(s.client.toast.as_deref(), Some(press.to_string().as_str()));
    }
}

#[test]
fn a_folder_pack_needs_a_sign_in() {
    let mut s = AppState::for_tests();
    s.open_folder_pack("Live", &[]);
    assert!(s.ts_auth_modal_open && !s.ts_pack_modal_open);
    assert_eq!(s.tones_tab, TonesTab::Community);
}

#[test]
fn a_folder_menu_is_for_real_folders_only() {
    let mut s = AppState::for_tests();
    s.client.ext.preset_folders = vec![crate::model_ext::PresetFolder {
        id: "f".into(),
        name: "Live".into(),
        ..Default::default()
    }];
    s.open_folder_menu("", 1.0, 2.0);
    assert!(s.sharing.folder_menu.is_none(), "All Presets has none");
    s.open_folder_menu("f", 1.0, 2.0);
    assert_eq!(s.sharing.folder_menu, Some(("f".to_string(), 1.0, 2.0)));
}

#[test]
fn an_audition_asks_before_it_replaces_an_edited_preset() {
    let mut s = AppState::for_ui_tests();
    s.client.active_preset_dirty = true;
    s.request_preset_action(PendingPresetAction::AuditionPreset("other".into(), String::new()));
    assert!(s.pending_preset_action.is_some());
    assert!(!s.client.demo_playing);
    s.client.active_preset_dirty = false;
    s.pending_preset_action = None;
    s.request_preset_action(PendingPresetAction::AuditionPreset("other".into(), String::new()));
    assert!(s.client.demo_playing);
}

fn moderator_window(is_pack: bool, reply: Value) -> AppState {
    let mut s = AppState::for_tests();
    s.client
        .ext
        .set_community_user(&json!({ "id": "mod", "role": "admin" }));
    s.open_sharing_admin(is_pack, "x");
    s.sharing.running[1] = None;
    s.sharing.admin.as_mut().unwrap().show_record(&reply);
    s
}

#[test]
fn only_moderators_get_the_edit_window() {
    let mut s = AppState::for_tests();
    s.open_sharing_admin(true, "x");
    assert!(s.sharing.admin.is_none());
}

#[test]
fn the_moderators_window_shows_the_record() {
    let s = moderator_window(
        false,
        json!({ "item": {
            "title": "Crunch", "tags": ["Own tag"], "moderationStatus": "pending_review",
            "creatorProfileHandle": "ann",
            "moderationNote": { "action": "reject", "notes": "Clips", "createdAt": "2026-11-25 10:00:00" },
        } }),
    );
    let ui = s.sharing.admin.as_ref().unwrap();
    assert_eq!(ui.about, "Status: pending review · Creator: ann");
    assert_eq!(ui.last_note, "Last note (rejected, 2026-11-25): Clips");
    assert!(ui.all_tags.contains(&"Own tag".to_string()) && ui.can_save() && !ui.is_approved());
    assert_eq!(verdicts_for(&ui.moderation_status), ["approve", "reject", "note"]);
}

#[test]
fn a_moderator_saves_only_what_changed() {
    let input = admin_jobs::SaveInput {
        is_pack: true,
        id: "pk".into(),
        title: "T".into(),
        ..Default::default()
    };
    let (calls, ..) = run(
        Flow::new(|io| admin_jobs::save(io, input)),
        server(json!([]), json!([])),
    );
    assert_eq!(paths(&calls), ["PATCH /packs/pk"]);

    let input = admin_jobs::SaveInput {
        is_pack: true,
        id: "pk".into(),
        title: "T".into(),
        kept_items: Some(vec!["b".into()]),
        featured: Some(true),
        ..Default::default()
    };
    let (calls, _, done) = run(
        Flow::new(|io| admin_jobs::save(io, input)),
        server(json!([]), json!([])),
    );
    assert_eq!(
        paths(&calls),
        ["PATCH /packs/pk", "POST /packs/pk/items", "PATCH /packs/pk/featured"]
    );
    assert_eq!(body(&calls, "POST /packs/pk/items"), &json!({ "itemIds": ["b"] }));
    assert!(matches!(done, Ok(Done::AdminChanged { deleted: None, .. })));
}

#[test]
fn taking_something_down_is_asked_first() {
    let verdict = |yes: bool| {
        let input = admin_jobs::VerdictInput {
            is_pack: false,
            id: "i".into(),
            title: "Crunch".into(),
            action: "unpublish",
            notes: "Clips".into(),
            notify: false,
        };
        let mut accept = server(json!([]), json!([]));
        run(
            Flow::new(|io| admin_jobs::give_verdict(io, input)),
            move |ask| match ask {
                Ask::Confirm { .. } => Reply::Answer(yes),
                _ => accept(ask),
            },
        )
    };
    let (calls, _, done) = verdict(false);
    assert!(calls.is_empty() && done == Ok(Done::AdminCancelled));
    let (calls, _, done) = verdict(true);
    assert_eq!(
        body(&calls, "POST /items/i/moderate"),
        &json!({ "action": "unpublish", "notes": "Clips", "notifyAuthor": false })
    );
    assert!(matches!(done, Ok(Done::AdminChanged { said, .. }) if said.contains("Unpublished")));

    let (calls, ..) = run(
        Flow::new(|io| admin_jobs::delete(io, true, "pk".into(), "P".into())),
        |ask| match ask {
            Ask::Confirm { .. } => Reply::Answer(false),
            _ => panic!("asked for {ask:?}"),
        },
    );
    assert!(calls.is_empty());
}

#[test]
fn a_moderator_sees_how_the_creator_is_held() {
    let (_, notes, done) = run(Flow::new(|io| admin_jobs::load(io, false, "i".into())), |ask| {
        let Ask::Api(call) = ask else {
            panic!("asked for {ask:?}")
        };
        Reply::Api(Ok(match call.path.as_str() {
            "/items/i" => json!({ "item": { "title": "T", "creatorUserId": "a b" } }),
            "/admin/creators/a%20b" => json!({ "creator": { "requiresReview": true, "items": { "approved": 2 } } }),
            other => panic!("{other}"),
        }))
    });
    let Ok(Done::AdminCreator(id, creator)) = done else {
        panic!("{done:?}")
    };
    let mut s = moderator_window(false, json!({ "item": { "title": "T", "creatorUserId": "a b" } }));
    assert_eq!(notes.len(), 1);
    s.show_admin_creator(&id, creator);
    let ui = s.sharing.admin.as_ref().unwrap();
    assert_eq!(ui.held, Some(true));
    assert!(ui.hold_hint.ends_with("Presets: 2 live."), "{}", ui.hold_hint);
}
