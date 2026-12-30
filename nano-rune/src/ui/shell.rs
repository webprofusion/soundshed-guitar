use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, Destination, DialogPage};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::Page;
use crate::theme::{THEMES, Theme, argb, set_alpha};
use crate::ui::dialog::{APP, Centred, layer, title_bar};
use crate::ui::on_screen_keyboard::keyboard_shift;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::stage_zoom::{zoomed_chain, zoomed_panel};
use crate::ui::tools_modals::{looper_button_name, looper_button_tip, looper_state_ink};
use crate::ui::widgets::{ButtonLook, dressed, icon_el, skinned_button};
use crate::ui::{
    chain, control_bar, designers, effect_panel, footer, jam, preset_details, setlist, settings, tones, tools_modals,
    widgets,
};
use rune::{Color, Cursor, Cx, El, HelpLook, ScrollSpec, Tx, col, el, row, spacer, text, text_input};
use serde_json::json;

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    s.live_levels.begin_view();
    let theme = s.theme();
    cx.zoom(s.client.zoom);
    cx.web_focus();
    cx.press_on_return();
    cx.focus_into_popovers();
    cx.tab_into_view();
    cx.focus_ring(2.0, 2.0, theme.accent());
    cx.press_cursor(Cursor::Pointer);
    cx.help_look(
        HelpLook::system(!theme.is_light())
            .fill(theme.modal_bg_raised())
            .ink(theme.modal_text())
            .ring(1.0, theme.border_medium())
            .radius(6.0)
            .padding(8.0, 5.0)
            .font(theme.ui_font(11.0, 500.0))
            .delay(0.45),
    );
    let wide = s.is_wide();
    let split = s.is_split();
    let portrait = s.is_portrait_stack();

    let dialogs = s.dialog_pages();
    // An editor over the preset bar and the footer as well.
    let bars = !dialogs.last().is_some_and(|page| page.is_full_height());
    let stage_content = build_page_content(s, &theme, wide, split);
    let stage_content = if wide {
        stage_content
    } else {
        under_dialog_pages(s, &theme, stage_content, &dialogs)
    };
    // Keep the frame clear of the iOS status bar, home indicator and rounded corners (zero on the
    // desktop); the root's background still runs to the screen edges.
    let [safe_top, safe_right, safe_bottom, safe_left] = cx.safe_area();
    s.safe_area.set([safe_top, safe_right, safe_bottom, safe_left]);

    let frame = if wide {
        let hairline = || el().w_full().h(1.0).fill(set_alpha(theme.text(), 0.08));
        let mut c = col()
            .w_full()
            .h_full()
            .child(build_wide_tab_bar(s, &theme))
            .child(hairline())
            .child(if s.control_strip() {
                control_bar::build_compact_top_bar(s, &theme)
            } else {
                control_bar::build_wide_control_bar(s, &theme).key("ctrl/full")
            })
            .children(control_bar::build_device_notice(s, &theme))
            .child(hairline())
            .child(stage_content);

        if s.looper_strip_shown() {
            c = c.child(hairline()).child(tools_modals::build_looper_strip(s, &theme));
        }

        c.child(hairline()).child(footer::build_wide_footer(s, &theme))
    } else if portrait {
        // Portrait `stack` compact layout (`compactMode.ts`): horizontal nav + top bar
        let hairline = || el().w_full().h(1.0).fill(set_alpha(theme.text(), 0.08));
        let mut c = col()
            .w_full()
            .h_full()
            .child(build_portrait_nav_bar(s, &theme))
            .child(hairline());

        if bars {
            c = c
                .child(control_bar::build_compact_top_bar(s, &theme))
                .children(control_bar::build_device_notice(s, &theme))
                .child(hairline());
        }

        // Keyed: by their place in the column, what is below the notice would be taken for other
        // elements as it comes and goes, and slide there.
        c = c.child(stage_content);

        if bars && s.looper_strip_shown() {
            c = c
                .child(hairline().key("stack/looper-line"))
                .child(tools_modals::build_looper_strip(s, &theme));
        }

        if bars {
            c = c.child(hairline().key("stack/footer-line")).child(
                el().key("stack/footer")
                    .w_full()
                    .child(footer::build_compact_footer(s, &theme)),
            );
        }

        c
    } else {
        let hairline = || el().w_full().h(1.0).fill(set_alpha(theme.text(), 0.08));
        let vline = || el().w(1.0).h_full().fill(set_alpha(theme.text(), 0.08));
        let mut right_col = col().grow(1.0).min_w(0.0).h_full();

        if bars {
            right_col = right_col
                .child(control_bar::build_compact_top_bar(s, &theme))
                .children(control_bar::build_device_notice(s, &theme))
                .child(hairline());
        }

        right_col = right_col.child(stage_content);

        if bars && s.looper_strip_shown() {
            right_col = right_col
                .child(hairline())
                .child(tools_modals::build_looper_strip(s, &theme));
        }

        if bars {
            right_col = right_col
                .child(hairline())
                .child(footer::build_compact_footer(s, &theme));
        }

        row()
            .w_full()
            .h_full()
            .child(build_compact_rail(s, &theme, s.viewport[1] - safe_top - safe_bottom))
            .child(vline())
            .child(right_col)
    };

    let frame = el()
        .w_full()
        .h_full()
        .pt(safe_top)
        .pr(safe_right)
        .pb(safe_bottom)
        .pl(safe_left)
        .child(frame);

    let mut root = el()
        .key("root")
        .w_full()
        .h_full()
        .fill(theme.bg())
        .on_drop_files(|s: &mut AppState, files, _tx| s.handle_dropped_files(files))
        .on_layout_tx(|s: &mut AppState, r, tx| {
            // on_layout reports [x, y, width, height].
            let (w, h) = (r[2], r[3]);

            if (s.viewport[0] - w).abs() > 1.0 || (s.viewport[1] - h).abs() > 1.0 {
                s.viewport = [w, h];
            } else {
                tx.live_only();
            }
        })
        .accepts_payload(|_s: &AppState, payload| payload.is::<chain::ChainNodeDrag>())
        .on_payload_hover(|s: &mut AppState, hover, _tx| {
            if hover.left() {
                s.chain_drag_bypass_armed = false;
            } else if let (Some([sx, sy]), Some(pt)) = (s.chain_drag_start, hover.point()) {
                s.chain_drag_bypass_armed = chain::is_bypass_flick(pt.window_x - sx, pt.window_y - sy);
            }
        })
        .on_payload_drop_as::<AppState, chain::ChainNodeDrag>(|s, drag, pt, _tx| {
            if let Some([sx, sy]) = s.chain_drag_start
                && chain::is_bypass_flick(pt.window_x - sx, pt.window_y - sy)
            {
                let next_enabled = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&drag.node_id))
                    .map(|n| !n.enabled)
                    .unwrap_or(true);
                s.proto.set_node_bypassed(&mut s.client, &drag.node_id, next_enabled);
            }

            s.chain_drag_start = None;
            s.chain_drag_bypass_armed = false;
        });

    // What is open keeps the keyboard and the pointer from the rest of this; the messages over it
    // stay in reach.
    let mut app = el()
        .key(APP)
        .absolute(0.0, -keyboard_shift(s, cx, safe_top))
        .w_full()
        .h_full()
        .on_layout_tx(|s: &mut AppState, r, tx| {
            if s.app_top != r[1] {
                s.app_top = r[1];
            } else {
                tx.live_only();
            }
        })
        .child(frame);

    // Popovers, flyouts, modals & context menus
    if s.preset_chooser_open {
        app = app.child(layer(footer::build_preset_chooser_overlay(s, &theme)));
    }

    if s.new_preset_menu_open {
        app = app.child(layer(control_bar::build_new_preset_menu_overlay(s, &theme)));
    }

    if s.preset_extra_menu_open {
        app = app.child(layer(control_bar::build_preset_extra_menu_overlay(s, &theme)));
    }

    if s.save_preset_modal_open {
        app = app.child(layer(control_bar::build_save_preset_modal_overlay(s, &theme)));
    }

    if s.multi_rig_save_modal_open {
        app = app.child(layer(chain::build_save_multi_rig_modal_overlay(s, &theme)));
    }

    if wide && s.preset_details_id.is_some() {
        app = app.child(layer(preset_details::build_local_preset_details_modal(s, &theme)));
    }

    // Under the flyouts its own controls open.
    if s.controls_sheet_open && s.control_strip() {
        app = app.child(layer(control_bar::build_controls_sheet_overlay(s, &theme)));
    }

    if s.input_mode_flyout_open {
        app = app.child(layer(control_bar::build_input_mode_flyout_overlay(s, &theme)));
    } else if s.client.ext.other_input_hint.suggested_mode.is_some() {
        app = app.child(control_bar::build_other_input_hint_overlay(s, &theme));
    }

    if s.input_levelling_flyout_open {
        app = app.child(layer(control_bar::build_input_levelling_flyout_overlay(s, &theme)));
    }

    if s.input_levelling_modal_open {
        app = app.child(layer(control_bar::build_input_levelling_modal_overlay(s, &theme)));
    }

    if s.gate_settings_flyout_open {
        app = app.child(layer(control_bar::build_gate_settings_flyout_overlay(s, &theme)));
    }

    if s.output_status_flyout_open {
        app = app.child(layer(control_bar::build_output_status_flyout_overlay(s, &theme)));
    }

    if s.bpm_popover_open {
        app = app.child(layer(footer::build_bpm_popover_overlay(s, &theme)));
    }

    if s.record_menu_open {
        app = app.child(layer(footer::build_record_menu_overlay(s, &theme)));
    }

    if s.demo_clip_menu_open {
        app = app.child(layer(footer::build_demo_clip_menu_overlay(s, &theme)));
    }

    if s.theme_flyout_open {
        app = app.child(layer(footer::build_theme_flyout_overlay(s, &theme)));
    }

    if s.options_sheet_open {
        app = app.child(layer(footer::build_options_sheet_overlay(s, &theme)));
    }

    if wide && s.global_eq_open {
        app = app.child(layer(crate::ui::eq_panel::build_eq_modal_overlay(
            s,
            &theme,
            crate::ui::eq_panel::EqTarget::Global,
        )));
    }

    if s.tuner_modal_open {
        app = app.child(layer(tools_modals::build_tuner_modal_overlay(s, &theme)));
    } else if s.page != Page::Tuner {
        s.tuner_puck_snapped.set(false);
    }

    if s.metronome_modal_open {
        app = app.child(layer(tools_modals::build_metronome_modal_overlay(s, &theme)));
    }

    if wide && s.midi_modal_open {
        app = app.child(layer(tools_modals::build_midi_modal_overlay(s, &theme)));
    }

    if s.jam_riff_capture_open {
        app = app.child(layer(jam::build_riff_capture_modal_overlay(s, &theme)));
    }

    if s.effect_picker.is_some() && !s.fx_picker_docked() {
        app = app.child(layer(chain::build_effect_picker_overlay(s, &theme)));
    }

    if s.backing_player_open {
        app = app.child(jam::build_youtube_player_overlay(s, &theme));
    }

    if s.dragging_library.is_some() {
        app = app.child(tones::build_library_drop_strip(s, &theme));
    }

    if wide && s.blend_editor.open {
        app = app.child(layer(
            designers::build_blend_editor_modal_overlay(s, &theme)
                .children(designers::build_add_models_overlay(s, &theme)),
        ));
    }

    if !s.layout_designer.open {
        app = app.children(effect_panel::panel_overlays(s, &theme).into_iter().map(layer));
    }

    if s.layout_picker_open {
        app = app.child(layer(crate::ui::layout_choice::build_layout_picker_overlay(s, &theme)));
    }

    if s.update_modal_open {
        app = app.child(layer(control_bar::build_update_modal_overlay(s, &theme)));
    }

    if s.ts_auth_modal_open {
        app = app.child(layer(tones::build_ts_auth_modal_overlay(s, &theme)));
    }

    if wide && s.ts_publish_modal_open {
        app = app.child(layer(tones::build_ts_publish_modal_overlay(s, &theme)));
    }

    if wide && s.ts_pack_modal_open {
        app = app.child(layer(tones::build_ts_pack_modal_overlay(s, &theme)));
    }

    if s.sharing.terms_open {
        app = app.child(layer(tones::build_ts_terms_modal_overlay(s, &theme)));
    }

    if wide && s.client.ext.community_pack_detail.is_some() {
        app = app.child(layer(tones::build_ts_pack_detail_modal_overlay(s, &theme)));
    }

    if s.sharing.admin.is_some() {
        app = app.child(layer(tones::build_ts_admin_edit_modal_overlay(s, &theme)));
    }

    if wide && s.client.ext.community_item_detail.is_some() {
        app = app.child(layer(preset_details::build_community_preset_details_modal(s, &theme)));
    }

    if s.practice_eq_modal_open {
        app = app.child(layer(crate::ui::eq_panel::build_eq_modal_overlay(
            s,
            &theme,
            crate::ui::eq_panel::EqTarget::Practice,
        )));
    }

    if wide && s.composite_editor.open {
        app = app.child(layer(designers::build_composite_editor_modal_overlay(s, &theme)));
    }

    if s.layout_designer.open {
        let over = designers::layout_designer_overlays(s, &theme);

        if wide {
            app = app.child(layer(
                designers::build_layout_designer_modal_overlay(s, &theme).children(over),
            ));
        } else {
            app = app.children(over.into_iter().map(layer));
        }

        // Its preview opens them as the effect panel does.
        app = app.children(effect_panel::panel_overlays(s, &theme).into_iter().map(layer));
    }

    if wide && s.wasm_designer.open {
        app = app.child(layer(designers::build_wasm_designer_modal_overlay(s, &theme)));
    }

    app = app.children(
        crate::ui::library::view::build_overlays(s, &theme)
            .into_iter()
            .map(layer),
    );

    if s.command_palette_open {
        app = app.child(layer(build_command_palette_overlay(s, &theme)));
    }

    if s.confirm_modal.is_some() {
        app = app.child(layer(build_confirm_modal_overlay(s, &theme)));
    }

    if s.pt_mix_open {
        app = app.child(layer(jam::build_practice_mix_overlay(s, &theme)));
    }

    if s.sg_setup_open {
        app = app.child(layer(jam::build_scale_setup_overlay(s, &theme)));
    }

    // Last: a dropdown list opens over whatever modal holds its trigger.
    // The EQ dialogs open it as well as the effect panel, so it is over both.
    if s.enum_menu.is_some() {
        app = app.child(layer(effect_panel::build_enum_menu_overlay(s, &theme)));
    }

    if s.dropdown.is_some() {
        app = app.child(layer(widgets::build_dropdown_overlay(s, &theme)));
    }

    root = root.child(app);

    // Floating MIDI / Key Learn HUD pill whenever armed (matches WebView midiLearnMenu banner)
    if !s.client.ext.automation.midi_learn_slot_id.is_empty() || !s.client.ext.automation.key_learn_slot_id.is_empty() {
        let is_midi = !s.client.ext.automation.midi_learn_slot_id.is_empty();
        let slot_id = if is_midi {
            &s.client.ext.automation.midi_learn_slot_id
        } else {
            &s.client.ext.automation.key_learn_slot_id
        };
        let label = s
            .client
            .ext
            .automation
            .slots
            .iter()
            .find(|sl| sl.slot_id == *slot_id)
            .map(|sl| sl.label.as_str())
            .unwrap_or(tr("common.control"));
        let banner_msg = if is_midi {
            tr_args("app.moveAMidiControlTo", &[("label", &label)])
        } else {
            tr_args("app.pressAKeyToMap", &[("label", &label)])
        };
        let bottom_offset = if s.looper_strip_shown() {
            if s.looper_layers_open { 240.0 } else { 118.0 }
        } else {
            72.0
        } + safe_bottom
            + if s.client.toast.is_some() { 48.0 } else { 0.0 };
        let max_pill_w = (s.viewport[0] - safe_left - safe_right - 32.0).clamp(240.0, 560.0);
        let hud_pill = row()
            .key("learn-hud")
            .max_w(max_pill_w)
            .px(14.0)
            .py(8.0)
            .gap(10.0)
            .center_y()
            .radius(20.0)
            .fill(theme.modal_bg_raised())
            .border(1.5, theme.accent())
            .shadow(6.0, 18.0, argb(0x77000000))
            .child(el().size(8.0, 8.0).min_w(8.0).radius(4.0).fill(theme.accent()))
            .child(
                text(banner_msg)
                    .font(theme.ui_font(11.5, 600.0))
                    .color(theme.modal_text())
                    .wrap(),
            )
            .child(skinned_button(
                "learn-hud/cancel",
                &theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.cancel")),
                None,
                22.0,
                10.0,
                false,
                |s| {
                    s.proto.cancel_midi_learn();
                    s.proto.arm_key_learn("");
                    s.client.ext.automation.midi_learn_slot_id.clear();
                    s.client.ext.automation.key_learn_slot_id.clear();
                },
            ));
        root = root.child(
            row()
                .absolute(safe_left, (s.viewport[1] - bottom_offset - 40.0).max(12.0))
                .w((s.viewport[0] - safe_left - safe_right).max(0.0))
                .justify_center()
                .child(hud_pill),
        );
    }

    // Toast notification banner (centered bottom, wrapped, safe-area aware, matching WebView `notification-area.html`)
    if let Some(msg) = &s.client.toast {
        let bottom_offset = if s.looper_strip_shown() {
            if s.looper_layers_open { 240.0 } else { 118.0 }
        } else {
            72.0
        } + safe_bottom;
        let max_toast_w = (s.viewport[0] - safe_left - safe_right - 32.0).clamp(220.0, 520.0);
        let toast_box = row()
            .key("toast")
            .role("status")
            .max_w(max_toast_w)
            .px(14.0)
            .py(8.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .shadow(4.0, 14.0, argb(0x66000000))
            .on_press(|s: &mut AppState| {
                s.client.toast = None;
                s.client.toast_at = None;
            })
            .child(
                text(msg.as_str())
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text())
                    .wrap()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .children(s.toast_undo().cloned().map(|undo| {
                skinned_button(
                    "toast/undo",
                    &theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.undo")),
                    None,
                    28.0,
                    12.0,
                    false,
                    move |s| {
                        s.client.toast = None;
                        s.undo_toast = None;
                        s.execute_confirm_action(undo.clone());
                    },
                )
            }));
        root = root.child(
            row()
                .pin(Some(safe_left), None, Some(safe_right), Some(bottom_offset.max(48.0)))
                .justify_center()
                .child(toast_box),
        );
    }

    // Rune fades mounted/removed elements in over 0.3 s and out over 0.24 s by default.
    // Land all view, panel, and overlay changes at once unless transition animations are enabled.
    if !s.transition_animations() {
        root = root.instant_changes();
    }

    root
}

fn build_wide_tab_bar(s: &AppState, theme: &Theme) -> El {
    let play_active = matches!(s.page, Page::Chain | Page::Effect);

    let tab = |label: &'static str, active: bool, target: Page| {
        let ts = &theme.skin.tabs;
        let ink = if active {
            if ts.active.colour != 0 {
                argb(ts.active.colour)
            } else {
                theme.accent()
            }
        } else if ts.text.colour != 0 {
            argb(ts.text.colour)
        } else {
            theme.text_secondary()
        };
        let mut item = col()
            .key(format!("tab/{label}"))
            .role("tab")
            .focusable(true)
            .h(36.0)
            .px(12.0)
            .center()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.close_all_popovers();
                s.page = target;
            })
            .child(text(label).font(theme.ui_font(11.0, 700.0).tracking(1.1)).color(ink));

        if active {
            let bar_col = if ts.line != 0 { argb(ts.line) } else { theme.accent() };
            let bar_h = ts.line_width.max(2.0);
            item = item.child(el().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(bar_h).fill(bar_col));
        }

        item
    };

    let settings_active = s.page == Page::Settings;
    let settings_radius = if theme.skin.keys.plain.drawn {
        theme.skin.keys.plain.box_.radius.min(6.0)
    } else {
        6.0
    };
    let settings_btn = el()
        .key("wide/settings")
        .role("button")
        .focusable(true)
        .size(26.0, 26.0)
        .center()
        .radius(settings_radius)
        .fill(if settings_active {
            set_alpha(theme.text(), 0.06)
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if settings_active {
                theme.accent()
            } else {
                theme.border()
            },
        )
        .hover_fill(set_alpha(theme.text(), 0.06))
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| s.toggle_settings())
        .child(icon_el(
            &s.assets,
            "ui-gear",
            15.0,
            if settings_active {
                theme.accent()
            } else {
                theme.text_muted()
            },
        ))
        .help(tr("common.settings"))
        .help_keys(["Ctrl", ","]);

    let quick_jump_btn = el()
        .key("wide/cmd-palette")
        .role("button")
        .focusable(true)
        .size(26.0, 26.0)
        .center()
        .radius(settings_radius)
        .fill(if s.command_palette_open {
            set_alpha(theme.text(), 0.08)
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if s.command_palette_open {
                theme.accent()
            } else {
                Color::TRANSPARENT
            },
        )
        .hover_fill(set_alpha(theme.text(), 0.06))
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.close_all_popovers();
            s.command_palette_open = true;
            s.command_palette_query = crate::text_field::TextEdit::new("");
            s.command_palette_selected = 0;
        })
        .child(icon_el(
            &s.assets,
            "ui-search",
            13.0,
            if s.command_palette_open {
                theme.accent()
            } else {
                theme.text_muted()
            },
        ))
        .help(tr("app.quickJumpPresetsEffectsTools"))
        .help_keys(["Ctrl", "K"]);

    let mut nav_tabs = row()
        .gap(0.0)
        .child(tab(tr("common.playCaps"), play_active, Page::Chain))
        .child(tab(tr("app.tonesCaps"), s.page == Page::Tones, Page::Tones));

    if s.client.ext.is_jam_experience_enabled() {
        nav_tabs = nav_tabs.child(tab(tr("app.jamCaps"), s.page == Page::Jam, Page::Jam));
    }

    nav_tabs = nav_tabs.child(tab(tr("app.performCaps"), s.page == Page::Setlist, Page::Setlist));

    let mut right_actions = row().min_w(180.0).justify_end().center_y().gap(6.0);

    // Docked minimised YouTube backing player chip in the app header (A5-40)
    if s.backing_player_open
        && s.backing_player_minimized
        && let Some(v) = s.client.ext.active_backing_track.clone()
    {
        let is_fav = s.client.ext.backing_favorites.iter().any(|x| x.video_id == v.video_id);
        let v_fav = v.clone();
        right_actions = right_actions.child(
            row()
                .key("hdr/yt-mini")
                .w(268.0)
                .h(26.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.55))
                .child(icon_el(&s.assets, "ui-play", 10.0, theme.accent()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.restoreMinimizedYoutubeBackingPlayer"))
                        .on_press(|s: &mut AppState| {
                            s.backing_player_minimized = false;
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::JAM_PLAYER_UI,
                                json!({
                                    "x": s.backing_player_pos[0],
                                    "y": s.backing_player_pos[1],
                                    "minimized": false,
                                }),
                            );
                        })
                        .child(
                            text(v.title.as_str())
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .children((!v.channel.is_empty()).then(|| {
                            text(v.channel.as_str())
                                .font(theme.ui_font(8.0, 500.0))
                                .color(theme.text_muted())
                                .truncate()
                        })),
                )
                .child(
                    skinned_button(
                        "hdr/yt-fav",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some(if is_fav { "ui-heart-filled" } else { "ui-heart" }),
                        None,
                        Some(20.0),
                        20.0,
                        10.0,
                        false,
                        move |s| {
                            crate::ui::jam::toggle_backing_favorite(s, &v_fav);
                        },
                    )
                    .help(tr("common.favourites")),
                )
                .child(
                    skinned_button(
                        "hdr/yt-exp",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-caret-up"),
                        None,
                        Some(20.0),
                        20.0,
                        10.0,
                        false,
                        |s| {
                            s.backing_player_minimized = false;
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::JAM_PLAYER_UI,
                                json!({
                                    "x": s.backing_player_pos[0],
                                    "y": s.backing_player_pos[1],
                                    "minimized": false,
                                }),
                            );
                        },
                    )
                    .help(tr("jam.expandPlayer")),
                )
                .child(
                    skinned_button(
                        "hdr/yt-close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(20.0),
                        20.0,
                        10.0,
                        false,
                        |s| {
                            s.backing_player_open = false;
                            s.backing_player_minimized = false;
                            s.client.ext.active_backing_track = None;
                        },
                    )
                    .help(tr("jam.closePlayer")),
                ),
        );
    }

    if !s.client.ext.app_info.update_available_version.is_empty() {
        let ver = s.client.ext.app_info.update_available_version.clone();
        right_actions = right_actions.child(
            skinned_button(
                "wide/update-pill",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-download"),
                Some(&tr_args("app.update", &[("version", &ver)])),
                None,
                24.0,
                10.5,
                false,
                |s| {
                    s.close_all_popovers();
                    s.update_modal_open = true;
                },
            )
            .help(tr_args("settings.soundshedGuitarIsAvailable", &[("version", &ver)])),
        );
    }

    right_actions = right_actions.child(quick_jump_btn).child(settings_btn);

    let inner = row()
        .w_full()
        .h(36.0)
        .px(20.0)
        .center_y()
        .child(if s.client.ext.window_custom_caption {
            el().w(180.0)
        } else {
            row()
                .center_y()
                .gap(7.0)
                .w(180.0)
                .child(el().size(7.0, 7.0).radius(3.5).fill(if s.proto.bridge.is_some() {
                    theme.success()
                } else {
                    theme.warning()
                }))
                .child(
                    text(tr("common.soundshedGuitar"))
                        .font(theme.title_font(12.5))
                        .color(theme.text()),
                )
        })
        .child(spacer())
        .child(nav_tabs)
        .child(spacer())
        .child(right_actions);

    dressed(theme, &s.assets, theme.bg(), &theme.skin.backdrops.header, 0.0, inner)
        .w_full()
        .h(36.0)
}

/// The least height that holds a small icon over its label.
const MIN_RAIL_ITEM_H: f32 = 32.0;

/// How tall each labelled button is on the compact rail: `full`, or as much less as keeps the rail's
/// last button, Settings, on a rail `height` tall. `tools` are those that are an icon alone, `tool_h`
/// tall.
fn rail_item_height(height: f32, full: f32, items: usize, tools: usize, tool_h: f32, pad: f32, gap: f32) -> f32 {
    // The spacer between the two groups has a gap on both sides.
    let gaps = gap * (items + tools) as f32;
    let room = height - 2.0 * pad - gaps - tools as f32 * tool_h;
    (room / items as f32).floor().clamp(MIN_RAIL_ITEM_H, full)
}

/// 60 px compact left rail (identical to Nano Q `ShellFrame.cpp` and `nq-ref-dark.png`).
fn build_compact_rail(s: &AppState, theme: &Theme, height: f32) -> El {
    let play_active = matches!(s.page, Page::Chain | Page::Effect);

    // A phone held sideways: the rail closes up so Settings, its last button, stays on it.
    let short = s.viewport[1] < 440.0;
    let (item_h, tool_h, gap, pad) = if short {
        (42.0, 32.0, 2.0, 4.0)
    } else {
        (48.0, 38.0, 6.0, 8.0)
    };
    let update = !s.client.ext.app_info.update_available_version.is_empty();
    let items = 3 + usize::from(s.client.ext.is_jam_experience_enabled());
    // The tuner and the looper have labels too; the update and Settings are icons alone.
    let labelled = items + 1 + usize::from(s.looper_available());
    let item_h = rail_item_height(height, item_h, labelled, 1 + usize::from(update), tool_h, pad, gap);
    let labelled_btn = |key: &str, icon_name: &str, label_str: &str, active: bool, icon_ink: Option<Color>| {
        let ink = if active { theme.accent() } else { theme.text_secondary() };
        let mut btn = col()
            .key(key)
            .focusable(true)
            // As wide as the rail allows: PERFORM is the longest word on it.
            .w(56.0)
            .h(item_h)
            .center()
            .gap(if short { 2.0 } else { 4.0 })
            .radius(8.0)
            .cursor(Cursor::Pointer)
            .child(icon_el(
                &s.assets,
                icon_name,
                if item_h < 38.0 { 16.0 } else { 18.0 },
                icon_ink.unwrap_or(ink),
            ))
            .child(text(label_str).font(theme.ui_font(9.0, 700.0)).color(ink));

        if active {
            btn = btn
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.38));
        } else {
            btn = btn.hover_fill(set_alpha(theme.text(), 0.06));
        }

        btn
    };
    let rail_item = |key: &str, icon_name: &str, label_str: &str, active: bool, target: Page| {
        labelled_btn(key, icon_name, label_str, active, None)
            .role("tab")
            .on_press(move |s: &mut AppState| s.go_to(Destination::Page(target)))
    };

    let tool_btn = |key: &str, icon_name: &str, tip: &str, active: bool, on_click: fn(&mut AppState)| {
        let ink = if active { theme.accent() } else { theme.text_secondary() };
        el().key(key)
            .role("button")
            .focusable(true)
            .size(38.0, tool_h)
            .center()
            .radius(8.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    theme.accent()
                } else {
                    set_alpha(theme.border(), 0.7)
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Pointer)
            .help(tip)
            .on_press(on_click)
            .child(icon_el(&s.assets, icon_name, 17.0, ink))
    };

    let mut top_items = col().items_center().gap(gap);

    // An effect's controls are a view of the chain's, with a way back in their header.
    top_items = top_items.child(rail_item(
        "rail/play",
        "ui-chain",
        tr("common.playCaps"),
        play_active,
        Page::Chain,
    ));
    top_items = top_items.child(rail_item(
        "rail/tones",
        "ui-tones",
        tr("app.tonesCaps"),
        s.page == Page::Tones,
        Page::Tones,
    ));

    if s.client.ext.is_jam_experience_enabled() {
        top_items = top_items.child(rail_item(
            "rail/jam",
            "ui-jam",
            tr("app.jamCaps"),
            s.page == Page::Jam,
            Page::Jam,
        ));
    }

    top_items = top_items.child(rail_item(
        "rail/setlist",
        "ui-pads",
        tr_upper("app.perform"),
        s.page == Page::Setlist,
        Page::Setlist,
    ));

    let mut bottom_items = col().items_center().gap(gap).child(
        labelled_btn("rail/tuner", "ui-tuner", tr_upper("common.tuner"), s.tuner_open(), None)
            .role("button")
            .help(tr("app.tipTuner"))
            .on_press(|s: &mut AppState| s.go_to(Destination::Tuner)),
    );

    if s.looper_available() {
        bottom_items = bottom_items.child(
            labelled_btn(
                "rail/looper",
                "ui-loop",
                tr_upper("app.looper"),
                s.looper_strip_open,
                looper_state_ink(theme, &s.client.ext.looper),
            )
            .role("button")
            .label(looper_button_name(&s.client.ext.looper))
            .help(looper_button_tip(&s.client.ext.looper))
            .on_press(|s: &mut AppState| s.toggle_looper_strip()),
        );
    }

    if update {
        bottom_items = bottom_items.child(tool_btn(
            "rail/update",
            "ui-download",
            tr("app.updateAvailable"),
            s.update_modal_open,
            |s| {
                s.close_all_popovers();
                s.update_modal_open = true;
            },
        ));
    }

    bottom_items = bottom_items.child(tool_btn(
        "rail/settings",
        "ui-gear",
        tr("common.settings"),
        s.page == Page::Settings,
        |s| s.go_to(Destination::Settings),
    ));

    let inner = col()
        .w(60.0)
        .h_full()
        .min_h(0.0)
        .py(pad)
        .gap(gap)
        .items_center()
        .scroll(ScrollSpec::default())
        .child(top_items)
        .child(spacer())
        .child(bottom_items);

    dressed(theme, &s.assets, theme.bar(), &theme.skin.backdrops.header, 0.0, inner)
        .w(60.0)
        .h_full()
}

/// Horizontal navigation bar for portrait `stack` compact layout (`width <= height`).
fn build_portrait_nav_bar(s: &AppState, theme: &Theme) -> El {
    let play_active = matches!(s.page, Page::Chain | Page::Effect | Page::Setlist);
    let nav_btn = |key: &str, icon_name: &str, lbl: &str, active: bool, target: Page| {
        let ink = if active { theme.accent() } else { theme.text_secondary() };
        row()
            .key(key)
            .role("tab")
            .focusable(true)
            .h(30.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    Color::TRANSPARENT
                },
            )
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.go_to(Destination::Page(target)))
            .child(icon_el(&s.assets, icon_name, 14.0, ink))
            .child(text(lbl).font(theme.ui_font(10.0, 700.0)).color(ink))
    };
    let mut bar = row()
        .w_full()
        .h(38.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .child(nav_btn(
            "pnav/play",
            "ui-chain",
            tr("common.playCaps"),
            play_active,
            Page::Chain,
        ))
        .child(nav_btn(
            "pnav/tones",
            "ui-tones",
            tr("app.tonesCaps"),
            s.page == Page::Tones,
            Page::Tones,
        ));

    if s.client.ext.is_jam_experience_enabled() {
        bar = bar.child(nav_btn(
            "pnav/jam",
            "ui-jam",
            tr("app.jamCaps"),
            s.page == Page::Jam,
            Page::Jam,
        ));
    }

    bar = bar.child(spacer());

    if !s.client.ext.app_info.update_available_version.is_empty() {
        bar = bar.child(
            skinned_button(
                "pnav/update",
                theme,
                &s.assets,
                ButtonLook::Active,
                Some("ui-download"),
                None,
                Some(28.0),
                28.0,
                12.0,
                false,
                |s| {
                    s.close_all_popovers();
                    s.update_modal_open = true;
                },
            )
            .help(tr("app.updateAvailable")),
        );
    }

    bar = bar
        .child(
            skinned_button(
                "pnav/tuner",
                theme,
                &s.assets,
                if s.tuner_open() {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some("ui-tuner"),
                None,
                Some(28.0),
                28.0,
                13.0,
                false,
                |s| s.go_to(Destination::Tuner),
            )
            .help(tr("app.tipTuner")),
        )
        .child(
            skinned_button(
                "pnav/settings",
                theme,
                &s.assets,
                if s.page == Page::Settings {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some("ui-gear"),
                None,
                Some(28.0),
                28.0,
                13.0,
                false,
                |s| s.go_to(Destination::Settings),
            )
            .help(tr("common.settings")),
        );
    dressed(theme, &s.assets, theme.bar(), &theme.skin.backdrops.header, 0.0, bar)
        .w_full()
        .h(38.0)
}

fn build_dialog_page(s: &AppState, theme: &Theme, page: DialogPage) -> El {
    match page {
        DialogPage::PresetDetails => preset_details::build_local_preset_details_modal(s, theme),
        DialogPage::GlobalEq => {
            crate::ui::eq_panel::build_eq_modal_overlay(s, theme, crate::ui::eq_panel::EqTarget::Global)
        }
        DialogPage::Midi => tools_modals::build_midi_modal_overlay(s, theme),
        DialogPage::Publish => tones::build_ts_publish_modal_overlay(s, theme),
        DialogPage::Pack => tones::build_ts_pack_modal_overlay(s, theme),
        DialogPage::PackDetail => tones::build_ts_pack_detail_modal_overlay(s, theme),
        DialogPage::CommunityDetails => preset_details::build_community_preset_details_modal(s, theme),
        DialogPage::Blend => designers::build_blend_editor_modal_overlay(s, theme),
        DialogPage::AddModels => designers::build_add_models_overlay(s, theme).unwrap_or_else(el),
        DialogPage::CustomEffect => designers::build_wasm_designer_modal_overlay(s, theme),
        DialogPage::Composite => designers::build_composite_editor_modal_overlay(s, theme),
        DialogPage::LayoutDesigner => designers::build_layout_designer_modal_overlay(s, theme),
        DialogPage::ResourcePicker => crate::ui::resource_picker::build_resource_picker_overlay(s, theme),
    }
}

/// The page, with the dialogs that are pages of a small window over it. What is under the top one
/// keeps its place in its lists, and nothing in it can be pressed or reached by Tab.
fn under_dialog_pages(s: &AppState, theme: &Theme, page: El, dialogs: &[DialogPage]) -> El {
    let under = |el: El, covered: bool| if covered { el.inert() } else { el };
    let mut stage = el().key("stage").w_full().grow(1.0).min_h(0.0).child(under(
        page.key("stage/page").absolute(0.0, 0.0).w_full().h_full(),
        !dialogs.is_empty(),
    ));

    for (i, dialog) in dialogs.iter().enumerate() {
        stage = stage.child(under(
            col()
                .key(format!("stage/{dialog:?}"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(theme.modal_bg())
                // Nothing under it is pressed through it.
                .on_press(|_: &mut AppState| {})
                .child(build_dialog_page(s, theme, *dialog)),
            i + 1 < dialogs.len(),
        ));
    }

    stage
}

fn build_page_content(s: &AppState, theme: &Theme, wide: bool, split: bool) -> El {
    let body = match s.page {
        Page::Chain | Page::Effect => {
            if split {
                build_play_split_stage(s, theme, wide)
            } else if s.page == Page::Chain {
                chain::build_chain_stage(s, theme, true)
            } else {
                effect_panel::build_effect_stage(s, theme, wide)
            }
        }
        Page::Tones => tones::build_tones_page(s, theme),
        Page::Jam => jam::build_jam_page(s, theme),
        // The WebView keeps the signal chain above the pads.
        Page::Setlist if split => col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(zoomed_chain(s, chain::build_chain_stage(s, theme, false)))
            .child(play_split_handle(theme))
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .child(setlist::build_setlist_page(s, theme)),
            ),
        Page::Setlist => setlist::build_setlist_page(s, theme),
        Page::Settings => settings::build_settings_page(s, theme),
        Page::Tuner => tools_modals::build_tuner_page(s, theme),
    };

    dressed(
        theme,
        &s.assets,
        theme.bg(),
        &theme.skin.backdrops.main,
        0.0,
        body.w_full().h_full(),
    )
    .grow(1.0)
    .min_h(0.0)
    .w_full()
}

/// The handle under the signal chain picks one of its two sizes: up for compact tiles, down or a
/// double-click for full cards.
fn play_split_handle(theme: &Theme) -> El {
    el().key("play/split-handle")
        .w_full()
        .h(10.0)
        .center()
        .fill(theme.bg())
        .cursor(Cursor::ResizeNs)
        .on_drag(|s: &mut AppState, drag, _tx| {
            use rune::Phase;

            match drag.phase {
                Phase::Down if drag.clicks >= 2 => s.set_chain_tiles(false),
                Phase::Move if drag.dy.abs() >= 24.0 => s.set_chain_tiles(drag.dy < 0.0),
                _ => {}
            }
        })
        .child(
            el().w(44.0)
                .h(4.0)
                .radius(2.0)
                .fill(set_alpha(theme.text(), 0.28))
                .hover_fill(theme.accent()),
        )
}

fn build_play_split_stage(s: &AppState, theme: &Theme, wide: bool) -> El {
    let chain_part = zoomed_chain(s, chain::build_chain_stage(s, theme, false));

    let split_handle = play_split_handle(theme);

    let bottom_part = if s.fx_picker_docked() {
        chain::build_effect_picker_docked(s, theme)
    } else {
        zoomed_panel(s, effect_panel::build_effect_stage(s, theme, wide))
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(chain_part)
        .child(split_handle)
        .child(bottom_part)
}

/// Reusable confirmation dialog for destructive actions (delete preset/scene/riff/folder/bank/layer/clear looper).
fn build_confirm_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(cm) = &s.confirm_modal else {
        return el().size(0.0, 0.0);
    };
    let action = cm.action.clone();
    let ok_look = if cm.danger {
        ButtonLook::Danger
    } else {
        ButtonLook::Primary
    };
    let card = col()
        .w(520.0)
        .max_w((s.viewport[0] - 32.0).max(280.0))
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.border_medium())
        .shadow(10.0, 32.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            title_bar(
                s,
                theme,
                "confirm/close",
                &cm.title,
                Vec::new(),
                AppState::cancel_confirm,
            )
            .px(20.0)
            .py(12.0),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()));
    let mut body = col().w_full().padding(20.0).gap(14.0).child(
        col()
            .key("confirm/body-scroll")
            .w_full()
            .max_h((s.dialog_room() - 160.0).max(80.0))
            .pr(SCROLL_BAR_W)
            .scroll_with_bar(theme)
            .child(
                text(cm.message.as_str())
                    .font(theme.ui_font(12.0, 400.0))
                    .color(theme.modal_text_muted())
                    .wrap(),
            ),
    );

    if let Some((ph, edit)) = &cm.prompt {
        let act_sub = action.clone();
        body = body.child(
            el().w_full()
                .h(32.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(
                    rune::text_input(edit, theme.ui_font(12.5, 400.0))
                        .key("confirm/prompt-input")
                        .single_line()
                        .label(ph.as_str())
                        .help(ph.as_str())
                        .placeholder(ph.as_str(), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .w_full()
                        .autofocus()
                        .select_all_on_focus(true)
                        .on_layout_tx(|s: &mut AppState, _r, tx: &mut rune::Tx| {
                            if s.pending_focus_key.as_deref() == Some("confirm/prompt-input") {
                                s.pending_focus_key = None;
                                tx.focus("confirm/prompt-input", true);
                            } else {
                                tx.live_only();
                            }
                        })
                        .on_edit(|s: &mut AppState| {
                            if let Some(m) = &mut s.confirm_modal
                                && let Some((_, ed)) = &mut m.prompt
                            {
                                return ed;
                            }

                            &mut s.knob_edit_dummy
                        })
                        .on_submit(move |s: &mut AppState, _tx| {
                            confirm_typed(s, act_sub.clone());
                        }),
                ),
        );
    }

    let mut actions = row().w_full().justify_end().gap(8.0);

    if cm.save.is_some() {
        actions = actions
            .flex_wrap()
            .child(skinned_button(
                "confirm/cancel",
                theme,
                &s.assets,
                ButtonLook::Plain,
                None,
                Some(tr("common.cancel")),
                None,
                30.0,
                12.0,
                false,
                AppState::cancel_confirm,
            ))
            .child(skinned_button(
                "confirm/dont-save",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.dontSave")),
                None,
                30.0,
                12.0,
                false,
                AppState::go_on_without_saving,
            ))
            .child(
                skinned_button(
                    "confirm/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(cm.confirm_label.as_str()),
                    None,
                    30.0,
                    12.0,
                    false,
                    AppState::save_first,
                )
                .on_layout_tx(|s: &mut AppState, _r, tx: &mut rune::Tx| {
                    if s.pending_focus_key.as_deref() == Some("confirm/save") {
                        s.pending_focus_key = None;
                        tx.focus("confirm/save", true);
                    } else {
                        tx.live_only();
                    }
                }),
            );
        return confirm_backdrop(s, card.child(body.child(actions)));
    }

    let (other_label, other_action) = match &cm.other {
        Some((label, act)) => (label.as_str(), Some(act.clone())),
        None => (tr("common.cancel"), None),
    };

    actions = actions.child(skinned_button(
        "confirm/cancel",
        theme,
        &s.assets,
        if cm.also.is_some() {
            ButtonLook::Plain
        } else {
            ButtonLook::Edged
        },
        None,
        Some(other_label),
        None,
        30.0,
        12.0,
        false,
        move |s| {
            s.cancel_confirm();

            if let Some(act) = &other_action {
                s.execute_confirm_action(act.clone());
            }
        },
    ));

    if let Some((label, act)) = cm.also.clone() {
        actions = actions.flex_wrap().child(skinned_button(
            "confirm/also",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(label.as_str()),
            None,
            30.0,
            12.0,
            false,
            move |s| {
                s.confirm_modal = None;
                s.execute_confirm_action(act.clone());
            },
        ));
    }

    actions = actions.child(skinned_button(
        "confirm/ok",
        theme,
        &s.assets,
        ok_look,
        None,
        Some(cm.confirm_label.as_str()),
        None,
        30.0,
        12.0,
        !cm.can_confirm(),
        move |s| confirm_typed(s, action.clone()),
    ));
    confirm_backdrop(s, card.child(body.child(actions)))
}

fn confirm_typed(s: &mut AppState, action: ConfirmAction) {
    if let Some(question) = s.confirm_modal.take_if(|m| m.can_confirm()) {
        s.execute_confirm_action_with_text(action, &question.typed());
    }
}

fn confirm_backdrop(s: &AppState, card: El) -> El {
    el().key("confirm-modal-backdrop")
        .absolute(0.0, 0.0)
        .size(s.viewport[0], s.viewport[1])
        .fill(argb(0x77000000))
        .center_in_reach(s)
        .on_press(|s: &mut AppState| s.cancel_confirm())
        .child(card)
}

struct CommandPaletteEntry {
    key: String,
    badge: &'static str,
    label: String,
    hint: String,
    cb: Box<dyn Fn(&mut AppState)>,
}

fn collect_command_palette_entries(s: &AppState) -> Vec<CommandPaletteEntry> {
    let q = s.command_palette_query.text.trim().to_lowercase();
    let matches_q = |hay: &str| q.is_empty() || q.split_whitespace().all(|tok| hay.to_lowercase().contains(tok));
    let mut out: Vec<CommandPaletteEntry> = Vec::new();
    let mut push = |key: String, badge: &'static str, label: String, hint: String, cb: Box<dyn Fn(&mut AppState)>| {
        if out.len() < 24 {
            out.push(CommandPaletteEntry {
                key,
                badge,
                label,
                hint,
                cb,
            });
        }
    };

    type PaletteAction<'a> = (&'static str, &'a str, &'a str, fn(&mut AppState));
    let actions: &[PaletteAction<'_>] = &[
        (
            tr("app.tool"),
            tr("app.openChromaticTuner"),
            tr("app.tunerIntonation"),
            AppState::open_tuner,
        ),
        (tr("app.tool"), tr("app.openMetronome"), tr("app.bpmBeatGrid"), |s| {
            s.metronome_modal_open = true
        }),
        (
            tr("app.tool"),
            tr("app.openMidiAutomation"),
            tr("app.mappingsKeyboard"),
            |s| {
                s.midi_modal_open = true;
                s.proto.get_automation();
            },
        ),
        (
            tr("app.tool"),
            tr("app.openGlobal4BandEq"),
            tr("app.postChainEq"),
            |s| {
                s.global_eq_open = true;
                s.proto.watch_spectrum("post", "global_eq");
            },
        ),
        (
            tr("app.tool"),
            tr("app.toggleMultiRigMixer"),
            tr("app.blendMultiplePresets"),
            |s| {
                s.page = Page::Chain;
                s.chain_mixer_view = !s.chain_mixer_view;
            },
        ),
        (tr("app.page"), tr("app.goToPlaySignalChain"), tr("app.mainRig"), |s| {
            s.page = Page::Chain
        }),
        (
            tr("app.page"),
            tr("app.goToTonesCommunityPresets"),
            tr("common.browse"),
            |s| s.page = Page::Tones,
        ),
        (
            tr("app.page"),
            tr("app.goToSetlistPerformancePads"),
            tr("app.stageView"),
            |s| s.page = Page::Setlist,
        ),
        (tr("app.page"), tr("app.goToSettings"), "Ctrl+,", |s| {
            s.page_before_settings = s.page_to_come_back_to();
            s.page = Page::Settings;
        }),
    ];

    for (i, (badge, lbl, hint, f)) in actions.iter().enumerate() {
        if matches_q(&format!("{badge} {lbl} {hint}")) {
            let fn_ptr = *f;
            push(
                format!("cmd/act/{i}"),
                badge,
                (*lbl).to_string(),
                (*hint).to_string(),
                Box::new(fn_ptr),
            );
        }
    }

    if s.looper_available() {
        let (badge, lbl, hint) = (tr("app.tool"), tr("app.toggleLooperStrip"), tr("app.multiLayerLooper"));

        if matches_q(&format!("{badge} {lbl} {hint}")) {
            push(
                "cmd/act/looper".to_string(),
                badge,
                lbl.to_string(),
                hint.to_string(),
                Box::new(|s| s.toggle_looper_strip()),
            );
        }
    }

    if s.client.ext.is_jam_experience_enabled() {
        let (badge, lbl, hint) = (tr("app.page"), tr("app.goToJamScaleGuide"), tr("app.practice"));

        if matches_q(&format!("{badge} {lbl} {hint}")) {
            push(
                "cmd/act/jam".to_string(),
                badge,
                lbl.to_string(),
                hint.to_string(),
                Box::new(|s| s.page = Page::Jam),
            );
        }
    }

    for p in &s.client.preset_list {
        let hay = format!("{} {} {} {}", tr("common.preset"), p.name, p.category, p.tags.join(" "));

        if matches_q(&hay) {
            let pid = p.id.clone();
            push(
                format!("cmd/pre/{}", p.id),
                tr_upper("common.preset"),
                p.name.clone(),
                p.category.clone(),
                Box::new(move |s| {
                    s.request_preset_action(crate::app_state::PendingPresetAction::LoadPreset(pid.clone()));
                }),
            );
        }
    }

    for eff in &s.client.catalog {
        if eff.catalog_hidden || crate::model::is_mixer_type(&eff.effect_type) {
            continue;
        }

        let hay = tr_args("app.addFxEffect", &[("name", &eff.name), ("category", &eff.category)]);

        if matches_q(&hay) {
            let et = eff.effect_type.clone();
            push(
                format!("cmd/fx/{}", eff.effect_type),
                tr("app.addFx"),
                eff.name.clone(),
                eff.category.clone(),
                Box::new(move |s| {
                    s.page = Page::Chain;
                    s.proto.add_node_end(&mut s.client, &et);
                    s.proto.record_fx_recent(&mut s.client, &et);
                }),
            );
        }
    }

    for th in THEMES {
        let hay = format!("{} {} {}", tr("common.theme"), th.label, th.id);

        if matches_q(&hay) {
            let tid = th.id;
            push(
                format!("cmd/th/{tid}"),
                tr_upper("common.theme"),
                tr_args("app.switchTheme", &[("label", &th.label)]),
                if s.client.theme == tid {
                    tr("common.active").to_string()
                } else {
                    String::new()
                },
                Box::new(move |s| s.proto.set_theme(&mut s.client, tid)),
            );
        }
    }

    out
}

/// The highlighted row of `count`: the one Up and Down picked, while the query is still the one
/// they picked it in (typing starts again from the top), and never past the last row.
fn command_palette_selection(s: &AppState, count: usize) -> usize {
    if count == 0 || s.command_palette_query.text != s.command_palette_selected_query {
        return 0;
    }

    s.command_palette_selected.min(count - 1)
}

/// Moves the highlight `step` rows, staying on the list, and scrolls the row into view.
pub fn move_command_palette_selection(s: &mut AppState, step: isize, tx: &mut Tx) {
    let entries = collect_command_palette_entries(s);

    if entries.is_empty() {
        return;
    }

    let cur = command_palette_selection(s, entries.len()) as isize;
    let next = (cur + step).clamp(0, entries.len() as isize - 1) as usize;
    s.command_palette_selected = next;
    s.command_palette_selected_query = s.command_palette_query.text.clone();
    tx.scroll_into_view(entries[next].key.clone());
}

pub fn execute_selected_command_palette_item(s: &mut AppState) {
    let entries = collect_command_palette_entries(s);

    if entries.is_empty() {
        return;
    }

    let idx = command_palette_selection(s, entries.len());
    s.command_palette_open = false;
    s.command_palette_selected = 0;
    (entries[idx].cb)(s);
}

/// Instant fuzzy-search Quick Command Palette (`Ctrl+K`) across Presets, Effects, Tools, Pages & Themes.
fn build_command_palette_overlay(s: &AppState, theme: &Theme) -> El {
    let entries = collect_command_palette_entries(s);
    let count = entries.len();
    let sel = command_palette_selection(s, count);
    let mut list = col().w_full().gap(3.0);

    for (idx, entry) in entries.into_iter().enumerate() {
        let is_sel = idx == sel;
        let cb = entry.cb;
        list = list.child(
            row()
                .key(entry.key)
                .role("option")
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(10.0)
                .center_y()
                .radius(6.0)
                .fill(if is_sel {
                    set_alpha(theme.accent(), 0.22)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(set_alpha(theme.accent(), 0.16))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.command_palette_open = false;
                    s.command_palette_selected = 0;
                    cb(s);
                })
                .child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.18))
                        .child(text(entry.badge).font(theme.ui_font(11.0, 700.0)).color(theme.accent())),
                )
                .child(
                    text(entry.label)
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(entry.hint)
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_muted()),
                ),
        );
    }

    let card_w = s.fit_w(540.0);
    // High up, and higher where that would leave the list too little.
    let top = if s.is_phone() { s.top_edge() + 8.0 } else { 76.0 };
    let card = col()
        .w(card_w)
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.border_medium())
        .shadow(12.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .h(36.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(icon_el(&s.assets, "ui-search", 14.0, theme.accent()))
                .child(
                    text_input(&s.command_palette_query, theme.ui_font(13.0, 500.0))
                        .single_line()
                        .label(tr("app.jumpToPresetAddEffect"))
                        .help(tr("app.jumpToPresetAddEffect"))
                        .placeholder(tr("app.jumpToPresetAddEffect"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.command_palette_query),
                )
                .child(
                    text("Esc")
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.modal_text_muted()),
                ),
        )
        .child(
            col()
                .w_full()
                .max_h((s.bottom_edge() - top - 74.0 - 16.0).clamp(120.0, 360.0))
                .pr(SCROLL_BAR_W)
                .key("cmd/list")
                .scroll_with_bar(theme)
                .child(if count == 0 {
                    el().w_full().py(24.0).center().child(
                        text(tr("app.noMatchingCommandsPresetsOr"))
                            .font(theme.ui_font(12.0, 400.0))
                            .color(theme.modal_text_muted()),
                    )
                } else {
                    list
                }),
        );

    col()
        .key("cmd-palette-backdrop")
        .absolute(0.0, 0.0)
        .size(s.viewport[0], s.viewport[1])
        .fill(argb(0x66000000))
        .items_center()
        .pt(top)
        .pr(s.viewport[0] - s.right_edge())
        .pl(s.left_edge())
        .on_press(|s: &mut AppState| s.command_palette_open = false)
        .child(card)
}

#[cfg(test)]
mod tests {
    use super::{MIN_RAIL_ITEM_H, rail_item_height};

    #[test]
    fn the_rail_keeps_settings_on_a_phone_held_sideways() {
        // Android at 360 tall less its status bar, then an iPhone less its home indicator, each
        // with every view and tool there is.
        for height in [336.0, 354.0] {
            let h = rail_item_height(height, 42.0, 6, 2, 32.0, 4.0, 2.0);
            let used = 8.0 + 6.0 * h + 2.0 * 32.0 + 8.0 * 2.0;
            assert!(h > MIN_RAIL_ITEM_H && used <= height, "{height}: {h}");
        }

        // Nothing closes up where there is room.
        assert_eq!(rail_item_height(500.0, 48.0, 6, 1, 38.0, 8.0, 6.0), 48.0);
    }
}
