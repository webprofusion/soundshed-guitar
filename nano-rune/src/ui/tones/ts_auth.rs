use super::*;

pub fn open_publish_modal(s: &mut AppState) {
    // Block republishing presets installed from Community Tone Sharing (matches WebView).
    if s.client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| !p.tone_sharing_item_id.is_empty() || !p.tone_sharing_pack_id.is_empty())
    {
        s.client.set_toast(tr("presets.saveAsBeforePublishingThis"));
        return;
    }

    let signed_in = s.client.ext.community_user.is_some()
        || !s
            .client
            .ext
            .setting_str(app_config::TONE_SHARING_SESSION_ID, "")
            .is_empty();

    if !signed_in {
        s.ts_auth_modal_open = true;
        s.client.ext.community_auth_step = "email".to_string();
        s.client.ext.community_auth_error.clear();
        return;
    }

    if let Some(p) = &s.client.active_preset {
        s.ts_publish_title = crate::text_field::TextEdit::new(&p.name);
        s.ts_publish_desc = crate::text_field::TextEdit::new(&p.description);
        s.ts_publish_tags = crate::text_field::TextEdit::new(p.tags.join(", "));
        s.ts_publish_selected_tags = p.tags.clone();
    } else {
        s.ts_publish_title = crate::text_field::TextEdit::new(s.client.preset_title());
        s.ts_publish_desc = crate::text_field::TextEdit::new("");
        s.ts_publish_tags = crate::text_field::TextEdit::new("");
        s.ts_publish_selected_tags.clear();
    }

    s.client.ext.community_publish = crate::model_ext::ToneSharingPublishState::default();
    s.ts_publish_pack_id.clear();
    s.proto.tone_sharing_action(json!({ "action": "getConsent" }));
    s.proto.ts_fetch_my_packs(&s.client);
    s.ts_publish_modal_open = true;
}

/// Tone Sharing Email/Code Sign-In Modal.
pub fn build_ts_auth_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_auth_modal_open {
        return el();
    }

    let step = s.client.ext.community_auth_step.as_str();
    let busy = s.client.ext.community_auth_busy;
    let err = s.client.ext.community_auth_error.as_str();

    let body = if step == "code" {
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(tr_args(
                    "tones.enterThe6DigitVerification",
                    &[("tsAuthEmail", &s.ts_auth_email.text.trim())],
                ))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary()),
            )
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.ts_auth_code, theme.ui_font(13.0, 600.0))
                            .single_line()
                            .label(tr("tones.verificationCode"))
                            .placeholder("123456", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.ts_auth_code)
                            .on_submit(|s: &mut AppState, _tx| {
                                if s.client.ext.community_auth_busy || s.ts_auth_code.text.trim().is_empty() {
                                    return;
                                }

                                let email = s.ts_auth_email.text.clone();
                                let code = s.ts_auth_code.text.clone();
                                s.proto.ts_auth_verify(&mut s.client, &email, &code);
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(skinned_button(
                        "tsa/back",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.back")),
                        None,
                        28.0,
                        11.0,
                        busy,
                        |s| {
                            s.client.ext.community_auth_step = "email".to_string();
                        },
                    ))
                    .child(skinned_button(
                        "tsa/resend",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.reSendCode")),
                        None,
                        28.0,
                        11.0,
                        busy,
                        |s| {
                            let email = s.ts_auth_email.text.clone();
                            s.proto.ts_auth_start(&mut s.client, &email);
                        },
                    ))
                    .child(skinned_button(
                        "tsa/verify",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(if busy {
                            tr("tones.verifying")
                        } else {
                            tr("tones.verifySignIn")
                        }),
                        None,
                        28.0,
                        11.0,
                        busy || s.ts_auth_code.text.trim().is_empty(),
                        |s| {
                            let email = s.ts_auth_email.text.clone();
                            let code = s.ts_auth_code.text.clone();
                            s.proto.ts_auth_verify(&mut s.client, &email, &code);
                        },
                    )),
            )
    } else if step == "done" {
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(tr_args(
                    "common.signedInAs",
                    &[("email", &s.client.ext.community_account_name)],
                ))
                .font(theme.ui_font(12.5, 600.0))
                .color(theme.success()),
            )
            .child(row().w_full().justify_end().child(skinned_button(
                "tsa/done",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.done")),
                None,
                28.0,
                11.0,
                false,
                |s| {
                    s.ts_auth_modal_open = false;
                },
            )))
    } else {
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(tr("tones.signInWithYourEmail"))
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.modal_text_secondary())
                    .w_full()
                    .wrap(),
            )
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.ts_auth_email, theme.ui_font(12.0, 400.0))
                            .single_line()
                            .label(tr("tones.emailAddress"))
                            .placeholder("you@example.com", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.ts_auth_email)
                            .on_submit(|s: &mut AppState, _tx| {
                                let email = s.ts_auth_email.text.trim().to_string();

                                if s.client.ext.community_auth_busy || !email.contains('@') {
                                    return;
                                }

                                s.proto.ts_auth_start(&mut s.client, &email);
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(skinned_button(
                        "tsa/cancel",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.cancel")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.ts_auth_modal_open = false;
                        },
                    ))
                    .child(skinned_button(
                        "tsa/send",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(if busy {
                            tr("tones.sending")
                        } else {
                            tr("tones.sendSignInCode")
                        }),
                        None,
                        28.0,
                        11.0,
                        busy || !s.ts_auth_email.text.contains('@'),
                        |s| {
                            let email = s.ts_auth_email.text.clone();
                            s.proto.ts_auth_start(&mut s.client, &email);
                        },
                    )),
            )
    };

    let card = col()
        .key("ts-auth/card")
        .w(s.fit_w(420.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("tones.signInToToneSharing"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    skinned_button(
                        "tsa/x",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        12.0,
                        false,
                        |s| {
                            s.ts_auth_modal_open = false;
                        },
                    )
                    .help(tr("common.close")),
                ),
        )
        .child(if !err.is_empty() {
            text(err).font(theme.ui_font(11.0, 600.0)).color(theme.error())
        } else {
            el()
        })
        .child(body);

    el().key("ts-auth/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_auth_modal_open = false)
        .child(card)
}
