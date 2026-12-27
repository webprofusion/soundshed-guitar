use super::ts_dialog::{dialog, field, footer_button, input_box, picture_row, status_line};
use super::*;
use crate::ui::dialog::take_focus;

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
        s.sharing.account.for_publish = true;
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
    s.form_filled(OpenForm::Publish);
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

    s.pending_focus_key = Some("tsa/code".to_string());
    s.proto.ts_auth_start(&mut s.client, &email);
}

fn use_another_email(s: &mut AppState) {
    s.client.ext.community_auth_step = "email".to_string();
    s.client.ext.community_auth_error.clear();
    s.ts_auth_code = crate::text_field::TextEdit::new("");
    s.pending_focus_key = Some("tsa/email".to_string());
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

/// Signing in, an email address and then the code sent to it, or the profile others see.
pub fn build_ts_auth_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_auth_modal_open {
        return el();
    }

    let close = |s: &mut AppState| s.close_form(OpenForm::Account);

    match &s.client.ext.community_user {
        Some(user) => {
            let ui = &s.sharing.account;
            let signed_in = tr_args("common.signedInAs", &[("email", &user.email)]);
            let name = text_input(&s.ts_profile_name, theme.ui_font(12.0, 400.0))
                .label(tr("common.creatorName"))
                .help(tr("common.creatorName"))
                .placeholder(tr("app.howYourNameAppearsOn"), theme.modal_text_muted())
                .color(theme.modal_text())
                .on_edit(|s: &mut AppState| &mut s.ts_profile_name);
            let bio = text_input(&s.ts_profile_bio, theme.ui_font(12.0, 400.0))
                .label(tr("common.bio"))
                .help(tr("common.bio"))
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
                    ui.busy || too_long || s.ts_profile_name.text.trim().is_empty(),
                    |s| s.save_sharing_profile(),
                ),
            ];
            dialog(s, theme, "tsprof", tr("common.account"), 420.0, close, body, footer)
        }
        None => {
            let busy = s.client.ext.community_auth_busy;
            let code_sent = s.client.ext.community_auth_step == "code";
            let error = s.client.ext.community_auth_error.as_str();
            let says = |words: &str| {
                text(words)
                    .font(theme.ui_font(12.0, 400.0))
                    .color(theme.modal_text())
                    .w_full()
                    .wrap()
            };
            let problem = text(error)
                .font(theme.ui_font(11.5, 500.0))
                .color(theme.error())
                .w_full()
                .wrap();
            let (body, mut footer, go_key, go_label): (El, Vec<El>, _, _) = if code_sent {
                let code = text_input(&s.ts_auth_code, theme.ui_font(12.0, 400.0))
                    .key("tsa/code")
                    .label(tr("app.oneTimeCode"))
                    .help(tr("app.oneTimeCode"))
                    .placeholder(tr("app.enterCodeFromEmail"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .autofocus()
                    .on_layout_tx(|s: &mut AppState, _, tx| take_focus(s, tx, "tsa/code"))
                    .on_edit(|s: &mut AppState| &mut s.ts_auth_code)
                    .on_submit(|s: &mut AppState, _tx| sign_in(s));
                let sent_to = tr_args("toneSharing.weSentACodeTo", &[("email", &s.ts_auth_email.text.trim())]);
                (
                    col()
                        .child(says(&sent_to))
                        .child(field(theme, tr("app.oneTimeCode"), input_box(theme, 1, code))),
                    vec![footer_button(
                        s,
                        theme,
                        "tsa/other",
                        ButtonLook::Edged,
                        tr("toneSharing.useAnotherEmail"),
                        busy,
                        use_another_email,
                    )],
                    "tsa/verify",
                    if busy { "common.signingIn" } else { "common.signIn" },
                )
            } else {
                let email = text_input(&s.ts_auth_email, theme.ui_font(12.0, 400.0))
                    .key("tsa/email")
                    .label(tr("common.email"))
                    .help(tr("common.email"))
                    .placeholder(tr("app.youExampleCom"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .autofocus()
                    .on_layout_tx(|s: &mut AppState, _, tx| take_focus(s, tx, "tsa/email"))
                    .on_edit(|s: &mut AppState| &mut s.ts_auth_email)
                    .on_submit(|s: &mut AppState, _tx| send_code(s));
                (
                    col()
                        .child(says(tr(if s.sharing.account.for_publish {
                            "toneSharing.signInToPublish"
                        } else {
                            "toneSharing.signInWithYourEmail"
                        })))
                        .child(field(theme, tr("common.email"), input_box(theme, 1, email))),
                    Vec::new(),
                    "tsa/send",
                    if busy { "common.sendingCode" } else { "common.sendCode" },
                )
            };
            let body = body.children((!error.is_empty()).then_some(problem));
            footer.push(footer_button(
                s,
                theme,
                go_key,
                ButtonLook::Primary,
                tr(go_label),
                busy,
                if code_sent { sign_in } else { send_code },
            ));
            dialog(s, theme, "tsa", tr("common.signIn"), 420.0, close, body, footer)
        }
    }
}
