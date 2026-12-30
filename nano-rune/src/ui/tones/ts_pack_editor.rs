use super::ts_dialog::{check_row, dialog_or_page, field, footer_button, form, input_box, picture_row};
use super::*;
use crate::ui::scroll_bar::ScrollBar;

/// The user's items to choose from, those of the pack first as it lists them.
fn item_rows(s: &AppState, theme: &Theme) -> Vec<El> {
    let pack = &s.sharing.pack;
    let items = &s.sharing.my_items;
    items
        .iter()
        .map(|item| {
            let id = item.id.clone();
            check_row(
                s,
                theme,
                format!("tspk/item/{id}"),
                &item.title,
                "",
                pack.checked.contains(&id),
                pack.busy,
                move |s| {
                    let checked = &mut s.sharing.pack.checked;

                    match checked.iter().position(|c| *c == id) {
                        Some(at) => {
                            checked.remove(at);
                        }
                        None => checked.push(id.clone()),
                    }
                },
            )
        })
        .collect()
}

fn folder_rows(s: &AppState, theme: &Theme, entries: &[FolderEntry]) -> Vec<El> {
    entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let hint = tr(if entry.blocked {
                "toneSharing.fromToneSharing"
            } else if entry.refresh {
                "toneSharing.updatesOnToneSharing"
            } else if entry.item_id.is_some() {
                "toneSharing.onToneSharing"
            } else {
                "toneSharing.uploadsAsADraft"
            });
            check_row(
                s,
                theme,
                format!("tspk/preset/{}", entry.preset.id),
                entry.preset.title(),
                hint,
                entry.checked,
                entry.blocked || s.sharing.pack.busy,
                move |s| {
                    if let Some((_, entries)) = &mut s.sharing.pack.folder
                        && let Some(entry) = entries.get_mut(i)
                    {
                        entry.checked = !entry.checked;
                    }
                },
            )
        })
        .collect()
}

/// Create or edit a pack: its details, its picture and the presets in it.
pub fn build_ts_pack_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_pack_modal_open {
        return el();
    }

    let pack = &s.sharing.pack;
    let folder = pack.folder.as_ref();

    let (label, hint, rows, none) = match folder {
        Some((name, entries)) => (
            tr_args("toneSharing.presetsIn", &[("folderName", name)]),
            tr("toneSharing.presetsNotYetOnTone"),
            folder_rows(s, theme, entries),
            tr("toneSharing.thisFolderHasNoPresets"),
        ),
        None => (
            tr("toneSharing.myPublishedPresets").to_string(),
            tr("toneSharing.checkPresetsToIncludeIn"),
            item_rows(s, theme),
            tr("toneSharing.noPublishedPresetsYetPublish"),
        ),
    };

    let mut list = col()
        .key("tspk/list")
        .w_full()
        // As tall as a low page leaves it, so the page itself has nothing to scroll.
        .max_h(if s.is_low_page() {
            (s.viewport[1] - 185.0).max(80.0)
        } else {
            170.0
        })
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .scroll_with_bar(theme);

    if rows.is_empty() {
        list = list.child(
            text(if pack.can_save() { none } else { "" })
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .padding(8.0)
                .wrap(),
        );
    }

    for line in rows {
        list = list.child(line);
    }

    let title_input = text_input(&s.ts_pack_title, theme.ui_font(12.0, 400.0))
        .label(tr("common.packTitle"))
        .help(tr("common.packTitle"))
        .placeholder(tr("app.modernMetalEssentials"), theme.modal_text_muted())
        .color(theme.modal_text())
        .autofocus()
        .on_edit(|s: &mut AppState| &mut s.ts_pack_title);
    let description = text_input(&s.ts_pack_desc, theme.ui_font(12.0, 400.0))
        .label(tr("common.description"))
        .help(tr("common.description"))
        .placeholder(tr("app.shortPackDescription"), theme.modal_text_muted())
        .color(theme.modal_text())
        .on_edit(|s: &mut AppState| &mut s.ts_pack_desc);
    let details = vec![
        field(theme, tr("common.packTitle"), input_box(theme, 1, title_input)),
        field(theme, tr("common.description"), input_box(theme, 2, description)),
        field(
            theme,
            tr("app.packImageOptional"),
            picture_row(
                s,
                theme,
                "tspk/image",
                pack.picture.as_ref(),
                "",
                PictureFor::Pack,
                pack.busy,
            ),
        ),
    ];
    let presets = vec![
        col()
            .w_full()
            .gap(5.0)
            .child(
                if s.is_low_page() {
                    col().gap(2.0)
                } else {
                    row().gap(8.0).center_y()
                }
                .w_full()
                .child(
                    text(label.to_uppercase())
                        .font(theme.ui_font(10.0, 700.0))
                        .color(theme.modal_text_secondary())
                        .truncate()
                        .grow(if s.is_low_page() { 0.0 } else { 1.0 })
                        .min_w(0.0),
                )
                .child(
                    text(hint)
                        .font(theme.ui_font(10.0, 400.0))
                        .color(theme.modal_text_muted()),
                ),
            )
            .child(list),
    ];
    let body = form(s, theme, details, presets, (&pack.status, pack.busy));
    let title = tr(if folder.is_some() {
        "toneSharing.createPackFromFolder"
    } else if s.ts_pack_edit_id.is_empty() {
        "common.createPack"
    } else {
        "common.editPack"
    });
    let off = !pack.can_save() || s.ts_pack_title.text.trim().is_empty();
    let footer = vec![
        footer_button(
            s,
            theme,
            "tspk/cancel",
            ButtonLook::Edged,
            tr("common.cancel"),
            pack.busy,
            |s| s.close_form(OpenForm::Pack),
        ),
        footer_button(
            s,
            theme,
            "tspk/draft",
            ButtonLook::Edged,
            tr("common.saveDraft"),
            off,
            |s| s.save_sharing_pack(false),
        ),
        footer_button(
            s,
            theme,
            "tspk/publish",
            ButtonLook::Primary,
            tr("common.publishPack"),
            off,
            |s| s.save_sharing_pack(true),
        ),
    ];
    dialog_or_page(
        s,
        theme,
        "tspk",
        title,
        620.0,
        |s| s.close_form(OpenForm::Pack),
        body,
        footer,
    )
}
