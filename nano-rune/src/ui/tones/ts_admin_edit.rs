//! The moderators' edit window (`#tone-sharing-admin-edit-modal`): see `app_state/sharing/admin.rs`.

use super::ts_dialog::{check_row, dialog, field, footer_button, input_box, picture_row, status_line};
use super::ts_publish::tag_chip;
use super::*;
use crate::app_state::sharing::{AdminUi, verdicts_for};
use crate::text_field::TextEdit;
use crate::ui::scroll_bar::ScrollBar;

fn admin(s: &mut AppState, change: impl FnOnce(&mut AdminUi)) {
    if let Some(ui) = &mut s.sharing.admin {
        change(ui);
    }
}

fn small_note(theme: &Theme, message: &str) -> Option<El> {
    (!message.is_empty()).then(|| {
        text(message)
            .font(theme.ui_font(10.5, 400.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap()
    })
}

fn details(s: &AppState, theme: &Theme, ui: &AdminUi) -> El {
    let title = text_input(&ui.title, theme.ui_font(12.0, 400.0))
        .key("tsad/title")
        .label(tr("common.title"))
        .help(tr("common.title"))
        .color(theme.modal_text())
        .on_edit(|s: &mut AppState| admin_text(s, |ui| &mut ui.title));
    let description = text_input(&ui.description, theme.ui_font(12.0, 400.0))
        .key("tsad/description")
        .label(tr("common.description"))
        .help(tr("common.description"))
        .color(theme.modal_text())
        .on_edit(|s: &mut AppState| admin_text(s, |ui| &mut ui.description));
    let mut fields = col()
        .w_full()
        .gap(12.0)
        .child(field(theme, tr("common.title"), input_box(theme, 1, title)))
        .child(field(theme, tr("common.description"), input_box(theme, 3, description)));

    if ui.is_pack {
        fields = fields.child(field(
            theme,
            tr("app.replaceImage"),
            picture_row(
                s,
                theme,
                "tsad/image",
                ui.picture.as_ref(),
                &ui.thumbnail_url,
                PictureFor::AdminPack,
                !ui.can_save(),
            ),
        ));
    } else {
        let mut chips = row().w_full().gap(6.0).flex_wrap();

        for tag in &ui.all_tags {
            let toggled = tag.clone();
            chips = chips.child(tag_chip(
                theme,
                "tsad",
                tag,
                ui.tags.contains(tag),
                move |s: &mut AppState| {
                    admin(s, |ui| match ui.tags.iter().position(|t| *t == toggled) {
                        Some(at) => {
                            ui.tags.remove(at);
                        }
                        None => ui.tags.push(toggled.clone()),
                    })
                },
            ));
        }

        fields = fields.child(field(theme, tr("common.tags"), chips));
    }

    fields.child(check_row(
        s,
        theme,
        "tsad/featured".to_string(),
        tr("common.featured"),
        if ui.loaded && !ui.is_approved() {
            tr("toneSharing.onlyApprovedContentCanBe")
        } else {
            ""
        },
        ui.featured,
        !ui.can_save() || !(ui.is_approved() || ui.featured),
        |s| admin(s, |ui| ui.featured = !ui.featured),
    ))
}

/// The field an input edits. The input is only there with the window, whose state this is.
fn admin_text(s: &mut AppState, which: fn(&mut AdminUi) -> &mut TextEdit) -> &mut TextEdit {
    match &mut s.sharing.admin {
        Some(ui) => which(ui),
        None => &mut s.knob_edit_dummy,
    }
}

fn moderation(s: &AppState, theme: &Theme, ui: &AdminUi) -> El {
    let note = text_input(&ui.note, theme.ui_font(12.0, 400.0))
        .key("tsad/note")
        .label(tr("app.noteToTheCreator"))
        .help(tr("app.noteToTheCreator"))
        .placeholder(tr("app.forExampleThisIsntUp"), theme.modal_text_muted())
        .color(theme.modal_text())
        .on_edit(|s: &mut AppState| admin_text(s, |ui| &mut ui.note));
    let mut verdicts = row().w_full().gap(8.0).flex_wrap();

    for &action in verdicts_for(&ui.moderation_status).iter().filter(|_| ui.loaded) {
        let label = tr(match action {
            "unpublish" => "common.unpublish",
            "reject" => "common.reject",
            "approve" => "common.approve",
            _ => "app.sendNoteOnly",
        });
        verdicts = verdicts.child(footer_button(
            s,
            theme,
            &format!("tsad/{action}"),
            ButtonLook::Edged,
            label,
            !ui.can_save(),
            move |s| s.send_sharing_verdict(action),
        ));
    }

    let held = ui.held.unwrap_or(false);
    col()
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .radius(8.0)
        .border(1.0, theme.modal_border())
        .child(
            text(tr("app.moderation"))
                .font(theme.ui_font(11.5, 700.0))
                .color(theme.modal_text()),
        )
        .child(field(theme, tr("app.noteToTheCreator"), input_box(theme, 3, note)))
        .child(check_row(
            s,
            theme,
            "tsad/notify".to_string(),
            tr("app.emailTheCreatorTheyAlso"),
            "",
            ui.notify,
            ui.busy,
            |s| admin(s, |ui| ui.notify = !ui.notify),
        ))
        .children(small_note(theme, &ui.last_note))
        .child(verdicts)
        .child(check_row(
            s,
            theme,
            "tsad/hold".to_string(),
            tr("app.reviewThisCreatorsTonesBefore"),
            "",
            held,
            ui.held.is_none() || ui.hold_busy || ui.busy,
            move |s| s.hold_sharing_creator(!held),
        ))
        .children(small_note(theme, &ui.hold_hint))
}

fn pack_items(s: &AppState, theme: &Theme, ui: &AdminUi) -> El {
    let mut list = col()
        .key("tsad/items")
        .w_full()
        .max_h(170.0)
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .scroll_with_bar(theme);

    if ui.loaded && ui.items.is_empty() {
        list = list.child(
            text(tr("toneSharing.noPresetsInThisPack"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .padding(8.0),
        );
    }

    for (at, item) in ui.items.iter().enumerate() {
        list = list.child(check_row(
            s,
            theme,
            format!("tsad/item/{}", item.id),
            &item.title,
            "",
            item.kept,
            ui.busy,
            move |s| {
                admin(s, |ui| {
                    if let Some(item) = ui.items.get_mut(at) {
                        item.kept = !item.kept;
                    }
                })
            },
        ));
    }

    col()
        .w_full()
        .gap(5.0)
        .child(field(theme, tr("app.presetsInPack"), list))
        .children(small_note(theme, tr("app.uncheckAPresetToRemove")))
}

pub fn build_ts_admin_edit_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(ui) = &s.sharing.admin else {
        return el();
    };
    let body = col()
        .children(small_note(theme, &ui.about))
        .child(details(s, theme, ui))
        .child(moderation(s, theme, ui))
        .children(ui.is_pack.then(|| pack_items(s, theme, ui)))
        .child(status_line(theme, &ui.status, ui.busy));
    let off = !ui.can_save();
    let footer = vec![
        footer_button(
            s,
            theme,
            "tsad/delete",
            ButtonLook::Unsaved,
            tr("common.delete"),
            off,
            |s| s.delete_from_sharing_admin(),
        ),
        spacer(),
        footer_button(
            s,
            theme,
            "tsad/cancel",
            ButtonLook::Edged,
            tr("common.cancel"),
            ui.busy,
            |s| s.close_form(OpenForm::SharingAdmin),
        ),
        footer_button(
            s,
            theme,
            "tsad/save",
            ButtonLook::Primary,
            tr("common.save"),
            off,
            |s| s.save_sharing_admin(),
        ),
    ];
    let title = tr(if ui.is_pack {
        "common.editPack"
    } else {
        "common.editPreset"
    });
    dialog(
        s,
        theme,
        "tsad",
        title,
        620.0,
        |s| s.close_form(OpenForm::SharingAdmin),
        body,
        footer,
    )
}
