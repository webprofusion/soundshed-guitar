use super::*;
use crate::ui::scroll_bar::ScrollBar;

/// Input Levelling & Global Pickup Match flyout (`inputCalibration.ts`).
pub fn build_input_levelling_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let il = &s.client.ext.input_levelling;
    let mut rows = col().w_full().gap(4.0);
    let none_active = il.active_id.is_empty();
    rows =
        rows.child(
            row()
                .key("il/none")
                .w_full()
                .px(10.0)
                .py(7.0)
                .center_y()
                .radius(6.0)
                .fill(if none_active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if none_active {
                        set_alpha(theme.accent(), 0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    s.client.ext.input_levelling.active_id.clear();
                    s.proto.select_input_levelling_profile("");
                    s.input_levelling_flyout_open = false;
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text(tr("settings.noLevelling")).font(theme.ui_font(12.0, 600.0)).color(
                            if none_active {
                                theme.accent()
                            } else {
                                theme.modal_text()
                            },
                        ))
                        .child(
                            text(tr("settings.useRawInputWithoutA"))
                                .font(theme.ui_font(9.5, 400.0))
                                .color(theme.modal_text_muted())
                                .w_full()
                                .wrap(),
                        ),
                )
                .child(
                    text(if none_active {
                        tr("settings.active")
                    } else {
                        tr("common.offCaps")
                    })
                    .font(theme.ui_font(10.0, 700.0))
                    .color(if none_active {
                        theme.accent()
                    } else {
                        theme.modal_text_muted()
                    }),
                ),
        );

    for prof in &il.profiles {
        let active = il.active_id == prof.id;
        let pid1 = prof.id.clone();
        let pid2 = prof.id.clone();
        let pname = prof.name.clone();
        let sub_parts: Vec<String> = [
            if !prof.description.is_empty() {
                Some(prof.description.clone())
            } else {
                None
            },
            prof.peak_dbfs
                .map(|pk| tr_args("app.peakDbfs", &[("value", &format!("{:.1}", pk))])),
        ]
        .into_iter()
        .flatten()
        .collect();
        let subtitle = sub_parts.join(" · ");
        rows = rows.child(
            row()
                .key(format!("il/p/{}", prof.id))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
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
                        set_alpha(theme.accent(), 0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.input_levelling.active_id = pid1.clone();
                    s.proto.select_input_levelling_profile(&pid1);
                    s.input_levelling_flyout_open = false;
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(prof.name.as_str())
                                .font(theme.ui_font(12.0, 600.0))
                                .color(theme.modal_text())
                                .truncate(),
                        )
                        .child(if !subtitle.is_empty() {
                            text(subtitle)
                                .font(theme.ui_font(9.5, 400.0))
                                .color(theme.modal_text_muted())
                                .truncate()
                        } else {
                            el()
                        }),
                )
                .child(
                    text(if active {
                        tr("settings.active").to_string()
                    } else {
                        fmt_signed_db(prof.trim_db)
                    })
                    .font(theme.ui_font(10.5, 700.0))
                    .color(theme.accent()),
                )
                .child(skinned_button(
                    &format!("il/del/{}", prof.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-trash"),
                    None,
                    Some(22.0),
                    22.0,
                    11.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("settings.deleteInputLevellingProfile2"),
                            tr_args("settings.deleteInputLevellingProfile", &[("name", &pname)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteInputLevellingProfile(pid2.clone()),
                        );
                    },
                )),
        );
    }

    let pickup_enabled = s.client.ext.feature_enabled("pickupMatch");
    let show_pickup_tab = s.input_levelling_tab == crate::app_state::InputLevellingTab::PickupMatch;
    let gc = &s.client.global_chain;

    let active_prof_name = il
        .profiles
        .iter()
        .find(|p| p.id == il.active_id)
        .map(|p| p.name.as_str());
    let header_subtitle = if il.training_active {
        tr("settings.trainingBypassActive").to_string()
    } else if let Some(name) = active_prof_name {
        tr_args("settings.active2", &[("name", &name)])
    } else {
        tr("settings.noActiveLevelling").to_string()
    };

    let mut card = col()
        .key("il/card")
        .w(s.fit_w(340.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr_upper("settings.inputLevelling"))
                        .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(
                    text(header_subtitle)
                        .font(theme.ui_font(10.5, 600.0))
                        .color(if il.training_active {
                            theme.warning()
                        } else if active_prof_name.is_some() {
                            theme.accent()
                        } else {
                            theme.modal_text_muted()
                        })
                        .truncate(),
                ),
        );

    if pickup_enabled {
        card = card.child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "il/tab/lvl",
                    theme,
                    &s.assets,
                    if !show_pickup_tab {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.levelling")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.input_levelling_tab = crate::app_state::InputLevellingTab::Levelling;
                    },
                ))
                .child(skinned_button(
                    "il/tab/pm",
                    theme,
                    &s.assets,
                    if show_pickup_tab {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.pickupMatch")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.input_levelling_tab = crate::app_state::InputLevellingTab::PickupMatch;
                    },
                )),
        );
    }

    if show_pickup_tab && !pickup_enabled {
        card = card.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    text(tr("pickup.pickupMatchIsNotAvailable"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary())
                        .wrap(),
                )
                .child(skinned_button(
                    "il/pm/open-features",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("settings.features")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.input_levelling_flyout_open = false;
                        s.page = crate::model::Page::Settings;
                        s.settings_tab = crate::app_state::SettingsTab::Ui;
                        s.settings_ui_subtab = crate::app_state::UiSubTab::Features;
                    },
                )),
        );
    } else if show_pickup_tab {
        card = pickup_match_tab::append_pickup_match_tab(s, theme, gc, card);
    } else {
        if il.training_active {
            card = card.child(
                row()
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(set_alpha(theme.warning(), 0.16))
                    .border(1.0, set_alpha(theme.warning(), 0.45))
                    .child(
                        text(tr("settings.trainingBypassActive"))
                            .font(theme.ui_font(10.0, 700.0))
                            .color(theme.warning()),
                    ),
            );
        }

        card = card
            .child(rows)
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(
                row()
                    .key("il/train")
                    .role("menuitem")
                    .focusable(true)
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.accent_tint())
                    .border(1.0, set_alpha(theme.accent(), 0.45))
                    .hover_fill(set_alpha(theme.accent(), 0.22))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| {
                        s.input_levelling_flyout_open = false;
                        s.input_levelling_name = crate::text_field::TextEdit::new("");
                        s.input_levelling_desc = crate::text_field::TextEdit::new("");
                        s.input_levelling_modal_open = true;
                        s.proto.send("startInputLevellingTraining", json!({}));
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(tr("settings.trainInputLevel"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.modal_text()),
                            )
                            .child(
                                text(tr("settings.openTheTrainingDialogAnd"))
                                    .font(theme.ui_font(9.5, 400.0))
                                    .color(theme.modal_text_muted())
                                    .w_full()
                                    .wrap(),
                            ),
                    )
                    .child(
                        text(tr("settings.train"))
                            .font(theme.ui_font(10.0, 700.0))
                            .color(theme.accent()),
                    ),
            );
    }

    let (ax, ay) = anchored_popover_pos(s, "anchor/in-levelling", 340.0, 320.0, false, 16.0, 152.0);
    el().key("il/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.input_levelling_flyout_open = false)
        .child(card.absolute(ax, ay))
}
