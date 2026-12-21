use super::*;

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn the_state_stays_small_enough_to_move_at_start_up() {
        // Rune's start-up holds about seven copies at once, on a 1 MB stack; 58 KB overflowed it.
        // Put large new fields in a `Box`.
        let size = std::mem::size_of::<AppState>();
        assert!(size <= 16 * 1024, "AppState is {size} bytes");
    }
}

#[cfg(test)]
mod saved_rune_view_tests {
    use super::*;

    #[test]
    fn round_trips_through_the_view_state() {
        let view = SavedRuneView {
            page: Some(Page::Jam),
            tones_tab: Some(TonesTab::Tone3000),
            jam_section: Some(JamSection::ScaleGuide),
            jam_practice_tab: Some(PracticeTab::Tablature),
            settings_tab: Some(SettingsTab::Collections),
        };
        // As the engine stores it: the web UI's own keys beside the Rune entry.
        let state = serde_json::json!({ "mainPanel": "play", "rune": view.to_json() });
        assert_eq!(SavedRuneView::from_view_state(&state), Some(view));
    }

    #[test]
    fn restores_what_it_can_from_another_version() {
        let state = serde_json::json!({ "rune": { "page": "nowhere", "tonesTab": 99, "jamSection": "x" } });
        let saved = SavedRuneView::from_view_state(&state).unwrap();
        assert_eq!(saved.page, None, "an unknown page is ignored");
        assert_eq!(
            saved.tones_tab,
            Some(TonesTab::Library),
            "a tab past the last is clamped"
        );
        assert_eq!(saved.jam_section, None);
        assert_eq!(
            SavedRuneView::from_view_state(&serde_json::json!({ "native": {} })),
            None
        );
        // Settings is never restored as the page: the page behind it is saved instead.
        assert_eq!(page_from_key("settings"), None);
    }

    #[test]
    fn transition_animations_off_by_default_and_chooser_stays_open_on_load() {
        let mut s = AppState::for_tests();
        assert!(!s.transition_animations(), "off unless switched on");
        s.client.ext.app_settings.insert(
            app_config::UI_TRANSITION_ANIMATIONS.to_string(),
            serde_json::json!(true),
        );
        assert!(s.transition_animations());

        s.preset_chooser_open = true;
        s.client.active_preset_id = "preset-a".to_string();
        s.request_preset_action(PendingPresetAction::LoadPreset("preset-b".to_string()));
        assert!(s.preset_chooser_open, "chooser stays open while auditioning presets");
        assert_eq!(s.client.loading_preset_id, "preset-b");
    }

    #[test]
    fn dropdown_keyboard_nav_skips_headers_and_disabled() {
        let items = vec![
            DropdownItem::header("Group A"),
            DropdownItem::new("Alpha", false),
            DropdownItem::new("Beta", false).disabled(true),
            DropdownItem::header("Group B"),
            DropdownItem::new("Gamma", true),
            DropdownItem::new("Delta", false),
        ];
        let mut dd = DropdownMenu {
            key: "test".to_string(),
            anchor: [0.0; 4],
            highlighted: DropdownMenu::initial_highlight(&items),
            items,
            on_pick: std::rc::Rc::new(|_, _| {}),
        };
        assert_eq!(dd.highlighted, Some(4));
        dd.move_highlight(1);
        assert_eq!(dd.highlighted, Some(5));
        dd.move_highlight(1);
        assert_eq!(dd.highlighted, Some(1));
        dd.move_highlight(1);
        assert_eq!(dd.highlighted, Some(4));
        dd.jump_first();
        assert_eq!(dd.highlighted, Some(1));
        dd.jump_last();
        assert_eq!(dd.highlighted, Some(5));
        assert!(dd.jump_typeahead('g'));
        assert_eq!(dd.highlighted, Some(4));
        assert!(!dd.jump_typeahead('b'));
    }
}
