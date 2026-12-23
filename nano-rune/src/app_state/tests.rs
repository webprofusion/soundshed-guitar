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
mod view_setting_tests {
    use super::*;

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
