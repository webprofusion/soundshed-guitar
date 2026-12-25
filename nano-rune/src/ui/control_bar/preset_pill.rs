use super::*;
use crate::ui::scroll_bar::ScrollBar;

/// Where the pill says what kind of preset it is, and that it has unsaved changes.
#[derive(Clone, Copy, PartialEq)]
pub enum KindAt {
    Under,
    Beside,
    Nowhere,
}

/// Skinned preset selector pill (using `presetDisplay` DisplaySkin — e.g., LCD screen in Studio 2003, warm amber glow in Studio 1973, sleek dark pill in Dark).
pub fn build_preset_pill(s: &AppState, theme: &Theme, h: f32, kind: KindAt) -> El {
    let title = s.client.preset_title();
    let pid = s.client.active_preset_id.clone();
    let fav = s.client.favorite_preset_ids.contains(&pid);
    let source = s
        .client
        .find_preset_summary(&pid)
        .map(|p| p.source.as_str())
        .unwrap_or("factory");
    let badge_base = if s.client.active_preset_created {
        tr("common.new")
    } else {
        match source {
            "factory" => tr("common.factory"),
            "user" => tr("common.user"),
            "archive" => tr("common.archive"),
            "imported" => tr("common.imported2"),
            _ => "",
        }
    };
    let badge_text = if s.client.active_preset_dirty {
        if badge_base.is_empty() {
            tr("app.unsaved").to_string()
        } else {
            tr_args("app.unsaved2", &[("badge", &badge_base)])
        }
    } else {
        badge_base.to_string()
    };

    let disp = &theme.skin.preset_display;
    let text_col = if disp.face.drawn && visible(disp.text.colour) {
        argb(disp.text.colour)
    } else {
        theme.text()
    };

    let mut pill = row()
        .key("preset/pill")
        .h(h)
        .pl(4.0)
        .pr(8.0)
        .py(2.0)
        .gap(0.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.toggle_preset_chooser();
        });

    // Dragged onto a setlist pad or a folder, as the web UI's preset label.
    if !pid.is_empty() {
        let drag = crate::app_state::PresetDrag {
            preset_id: pid.clone(),
            name: title.to_string(),
        };
        pill = pill
            .drag_payload(drag.clone())
            .drag_preview_label(drag.name.clone())
            .on_payload_drag_start(move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(drag.clone()))
            .on_payload_drag_end(|s: &mut AppState, _o, _tx| s.dragging_preset = None);
    }

    if disp.face.drawn {
        let r = disp.face.box_.radius.min(h * 0.5);
        pill = apply_control_box(pill, &disp.face.box_, Some(r));

        for layer in backdrop_layers(&theme.skin.backdrops.preset_display, r, |rel| s.assets.image(rel)) {
            pill = pill.child(layer);
        }
    } else {
        pill = pill
            .radius(theme.corner(10.0))
            .fill(theme.input())
            .border(
                1.0,
                if s.client.active_preset_dirty {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    set_alpha(theme.text(), 0.06)
                },
            )
            .hover_border(set_alpha(theme.text(), 0.14));
    }

    // The studio themes write everything on this display in its own ink.
    let is_green_lcd = matches!(theme.id(), "studio" | "studio-2003");
    let pid_for_fav = pid.clone();
    let heart = el()
        .key("preset/fav")
        .role("button")
        .focusable(true)
        .label(tr("presets.toggleFavorite"))
        .help(tr("presets.toggleFavorite"))
        .size(if h > 40.0 { 40.0 } else { 32.0 }, (h - 4.0).max(20.0))
        .center()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.proto.set_preset_favorite(&mut s.client, &pid_for_fav, !fav);
        })
        .child(icon_el(
            &s.assets,
            if fav { "ui-heart-filled" } else { "ui-heart" },
            if h > 40.0 { 18.0 } else { 15.0 },
            if fav && is_green_lcd {
                text_col
            } else if fav {
                theme.preset_favorite()
            } else {
                set_alpha(text_col, 0.7)
            },
        ));

    let under = kind == KindAt::Under && !badge_text.is_empty();
    let name_size = if h > 40.0 { 15.0 } else { 12.0 };
    let name_font = if disp.face.drawn {
        let mut st = theme.control_text_style(&disp.text);
        st.size = name_size;
        st
    } else {
        theme.ui_font(name_size, 700.0).tracking(0.03 * name_size)
    };
    let name_el = text(title).font(name_font).color(text_col).truncate();
    let kind_ink = if s.client.active_preset_dirty && !is_green_lcd {
        theme.accent()
    } else {
        set_alpha(text_col, 0.72)
    };
    let names = col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .px(if h > 40.0 { 8.0 } else { 10.0 })
        .gap(1.0)
        .justify_center()
        .child(name_el)
        .children(under.then(|| {
            text(&badge_text)
                .font(theme.ui_font(11.0, 600.0))
                .color(kind_ink)
                .truncate()
        }));

    pill = pill.child(heart).child(names);

    if kind == KindAt::Beside && !badge_text.is_empty() {
        let badge_r = if disp.face.drawn {
            disp.face.box_.radius.min(3.0)
        } else {
            4.0
        };
        let (badge_fill, badge_fg) = if is_green_lcd && s.client.active_preset_dirty {
            (argb(0xD9102016), argb(0xFFE8FFF0))
        } else if disp.face.drawn {
            (
                set_alpha(text_col, 0.10),
                if s.client.active_preset_dirty {
                    theme.accent()
                } else {
                    set_alpha(text_col, 0.72)
                },
            )
        } else {
            (
                set_alpha(theme.text(), 0.06),
                if s.client.active_preset_dirty {
                    theme.accent()
                } else {
                    set_alpha(theme.text(), 0.62)
                },
            )
        };
        pill = pill.child(
            el().px(7.0)
                .py(2.0)
                .radius(badge_r)
                .fill(badge_fill)
                .child(text(&badge_text).font(theme.ui_font(11.0, 600.0)).color(badge_fg)),
        );
    }

    pill.help(tr("app.openPresetLibrary")).help_keys(["Ctrl", "O"])
}

/// The peak readout over a control-bar meter (`-∞ dB` in silence).
/// Fixed-width box so live telemetry changes never shift the control bar layout.
pub(super) fn meter_readout(
    key: &str,
    theme: &Theme,
    s: &AppState,
    pick: fn(&TelemetryState) -> LevelReading,
    width: f32,
) -> El {
    let label = s.live_levels.text(key, &s.client.telemetry, move |t| {
        let r = pick(t);
        let peak_db = if r.peak_hold_at.is_some() {
            r.peak_hold_db
        } else {
            r.peak_db
        };

        if !peak_db.is_finite() || peak_db <= -60.0 {
            "-∞ dB".to_string()
        } else {
            let rounded = peak_db.round() as i32;

            if rounded > 0 {
                format!("+{rounded} dB")
            } else {
                format!("{rounded} dB")
            }
        }
    });
    text(&*label.get())
        .key(key)
        .w(width)
        .h(10.0)
        .align(Align::Center)
        .font(theme.ui_font(9.0, 500.0))
        .color(if theme.id() == "studio-1973" {
            theme.text()
        } else {
            theme.text_muted()
        })
        .live_text(&label)
}

/// The one-line bar's Controls sheet: the full bar's input and output groups, hanging under the bar.
/// Each group stays on its own line, the two side by side where they fit.
pub fn build_controls_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let meter_col_w = meter_column_width(theme);
    let cell_gap = if s.is_wide() { 20.0 } else { 10.0 };
    let groups = row()
        .flex_wrap()
        .justify_around()
        .items_start()
        .gap(if s.is_wide() { 40.0 } else { 16.0 })
        .child(build_input_group(s, theme, meter_col_w, cell_gap))
        .child(build_output_group(s, theme, meter_col_w, cell_gap));
    let card = dressed(
        theme,
        &s.assets,
        theme.tertiary(),
        &theme.skin.backdrops.control_bar,
        theme.corner(10.0),
        // The bar's own background stays put behind groups that are taller than the window.
        col()
            .w_full()
            // Under the bar, on whichever one or two lines it is.
            .max_h((s.viewport[1] - 90.0).max(120.0))
            .key("controls-sheet/scroll")
            .scroll_with_bar(theme)
            .child(groups.w_full().px(if s.is_wide() { 18.0 } else { 10.0 }).py(12.0)),
    )
    .key("controls-sheet/card")
    .role("group")
    .label(tr("app.globalControls"))
    .border(1.0, theme.modal_border())
    .shadow(10.0, 28.0, argb(0x88000000))
    .on_press(|_: &mut AppState| {});
    // Groups go one above the other only in a sheet of a set width.
    let card = if s.is_wide() && s.viewport[0] > 980.0 {
        card
    } else {
        card.w((s.compact_strip_width() - 16.0).min(700.0))
    }
    .anchored(COMPACT_BAR_KEY, Side::Bottom, Align::End, 4.0);

    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .child(
            el().key("controls-sheet/backdrop")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| s.controls_sheet_open = false),
        )
        .child(card)
}
