use super::*;

fn loaded(s: &mut AppState, path: &str) {
    let pt = &mut s.client.ext.practice;
    pt.file_path = path.to_string();
    pt.file_generation += 1;
    pt.title = "Song.wav".to_string();
    pt.duration_sec = 200.0;
}

#[test]
fn a_saved_project_recalls_its_loops_and_settings() {
    let mut s = AppState::for_tests();
    loaded(&mut s, "C:/Music/song.wav");
    s.apply_pending_practice_project();
    assert_eq!(
        s.pt_project_name.text, "Song",
        "a new track suggests its title as the name"
    );
    {
        let pt = &mut s.client.ext.practice;
        pt.saved_loops = vec![PracticeLoopItem {
            id: "loop-a".into(),
            name: "Solo".into(),
            start_sec: 10.0,
            end_sec: 20.0,
            settings: None,
        }];
        pt.active_loop_idx = Some(0);
        pt.speed = 0.75;
        pt.pitch_st = -2.3;
        pt.gain = 1.4;
        pt.eq_enabled = true;
        pt.eq_bands_db[1] = 3.0;
    }
    s.pt_project_name = crate::text_field::TextEdit::new("Practice");
    s.save_practice_project();
    let saved = list(&s);
    assert_eq!(saved.len(), 1);
    let id = saved[0].id.clone();
    let stored = s.client.ext.app_settings.get(PROJECTS_KEY).cloned().unwrap();
    assert_eq!(stored[0]["activeLoopId"], json!("loop-a"));
    assert_eq!(stored[0]["eq"]["params"]["lowMidGain"], json!(3.0));

    // Saving again under the same name replaces it rather than adding one.
    s.save_practice_project();
    assert_eq!(list(&s).len(), 1);

    // A fresh session with another track open: recall waits for the file, then applies.
    let mut t = AppState::for_tests();
    t.client.ext.app_settings.insert(PROJECTS_KEY.into(), stored);
    loaded(&mut t, "C:/Music/other.wav");
    t.recall_practice_project(&id);
    assert!(t.pt_pending_project.is_some());
    assert!(t.client.ext.practice.saved_loops.is_empty());
    loaded(&mut t, "c:/music/SONG.wav");
    t.apply_pending_practice_project();
    let pt = &t.client.ext.practice;
    assert!(t.pt_pending_project.is_none());
    assert_eq!(pt.saved_loops.len(), 1);
    assert_eq!(pt.active_loop_idx, Some(0));
    assert_eq!((pt.speed, pt.pitch_st, pt.gain), (0.75, -2.3, 1.4));
    assert!(pt.eq_enabled);
    assert_eq!(pt.eq_bands_db[1], 3.0);
    assert_eq!(t.pt_project_name.text, "Practice");

    t.delete_practice_project(&id);
    assert!(list(&t).is_empty());
    assert!(t.pt_project_sel.is_empty());
}

/// A project as the WebView stores one, with fields this UI does not show.
fn seeded() -> AppState {
    let mut s = AppState::for_tests();
    let projects = json!([
        { "note": "an entry this UI cannot read" },
        {
            "id": "p1", "name": "Study", "filePath": "C:/Music/song.wav", "fileTitle": "song.wav",
            "savedAt": 5, "loops": [], "activeLoopId": null, "futureField": [1, 2],
            "presetId": "old", "presetName": "Old preset",
            "links": [{ "id": "l1", "title": "", "url": "https://www.example.com/a" }],
            "tab": { "tabId": "tab-1", "fileName": "song.gp", "trackIndex": 2,
                     "syncPoints": [{ "bar": 1, "ms": 1200 }] },
            "youtube": { "videoId": "abcdefghijk", "title": "Lesson" }
        },
        { "id": "p2", "name": "Later", "filePath": "song-only-name.wav", "savedAt": 9 }
    ]);
    s.client.ext.app_settings.insert(PROJECTS_KEY.into(), projects);
    s
}

fn entry(s: &AppState, i: usize) -> Value {
    s.client.ext.app_settings[PROJECTS_KEY][i].clone()
}

#[test]
fn saving_over_a_project_keeps_what_was_not_edited() {
    let mut s = seeded();
    loaded(&mut s, "C:/Music/song.wav");
    s.apply_pending_practice_project();
    s.pt_project_name = crate::text_field::TextEdit::new("study");
    s.pt_project_include_preset = false;
    s.client.ext.practice.speed = 0.8;
    s.save_practice_project();
    let (before, after) = (entry(&seeded(), 1), entry(&s, 1));

    for key in ["id", "links", "tab", "youtube", "futureField"] {
        assert_eq!(after[key], before[key], "{key}");
    }

    assert_eq!(after["speed"], json!(0.8));
    assert!(after.get("presetId").is_none(), "Preset was unchecked");
    assert_eq!(entry(&s, 0), entry(&seeded(), 0));
    assert_eq!(entry(&s, 2), entry(&seeded(), 2));
}

#[test]
fn a_project_saves_the_open_tab_with_its_sync_points() {
    let mut s = seeded();
    loaded(&mut s, "C:/Music/song.wav");
    s.pt_project_name = crate::text_field::TextEdit::new("Study");
    let pt = &mut s.client.ext.practice;
    pt.tab_id = "tab-1".into();
    pt.tab_file_name = "song.gp".into();
    pt.tab_track_idx = 1;
    s.save_practice_project();
    let tab = entry(&s, 1)["tab"].clone();
    assert_eq!(tab["trackIndex"], json!(1));
    assert_eq!(tab["syncPoints"], entry(&seeded(), 1)["tab"]["syncPoints"]);

    // Another score has none of them; closing it takes the project's away.
    s.client.ext.practice.tab_id = "tab-9".into();
    s.save_practice_project();
    assert_eq!(entry(&s, 1)["tab"]["syncPoints"], json!([]));
    s.clear_practice_tab();
    s.jam_ui.tab_closed = true;
    s.save_practice_project();
    assert!(entry(&s, 1).get("tab").is_none());
    assert_eq!(entry(&s, 1)["youtube"], entry(&seeded(), 1)["youtube"]);
}

#[test]
fn a_recall_opens_the_tab_and_leaves_the_active_preset_alone() {
    let mut s = seeded();
    loaded(&mut s, "C:/Music/song.wav");
    s.client.active_preset_id = "old".into();
    s.client.active_preset_dirty = true;
    s.recall_practice_project("p1");
    assert_eq!(s.client.ext.practice.tab_wanted_track, Some(2));
    assert!(s.client.active_preset_dirty, "the preset was not loaded again");
    assert!(s.confirm_modal.is_none());

    // Saved before the score has arrived, the project keeps it.
    s.save_practice_project();
    assert_eq!(entry(&s, 1)["tab"], entry(&seeded(), 1)["tab"]);
}

/// The engine's answer with a score, as the poll handles it.
fn score_arrives(s: &mut AppState, id: &str) {
    crate::protocol_ext::apply_extended_message(
        "practiceToolTabLoaded",
        &json!({ "id": id, "fileName": format!("{id}.gp"), "data": "SGVsbG8=" }),
        &mut s.client,
    );
    s.apply_pending_practice_project();
}

#[test]
fn the_picked_project_follows_the_tab() {
    let mut s = seeded();
    loaded(&mut s, "C:/Music/song.wav");
    s.apply_pending_practice_project();
    // With no project picked nothing is written.
    score_arrives(&mut s, "tab-7");
    assert_eq!(
        s.client.ext.app_settings[PROJECTS_KEY],
        seeded().client.ext.app_settings[PROJECTS_KEY]
    );

    // A recall brings its own back, on its part, and leaves the project as it was.
    s.recall_practice_project("p1");
    score_arrives(&mut s, "tab-1");
    assert_eq!(s.client.ext.practice.tab_track_idx, 2);
    assert_eq!(entry(&s, 1)["tab"]["trackIndex"], json!(2));
    assert_eq!(
        entry(&s, 1)["tab"]["syncPoints"],
        entry(&seeded(), 1)["tab"]["syncPoints"]
    );

    s.choose_practice_tab_track(1);
    assert_eq!(entry(&s, 1)["tab"]["trackIndex"], json!(1));
    score_arrives(&mut s, "tab-9");
    assert_eq!(
        entry(&s, 1)["tab"],
        json!({ "tabId": "tab-9", "fileName": "tab-9.gp", "trackIndex": 0, "syncPoints": [] })
    );
    s.close_practice_tab();
    assert!(entry(&s, 1).get("tab").is_none());

    // The rest waits for Save, and another entry is never touched.
    for key in ["savedAt", "links", "youtube", "futureField"] {
        assert_eq!(entry(&s, 1)[key], entry(&seeded(), 1)[key], "{key}");
    }

    assert_eq!(entry(&s, 0), entry(&seeded(), 0));
    assert_eq!(entry(&s, 2), entry(&seeded(), 2));
}

#[test]
fn a_tab_opened_over_another_track_is_not_the_projects() {
    let mut s = seeded();
    loaded(&mut s, "C:/Music/other.wav");
    s.apply_pending_practice_project();
    s.pt_project_sel = "p1".into();
    score_arrives(&mut s, "tab-9");
    s.close_practice_tab();
    assert_eq!(entry(&s, 1), entry(&seeded(), 1));
}

#[test]
fn a_track_known_only_by_name_is_not_opened() {
    let mut s = seeded();
    s.recall_practice_project("p2");
    assert!(s.pt_pending_project.is_none());
    assert!(!s.can_recall_practice_project("p2"));
    assert!(can_reopen("C:\\a.wav") && can_reopen("\\\\nas\\a.wav") && can_reopen("/home/a.wav"));
}

#[test]
fn deleting_a_project_keeps_every_other_entry() {
    let mut s = seeded();
    assert_eq!(list(&s).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p2", "p1"]);
    s.delete_practice_project("p1");
    assert_eq!(entry(&s, 0), entry(&seeded(), 0));
    assert_eq!(entry(&s, 1), entry(&seeded(), 2));
}

#[test]
fn a_new_track_resets_the_session_but_a_recall_does_not() {
    let mut s = AppState::for_tests();
    loaded(&mut s, "C:/Music/song.wav");
    s.apply_pending_practice_project();
    s.client.ext.practice.speed = 0.5;
    s.client.ext.practice.eq_enabled = true;
    s.jam_ui.loop_candidate = Some((1.0, 2.0));
    // The same file again is a new session too.
    loaded(&mut s, "C:/Music/song.wav");
    s.apply_pending_practice_project();
    let pt = &s.client.ext.practice;
    assert_eq!((pt.speed, pt.eq_enabled), (1.0, false));
    assert!(s.jam_ui.loop_candidate.is_none());
}

#[test]
fn a_link_is_checked_kept_and_removed() {
    let mut s = seeded();
    s.pt_project_sel = "p1".into();
    assert_eq!(selected_project_links(&s)[0].label, "example.com");
    s.jam_practice_link_url = crate::text_field::TextEdit::new("not a link");
    s.add_practice_project_link();
    assert_eq!(selected_project_links(&s).len(), 1);
    assert_eq!(s.jam_practice_link_url.text, "not a link", "left to be corrected");
    s.jam_practice_link_url = crate::text_field::TextEdit::new("songs.example.org/tab?x=1");
    s.jam_practice_link_title = crate::text_field::TextEdit::new("Tab");
    s.add_practice_project_link();
    let links = selected_project_links(&s);
    assert_eq!(
        (links[1].label.as_str(), links[1].url.as_str()),
        ("Tab", "https://songs.example.org/tab?x=1")
    );
    s.remove_practice_project_link(&links[1].id);
    s.remove_practice_project_link("l1");
    assert!(entry(&s, 1).get("links").is_none());
    assert_eq!(entry(&s, 1)["youtube"], entry(&seeded(), 1)["youtube"]);
}

#[test]
fn a_track_remembers_its_tab_and_sync_points() {
    let mut s = AppState::for_tests();
    let remembered = |s: &AppState| {
        s.client
            .ext
            .app_settings
            .get(app_config::PRACTICE_TOOL_TABS)
            .and_then(|v| v.get("track:c:/music/one.wav"))
            .cloned()
    };
    let points = json!([{ "barIndex": 0, "barOccurence": 0, "barPosition": 0.5, "millisecondOffset": 1200 }]);

    // A score opened before any track is kept for the first, and synced to it.
    score_arrives(&mut s, "t1");
    loaded(&mut s, "C:/Music/One.wav");
    s.apply_pending_practice_project();
    assert_eq!(remembered(&s).unwrap()["tabId"], json!("t1"));
    s.set_practice_tab_points(points.clone());
    s.choose_practice_tab_track(2);
    assert_eq!(remembered(&s).unwrap()["syncPoints"], points);
    assert_eq!(remembered(&s).unwrap()["trackIndex"], json!(2));

    // Another track is another song: the synced tab closes, and a new score has no points.
    loaded(&mut s, "C:/Music/Two.wav");
    s.apply_pending_practice_project();
    assert!(s.client.ext.practice.tab_id.is_empty());
    score_arrives(&mut s, "t2");
    assert_eq!(s.practice_tab_sync.points, json!([]));

    // And back: its tab is asked for, and comes with its part and points.
    loaded(&mut s, "C:/Music/One.wav");
    s.apply_pending_practice_project();
    assert_eq!(s.client.ext.practice.tab_wanted_track, Some(2));
    score_arrives(&mut s, "t1");
    s.refresh_practice_tab_points();
    assert_eq!(s.client.ext.practice.tab_track_idx, 2);
    assert_eq!(s.practice_tab_sync.points, points);

    // A project saves them, and both follow an edit.
    s.save_practice_project();
    assert_eq!(entry(&s, 0)["tab"]["syncPoints"], points);
    s.set_practice_tab_points(json!([]));
    assert_eq!(entry(&s, 0)["tab"]["syncPoints"], json!([]));
    assert_eq!(remembered(&s).unwrap()["syncPoints"], json!([]));
    s.close_practice_tab();
    assert_eq!(remembered(&s), None);
}

#[test]
fn only_web_addresses_become_links() {
    assert_eq!(
        normalize_link_url(" example.com/a ").as_deref(),
        Some("https://example.com/a")
    );
    assert_eq!(
        normalize_link_url("HTTP://Example.com").as_deref(),
        Some("http://Example.com")
    );

    for bad in [
        "",
        "localhost",
        "javascript:alert(1)",
        "mailto:a@b.com",
        "C:\\a.b",
        "two words.com",
        "https://",
        "file:///a.b",
    ] {
        assert_eq!(normalize_link_url(bad), None, "{bad}");
    }
}

#[test]
fn the_first_visit_keeps_loops_marked_since_the_project_was_saved() {
    let loop_item = |id: &str| PracticeLoopItem {
        id: id.into(),
        name: id.into(),
        start_sec: 1.0,
        end_sec: 2.0,
        settings: None,
    };
    let mut s = seeded();
    loaded(&mut s, "C:/Music/song.wav");
    s.client.ext.practice.saved_loops = vec![loop_item("new-1"), loop_item("new-2")];
    s.reopen_practice_project("p1");
    assert_eq!(s.client.ext.practice.saved_loops.len(), 2, "opened by itself");
    s.recall_practice_project("p1");
    assert!(s.client.ext.practice.saved_loops.is_empty(), "picked by the player");
}

#[test]
fn the_first_visit_leaves_the_preset_alone_and_saving_keeps_the_projects_own() {
    let mut s = seeded();
    loaded(&mut s, "C:/Music/song.wav");
    s.client.active_preset_id = "mine".into();
    s.reopen_practice_project("p1");
    assert!(s.confirm_modal.is_none());
    assert_eq!(s.client.active_preset_id, "mine");
    assert_eq!(s.pt_project_sel, "p1");
    s.save_practice_project();
    assert_eq!(entry(&s, 1)["presetId"], json!("old"));
    assert_eq!(entry(&s, 1)["presetName"], json!("Old preset"));

    // Another preset chosen since is the one to save.
    s.client.active_preset_id = "other".into();
    s.save_practice_project();
    assert_eq!(entry(&s, 1)["presetId"], json!("other"));
}
