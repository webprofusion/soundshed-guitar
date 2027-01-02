use super::*;

/// What is kept free between a menu or dialog and the edges it has to stay within.
const EDGE_GAP: f32 = 8.0;

impl AppState {
    pub fn new() -> Self {
        if cfg!(test) {
            panic!("this opens the real profile: unit tests use for_tests()");
        }

        let asset_root = resolve_ui_asset_root();
        let profile = std::env::var("SOUNDSHED_RUNE_PROFILE").ok();

        let bridge = match EngineBridge::load(profile.as_deref(), &asset_root) {
            Ok(b) => Some(EngineTransport::Standalone(b)),
            Err(e) => {
                eprintln!("[nano-rune] bridge unavailable ({e}); running with built-in demo state");
                None
            }
        };

        Self::from_transport(asset_root, bridge, true)
    }

    /// Creates `AppState` hosted inside JUCE (`RuneUiEditor`) where audio stays 100% in JUCE.
    pub fn new_embedded(asset_root: PathBuf, link: EmbeddedHostLink) -> Self {
        Self::from_transport(asset_root, Some(EngineTransport::Embedded(link)), false)
    }

    /// An engine-less state for unit tests (empty client state, nothing sent anywhere).
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::from_transport(PathBuf::new(), None, false)
    }

    /// An engine-less state seeded with the built-in demo rig and presets for headless UI tests.
    #[cfg(test)]
    pub(crate) fn for_ui_tests() -> Self {
        Self::from_transport(PathBuf::new(), None, true)
    }

    pub(super) fn from_transport(asset_root: PathBuf, bridge: Option<EngineTransport>, pump_sync: bool) -> Self {
        let has_bridge = bridge.is_some();
        let mut proto = ProtocolClient::new(bridge);
        let mut client = Box::<ClientState>::default();

        let mut deferred_startup_sent = false;

        if has_bridge {
            proto.start();

            if pump_sync {
                // Pump briefly so initial state (presets, catalog, active preset) arrives before frame 1
                // (crucial for deterministic headless `--snap` rendering!).
                let start = Instant::now();

                while start.elapsed() < std::time::Duration::from_millis(1200) {
                    proto.drain(&mut client);

                    if client.have_state && client.active_preset.is_some() && !client.catalog.is_empty() {
                        if !deferred_startup_sent {
                            deferred_startup_sent = true;
                            proto.start_deferred(client.ext.environment.midi_device_settings);
                        }

                        std::thread::sleep(std::time::Duration::from_millis(40));
                        proto.drain(&mut client);
                        break;
                    }

                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            } else {
                proto.drain(&mut client);
            }
        }

        if pump_sync && client.active_preset.is_none() {
            seed_fallback_state(&mut client);
        }

        // Apply CLI/env theme override if set (handy for headless theme verification)
        if let Ok(theme_env) = std::env::var("SOUNDSHED_RUNE_THEME")
            && !theme_env.is_empty()
        {
            client.theme = theme_env;
        }

        if let Ok(density_env) = std::env::var("SOUNDSHED_RUNE_DENSITY") {
            client.density = match density_env.as_str() {
                "full" => DensityMode::Full,
                "compact" => DensityMode::Compact,
                _ => DensityMode::Auto,
            };
        }

        // Pick a rich initial selected node (prefer amp or first effect node)
        let selected_node_id = pick_initial_node(&client);

        if has_bridge && !selected_node_id.is_empty() {
            proto.request_effect_response_in(&client, &selected_node_id);
        }

        let assets = Assets::new(asset_root, Arc::new(|| {}));

        let mut app = Self {
            client,
            proto,
            assets,
            live_levels: Default::default(),
            signal_flow: Default::default(),
            tuner_puck_offset: rune::Live::new([0.0, 0.0]),
            tuner_puck_snapped: std::cell::Cell::new(false),
            rehearsal: Default::default(),
            last_automation_key: None,
            text_focused: false,
            knob_nudge: false,
            wheel_turn: None,
            scale_guide_listen_sent: None,
            page: Page::Chain,
            viewport: [1280.0, 820.0],
            selected_node_id,
            pending_select_new_node: None,
            effect_tab_advanced: false,
            compact_chain_tiles: None,
            chain_stage_inset: 0.0,
            preset_chooser_open: false,
            preset_chooser_tab: PresetChooserTab::Presets,
            preset_chooser_folder: String::new(),
            preset_search: TextEdit::new(""),
            preset_new_folder_name: TextEdit::new(""),
            new_preset_menu_open: false,
            preset_extra_menu_open: false,
            save_preset_modal_open: false,
            save_preset_as_mode: false,
            save_preset_name: TextEdit::new(""),
            save_preset_category: String::new(),
            save_preset_desc: TextEdit::new(""),
            save_preset_tags: TextEdit::new(""),
            save_preset_selected_tags: HashSet::new(),
            save_preset_folder_id: String::new(),
            save_preset_folder_open: false,
            save_preset_folders: Vec::new(),
            save_preset_designed_peak: None,
            leaving: None,
            undo_toast: None,
            open_loop_once_saved: String::new(),
            form_was: Default::default(),
            editing_knob: None,
            layout_picker_open: false,
            layout_picker_tab: 0,
            layout_picker_selected_id: String::new(),
            layout_picker_scope: "effectType".to_string(),
            layout_picker_keyword: TextEdit::new(""),
            preset_details_id: None,
            theme_flyout_open: false,
            controls_sheet_open: false,
            options_sheet_open: false,
            global_eq_open: false,
            input_levelling_flyout_open: false,
            input_levelling_tab: InputLevellingTab::Levelling,
            input_levelling_modal_open: false,
            input_levelling_name: TextEdit::new(""),
            input_levelling_desc: TextEdit::new(""),
            pickup_guitar_name: TextEdit::new(""),
            last_pickup_response_sig: 0,
            preset_details_scene_idx: 0,
            community_detail_scene_idx: 0,
            multi_rig_save_modal_open: false,
            multi_rig_save_id: None,
            multi_rig_save_name: TextEdit::new(tr("app.multiRigMix")),
            multi_rig_save_desc: TextEdit::new(""),
            multi_rig_save_tags: TextEdit::new(""),
            multi_rig_save_selected_tags: HashSet::new(),
            midi_edit_slot_id: None,
            midi_edit_label: TextEdit::new(""),
            midi_edit_address: TextEdit::new(""),
            input_mode_flyout_open: false,
            gate_settings_flyout_open: false,
            transpose_flyout_open: false,
            gate_more_open: false,
            output_status_flyout_open: false,
            bpm_popover_open: false,
            demo_clip_menu_open: false,
            record_menu_open: false,
            tuner_modal_open: false,
            metronome_modal_open: false,
            midi_modal_open: false,
            midi_modal_tab: MidiModalTab::Mappings,
            looper_strip_open: false,
            looper_layers_open: false,
            looper_projects_open: false,
            looper_options_open: false,
            looper_export_open: false,
            looper_title_edit: TextEdit::new(tr("common.untitledLoop")),
            last_looper_project_sig: String::new(),
            looper_enabled_sent: None,
            watching_audio_levels: false,
            effect_presets_menu_open: false,
            effect_preset_save_name: TextEdit::new(""),
            effect_preset_pick: Default::default(),
            effect_dsp_drawer_open: false,
            effect_rename_node_id: None,
            effect_rename_edit: TextEdit::new(""),
            scene_rename_id: None,
            scene_rename_edit: TextEdit::new(""),
            ir_slot_drawer_open: false,
            ir_list_source: 0,
            ir_align_view: None,
            effect_picker: None,
            picker_category: "amp".to_string(),
            picker_search: TextEdit::new(""),
            resource_picker: None,
            resource_search: TextEdit::new(""),
            context_menu: None,
            enum_menu: None,
            dropdown: None,
            anchor_rects: std::collections::HashMap::new(),
            sg_setup_open: false,
            community_autoloaded: false,
            t3k_autoloaded: false,
            t3k_discover_hero_idx: 0,
            t3k_creator_filter: None,
            t3k_desc_expanded: false,
            t3k_autoselected_tone_id: String::new(),
            tones_local_setlist_synced: false,
            pt_last_project_restored: false,
            backing_player_open: false,
            backing_player_minimized: false,
            backing_player_pos: [-1.0, -1.0],
            backing_player_viewport: None,
            last_yt_player_sig: String::new(),
            practice_tab_sync: Box::new(PracticeTabSync::default()),
            midi_learn_menu: None,
            chain_mixer_view: false,
            tones_tab: TonesTab::Community, // Default to Community Presets (falls back to Your Presets if toneSharing disabled)
            tones_community_section: CommunitySection::Presets,
            tones_community_search: TextEdit::new(""),
            tones_community_search_executed: String::new(),
            tones_community_search_last_seen: String::new(),
            tones_community_search_changed_at: None,
            pending_focus_key: None,
            tones_community_list_view: false,
            dsp_ceiling_edit: TextEdit::new(""),
            dsp_cal_edit: TextEdit::new(""),
            looper_offset_edit: TextEdit::new(""),
            tones_local_setlist_open: false,
            phone_setlist_open: false,
            tones_t3k_mode: T3kMode::Discover,
            tones_t3k_search: TextEdit::new(""),
            tones_t3k_category: "pedal".to_string(),
            tones_t3k_sort: "popular".to_string(),
            images_waiting: Vec::new(),
            images_out: 0,
            lib_ui: crate::ui::library::LibraryUi::default(),
            tones_lib_search: TextEdit::new(""),
            tones_lib_selected: std::collections::HashSet::new(),
            preset_chooser_reveal: false,
            preset_chooser_menu: None,
            chooser_folder_seen: String::new(),
            adopted_preset: String::new(),
            preset_chooser_tags: std::collections::HashSet::new(),
            resource_picker_tab: ResourcePickerTab::Library,
            ir_drawer_search: TextEdit::new(""),
            rp_t3k_mode: RpT3kMode::Browse,
            rp_t3k_category: "all".to_string(),
            rp_t3k_sort: "popular".to_string(),
            rp_t3k_expanded_tone_id: None,
            rp_t3k_detail_tab: RpT3kDetailTab::Models,
            rp_t3k_sig: String::new(),
            jam_section: JamSection::BackingTracks, // Falls back to Scale Guide with the backing tracks switched off
            jam_backing_search: TextEdit::new(""),
            jam_practice_tab: PracticeTab::Loops,
            pt_mix_open: false,
            jam_practice_link_title: TextEdit::new(""),
            jam_practice_link_url: TextEdit::new(""),
            jam_riff_search: TextEdit::new(""),
            jam_riff_filter: RiffFilter::All,
            jam_riff_capture_open: false,
            jam_riff_save_title: TextEdit::new(tr("common.newRiff")),
            setlist_editing_bank: None,
            setlist_bank_name_edit: TextEdit::new(""),
            settings_tab: SettingsTab::General,
            settings_perf_subtab: PerfSubTab::Processing,
            settings_ui_subtab: UiSubTab::Interface,
            page_before_settings: Page::Chain,
            page_before_tuner: Page::Chain,
            tuner_running: false,
            update_check_done: false,
            practice_loop_save_at: None,
            scale_guide_was_visible: false,
            deferred_startup_sent,
            resource_library_usage_requested: false,
            local_index_status_requested: false,
            scale_guide_catalog_requested: false,
            ui_view: Default::default(),
            dragging_node_id: None,
            chain_drag_start: None,
            chain_drag_bypass_armed: false,
            preset_details_chain_scroll_x: 0.0,
            preset_details_chain_drag_origin: None,
            preset_details_chain_view_w: 0.0,
            drag_hover_target: None,
            scene_drag_hover: None,
            eq_drag_state: None,
            eq_picked_bands: BTreeMap::new(),
            last_telemetry_paint: Instant::now(),
            control_bar_sides: [322.0, 300.0],
            compact_strip_inset: 0.0,
            dialog_page_state: DialogPages::default(),
            app_top: 0.0,
            safe_area: Default::default(),
            last_response_node_id: String::new(),
            last_response_sig: 0,
            missing_check_due: true,
            last_ir_align_sig: String::new(),
            lease_last_renew: Instant::now(),
            gate_learn_applied_sig: String::new(),
            enum_picker_search: TextEdit::new(""),
            enum_picker_group: String::new(),
            enum_picker_scroll_due: false,
            active_crossover: None,
            youtube_api_key_edit: TextEdit::new(""),
            hosted_plugin_search: TextEdit::new(""),
            hosted_plugin_favs_only: false,
            update_modal_open: false,
            ts_auth_modal_open: false,
            ts_auth_email: TextEdit::new(""),
            ts_auth_code: TextEdit::new(""),
            ts_publish_modal_open: false,
            ts_publish_title: TextEdit::new(""),
            ts_publish_desc: TextEdit::new(""),
            ts_publish_selected_tags: Vec::new(),
            sg_custom_prog_open: false,
            sg_custom_prog_edit_id: None,
            sg_custom_prog_list: Vec::new(),
            sg_custom_prog_name: TextEdit::new(""),
            sg_custom_prog_chords: TextEdit::new(""),
            practice_eq_modal_open: false,
            riff_save_tags: TextEdit::new(""),
            riff_save_tag_list: Vec::new(),
            riff_save_notes: TextEdit::new(""),
            blend_editor: Box::default(),
            composite_editor: Box::default(),
            layout_designer: Box::default(),
            wasm_designer: Box::default(),
            midi_add_target_open: false,
            midi_output_open: false,
            midi_target_search: TextEdit::new(""),
            midi_all_effects_open: false,
            setlist_assign_pad: 0,
            resource_picker_for_cab_match: false,
            confirm_modal: None,
            audition: None,
            dragging_library: None,
            dragging_preset: None,
            library_drop_hover: None,
            command_palette_open: false,
            command_palette_query: TextEdit::new(""),
            command_palette_selected: 0,
            command_palette_selected_query: String::new(),
            layout_prefs_hydrated: false,
            audio_dropdown_open: None,
            looper_layer_rename_id: None,
            looper_layer_rename_edit: TextEdit::new(""),
            ts_pack_modal_open: false,
            ts_pack_edit_id: String::new(),
            ts_pack_title: TextEdit::new(""),
            ts_pack_desc: TextEdit::new(""),
            ts_profile_name: TextEdit::new(""),
            ts_profile_bio: TextEdit::new(""),
            ts_publish_pack_id: String::new(),
            t3k_audio_start_sec: 0.0,
            t3k_audio_end_sec: 10.0,
            jam_ui: JamUi::default(),
            pt_editing_loop_idx: None,
            pt_editing_loop_name: TextEdit::new(""),
            pt_editing_loop_start: TextEdit::new(""),
            pt_editing_loop_end: TextEdit::new(""),
            jam_riff_edit_adv_open: false,
            sg_custom_deg_idx: 0,
            sg_custom_qual_idx: 0,
            tones_t3k_selected_models: HashSet::new(),
            jam_riff_selected_tags: HashSet::new(),
            jam_riff_edit_categories: TextEdit::new(""),
            jam_riff_edit_favorite: false,
            jam_riff_edit_used: false,
            jam_riff_edit_song: TextEdit::new(""),
            jam_riff_edit_preset_id: String::new(),
            jam_riff_export_rate: 0,
            pt_project_sel: String::new(),
            pt_project_name: crate::text_field::TextEdit::new(""),
            pt_project_include_preset: false,
            pt_opened_without_preset: None,
            pt_pending_project: None,
            pt_pending_by_itself: false,
            pt_last_file: 0,
            jam_riff_repeat: true,
            setlist_effects_edit_mode: false,
            setlist_dragging_pad: None,
            tuner_ref_edit: TextEdit::new(""),
            metronome_bpm_field: TextEdit::new(""),
            metronome_bpm_edit: TextEdit::new("120.0"),
            riff_library_path_edit: TextEdit::new(""),
            collection_search: TextEdit::new(""),
            namz_import_open: false,
            library_export_all: false,
            namz_import_path: TextEdit::new(""),
            last_seen_preset_saved_seq: 0,
            ts_auth_checked_sid: String::new(),
            sharing: Box::default(),
            dynamic_widths: std::collections::HashMap::new(),
            layout_fit: Default::default(),
            stage_zoom: Box::default(),
            knob_edit_dummy: TextEdit::new(""),
            gate_learn_preset_id: String::new(),
            last_spectrum_watch_key: String::new(),
            pending_composite_edit_id: None,
        };
        // Back where the user was, from the state the startup pump brought; done here, before a
        // headless scene sets its own page, so a scene always shows what it names.
        app.sync_ui_view_state();
        app.maybe_check_for_updates();
        app
    }

    /// The engine's levels, for a view that has to be rebuilt when they change. A meter should
    /// bind to `live_levels` instead.
    pub fn levels(&self) -> &crate::model::TelemetryState {
        self.live_levels.note_view_read();
        &self.client.telemetry
    }

    /// The engine's performance and loudness figures, for a view; see [`Self::levels`].
    pub fn dsp_perf(&self) -> &crate::model_ext::DspPerfState {
        self.live_levels.note_view_read();
        &self.client.ext.dsp_perf
    }

    /// Whether to rehearse the next page now, `changed` being what the last poll reported.
    pub fn rehearsal_due(&mut self, changed: bool) -> bool {
        let look = crate::rehearsal::Look(self.client.theme.clone(), self.client.zoom, self.viewport);
        let busy = changed || !self.client.have_state || self.is_heavy_modal_open();
        let due = self.rehearsal.due(look, self.page, busy, Instant::now());

        // Jam can open on the Scale Guide, which is empty until the engine has worked it out. Ask
        // now, so the page is rehearsed, and first shown, as it will be.
        if due {
            self.proto.scale_guide_view_if_changed(&self.client.ext.scale_guide);
        }

        due
    }

    pub fn theme(&self) -> Theme {
        Theme::by_name(&self.client.theme)
    }

    /// Web UI's compact breakpoint rule (`compactMode.ts` / `WideFrame.cpp`):
    /// compact at or below 980 wide or 620 high unless overridden by `density`.
    pub fn is_wide(&self) -> bool {
        match self.client.density {
            DensityMode::Full => true,
            DensityMode::Compact => false,
            DensityMode::Auto => self.viewport[0] > 980.0 && self.viewport[1] > 620.0,
        }
    }

    /// Whether the control bar is one line: in a small window, and in a large one on every view but
    /// Play, where a page of presets or settings needs the height more than the knobs do.
    pub fn control_strip(&self) -> bool {
        !self.is_wide() || matches!(self.page, Page::Tones | Page::Jam | Page::Settings)
    }

    /// Whether an effect's controls have taken the signal chain's place, and need a way back to it.
    pub fn on_effect_sub_view(&self) -> bool {
        self.page == Page::Effect && !self.is_split()
    }

    /// Portrait `stack` compact layout (`compactMode.ts`): compact AND `width <= height`.
    pub fn is_portrait_stack(&self) -> bool {
        !self.is_wide() && self.viewport[0] <= self.viewport[1]
    }

    /// The compact layout with the navigation down the left side.
    pub fn has_nav_rail(&self) -> bool {
        !self.is_wide() && !self.is_portrait_stack()
    }

    /// A phone held upright, or a window as narrow: the WebView's `max-width: 600px` in compact.
    pub fn is_narrow(&self) -> bool {
        !self.is_wide() && self.viewport[0] <= 600.0
    }

    /// A window the size of a phone, held either way: each page has one bar over it
    /// (`ui/page_bar.rs`) in place of its tabs, toolbars and panes.
    pub fn is_phone(&self) -> bool {
        self.is_narrow() || (!self.is_wide() && self.viewport[1] < 520.0)
    }

    /// How wide a dialog of width `w` is in this window: all but a margin of a smaller one, clear
    /// of the system's bars.
    pub fn fit_w(&self, w: f32) -> f32 {
        w.min((self.right_edge() - self.left_edge() - 2.0 * EDGE_GAP).max(1.0))
            .max(1.0)
    }

    /// Where a menu or dialog has to start at the left: clear of a camera in the screen.
    pub fn left_edge(&self) -> f32 {
        self.safe_area.get()[3]
    }

    /// Where a menu or dialog has to start at the top: clear of the status bar.
    pub fn top_edge(&self) -> f32 {
        self.safe_area.get()[0]
    }

    /// The nearest place to `x` where something `w` wide is all in reach.
    pub fn place_x(&self, x: f32, w: f32) -> f32 {
        let least = self.left_edge() + EDGE_GAP;
        x.clamp(least, (self.right_edge() - w - EDGE_GAP).max(least))
    }

    /// The nearest place to `y` where something `h` tall is all in reach.
    pub fn place_y(&self, y: f32, h: f32) -> f32 {
        let least = self.top_edge() + EDGE_GAP;
        y.clamp(least, (self.bottom_edge() - h - EDGE_GAP).max(least))
    }

    /// Where a menu has to end on the right: clear of the system's buttons.
    pub fn right_edge(&self) -> f32 {
        self.viewport[0] - self.safe_area.get()[1]
    }

    /// Where a menu has to end at the bottom.
    pub fn bottom_edge(&self) -> f32 {
        self.viewport[1] - self.safe_area.get()[2]
    }

    /// Whether the bank name editor is showing: it shows on the bank it was opened for, once that
    /// bank is the current one.
    pub fn setlist_bank_editor_open(&self) -> bool {
        let sl = &self.client.ext.setlists;
        let current = sl
            .banks
            .iter()
            .find(|b| b.id == sl.active_setlist_id)
            .or(sl.banks.first());
        self.setlist_editing_bank
            .as_ref()
            .is_some_and(|id| current.is_some_and(|b| &b.id == id))
    }

    /// How high a dialog of height `h` is in this window: all but a margin of a smaller one, clear
    /// of the system's bars.
    pub fn fit_h(&self, h: f32) -> f32 {
        h.min((self.bottom_edge() - self.top_edge() - 2.0 * EDGE_GAP).max(1.0))
            .max(1.0)
    }

    /// The most height a dialog may take; past it the dialog scrolls.
    pub fn dialog_room(&self) -> f32 {
        self.fit_h(f32::INFINITY)
    }

    /// The width of the compact top bar and footer.
    pub fn compact_strip_width(&self) -> f32 {
        self.viewport[0] - self.compact_strip_inset
    }

    /// Compact split view: shows chain over effect editor simultaneously.
    /// Landscape splits when height >= 520; portrait splits when width >= 600 && height >= 800.
    pub fn is_split(&self) -> bool {
        if self.is_wide() {
            true
        } else if self.is_portrait_stack() {
            self.viewport[0] >= 600.0 && self.viewport[1] >= 800.0
        } else {
            self.viewport[1] >= 520.0
        }
    }
}
