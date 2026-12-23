use super::ts_dialog::{dialog, field, footer_button, input_box, picture_row, status_line};
use super::*;

/// The longest name and bio the service takes.
const NAME_CHARS: usize = 80;
const BIO_CHARS: usize = 600;

pub fn open_publish_modal(s: &mut AppState) {
    // Block republishing presets installed from Community Tone Sharing (matches WebView).
    if s.client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| !p.tone_sharing_item_id.is_empty() || !p.tone_sharing_pack_id.is_empty())
    {
        s.client.set_toast(tr("presets.saveAsBeforePublishingThis"));
        return;
    }

    if !s.is_signed_in_to_sharing() {
        s.open_sharing_account();
        return;
    }

    if let Some(p) = &s.client.active_preset {
        s.ts_publish_title = crate::text_field::TextEdit::new(&p.name);
        s.ts_publish_desc = crate::text_field::TextEdit::new(&p.description);
        s.ts_publish_selected_tags = p.tags.clone();
    } else {
        s.ts_publish_title = crate::text_field::TextEdit::new(s.client.preset_title());
        s.ts_publish_desc = crate::text_field::TextEdit::new("");
        s.ts_publish_selected_tags.clear();
    }

    s.ts_publish_pack_id.clear();
    s.ts_publish_modal_open = true;
    s.check_sharing_publish();
}

fn send_code(s: &mut AppState) {
    let email = s.ts_auth_email.text.trim().to_string();

    if s.client.ext.community_auth_busy {
        return;
    }

    if email.is_empty() {
        s.client.ext.community_auth_error = tr("toneSharing.enterAnEmailAddress").to_string();
        return;
    }

    s.proto.ts_auth_start(&mut s.client, &email);
}

fn sign_in(s: &mut AppState) {
    let email = s.ts_auth_email.text.trim().to_string();
    let code = s.ts_auth_code.text.trim().to_string();

    if s.client.ext.community_auth_busy {
        return;
    }

    if email.is_empty() || code.is_empty() {
        s.client.ext.community_auth_error = tr("toneSharing.enterEmailAndCode").to_string();
        return;
    }

    s.proto.ts_auth_verify(&mut s.client, &email, &code);
}

fn sign_in_status(s: &AppState) -> &str {
    let ext = &s.client.ext;
    let code_sent = ext.community_auth_step == "code";

    if !ext.community_auth_error.is_empty() {
        &ext.community_auth_error
    } else if ext.community_auth_busy {
        // The code is asked for before there is one to sign in with.
        tr(if code_sent && !s.ts_auth_code.text.trim().is_empty() {
            "common.signingIn"
        } else {
            "common.sendingCode"
        })
    } else if code_sent {
        tr("toneSharing.codeSentCheckYourEmail")
    } else {
        tr("common.signedOut")
    }
}

/// The Account dialog: signing in with a code sent by email, then the profile others see.
pub fn build_ts_auth_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_auth_modal_open {
        return el();
    }

    let close = |s: &mut AppState| s.ts_auth_modal_open = false;
    let title = tr("common.account");

    match &s.client.ext.community_user {
        Some(user) => {
            let ui = &s.sharing.account;
            let signed_in = tr_args("common.signedInAs", &[("email", &user.email)]);
            let name = text_input(&s.ts_profile_name, theme.ui_font(12.0, 400.0))
                .label(tr("common.creatorName"))
                .placeholder(tr("app.howYourNameAppearsOn"), theme.modal_text_muted())
                .color(theme.modal_text())
                .on_edit(|s: &mut AppState| &mut s.ts_profile_name);
            let bio = text_input(&s.ts_profile_bio, theme.ui_font(12.0, 400.0))
                .label(tr("common.bio"))
                .placeholder(tr("app.shortStyleOrGearBio"), theme.modal_text_muted())
                .color(theme.modal_text())
                .on_edit(|s: &mut AppState| &mut s.ts_profile_bio);
            let body = col()
                .child(status_line(theme, &signed_in, false))
                .child(field(theme, tr("common.creatorName"), input_box(theme, 1, name)))
                .child(field(theme, tr("common.bio"), input_box(theme, 3, bio)))
                .child(field(
                    theme,
                    tr("app.avatarImage"),
                    picture_row(
                        s,
                        theme,
                        "tsprof/avatar",
                        ui.avatar.as_ref(),
                        &user.avatar_url,
                        PictureFor::Avatar,
                        ui.busy,
                    ),
                ))
                .child(status_line(theme, &ui.status, ui.busy));
            let too_long = s.ts_profile_name.text.trim().chars().count() > NAME_CHARS
                || s.ts_profile_bio.text.trim().chars().count() > BIO_CHARS;
            let footer = vec![
                footer_button(
                    s,
                    theme,
                    "tsprof/signout",
                    ButtonLook::Edged,
                    tr("common.signOut"),
                    ui.busy,
                    |s| {
                        s.ts_auth_modal_open = false;
                        s.proto.ts_auth_logout(&mut s.client);
                    },
                ),
                footer_button(
                    s,
                    theme,
                    "tsprof/save",
                    ButtonLook::Primary,
                    tr("common.saveProfile"),
                    ui.busy || too_long,
                    |s| s.save_sharing_profile(),
                ),
            ];
            dialog(s, theme, "tsprof", title, 420.0, close, body, footer)
        }
        None => {
            let busy = s.client.ext.community_auth_busy;
            let code_sent = s.client.ext.community_auth_step == "code";
            let email = text_input(&s.ts_auth_email, theme.ui_font(12.0, 400.0))
                .label(tr("common.email"))
                .placeholder(tr("app.youExampleCom"), theme.modal_text_muted())
                .color(theme.modal_text())
                .autofocus()
                .on_edit(|s: &mut AppState| &mut s.ts_auth_email)
                .on_submit(|s: &mut AppState, _tx| send_code(s));
            let code = text_input(&s.ts_auth_code, theme.ui_font(12.0, 400.0))
                .label(tr("app.oneTimeCode"))
                .placeholder(tr("app.enterCodeFromEmail"), theme.modal_text_muted())
                .color(theme.modal_text())
                .on_edit(|s: &mut AppState| &mut s.ts_auth_code)
                .on_submit(|s: &mut AppState, _tx| sign_in(s));
            let body = col()
                .child(status_line(theme, sign_in_status(s), false))
                .child(field(theme, tr("common.email"), input_box(theme, 1, email)))
                .child(field(theme, tr("app.oneTimeCode"), input_box(theme, 1, code)));
            let mut footer = vec![footer_button(
                s,
                theme,
                if code_sent { "tsa/resend" } else { "tsa/send" },
                if code_sent {
                    ButtonLook::Edged
                } else {
                    ButtonLook::Primary
                },
                tr(if code_sent {
                    "common.reSendCode"
                } else {
                    "common.sendCode"
                }),
                busy,
                send_code,
            )];

            if code_sent {
                footer.push(footer_button(
                    s,
                    theme,
                    "tsa/verify",
                    ButtonLook::Primary,
                    tr("common.signIn"),
                    busy,
                    sign_in,
                ));
            }

            dialog(s, theme, "tsa", title, 420.0, close, body, footer)
        }
    }
}
