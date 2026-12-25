//! What can be done with a shared preset or pack: the row of icon buttons on its card, and in the
//! pack view.

use super::*;
use crate::app_state::DropdownMenu;
use crate::model_ext::CommunityItem;

#[allow(clippy::too_many_arguments)]
fn icon_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    look: ButtonLook,
    icon: &str,
    label: &str,
    disabled: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        look,
        Some(icon),
        None,
        Some(24.0),
        24.0,
        11.0,
        disabled,
        on_press,
    )
    .label(label)
    .help(label)
}

/// Opens a preset's details, or a pack's view.
pub(super) fn open_shared(s: &mut AppState, item: &CommunityItem) {
    if item.is_pack() {
        s.proto.ts_fetch_pack_detail(&mut s.client, item);
    } else {
        s.open_community_item_detail(item.clone());
    }
}

pub(super) fn view_button(s: &AppState, theme: &Theme, key: &str, item: &CommunityItem) -> El {
    let label = tr(if item.is_pack() {
        "common.openPack"
    } else {
        "common.viewPresetDetails"
    });
    let item = item.clone();
    icon_button(s, theme, key, ButtonLook::Edged, "ui-eye", label, false, move |s| {
        open_shared(s, &item)
    })
}

pub(super) fn preview_button(s: &AppState, theme: &Theme, key: &str, id: &str, title: &str) -> El {
    let playing = !id.is_empty() && s.client.ext.previewing_community_item_id == id;
    let (look, label) = if playing {
        (ButtonLook::Active, tr("common.previewingPreset"))
    } else {
        (ButtonLook::Edged, tr("common.previewPreset"))
    };
    let (id, title) = (id.to_string(), title.to_string());
    icon_button(s, theme, key, look, "ui-play", label, false, move |s| {
        s.start_community_preview(&id, &title)
    })
}

pub(super) fn download_shared(s: &mut AppState, is_pack: bool, id: &str, title: &str) {
    if is_pack {
        s.proto
            .send("installCommunityPack", json!({ "packId": id, "title": title }));
    } else {
        s.proto
            .send("installCommunityItem", json!({ "itemId": id, "title": title }));
    }

    s.client
        .set_toast(format!("{title}: {}", tr("toneSharing.downloading")));
}

pub(super) fn download_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    is_pack: bool,
    id: &str,
    title: &str,
    installed: bool,
) -> El {
    let (icon, look, label) = match (installed, is_pack) {
        (true, true) => ("ui-check", ButtonLook::Edged, "toneSharing.packAlreadyInstalled"),
        (true, false) => ("ui-check", ButtonLook::Edged, "toneSharing.presetAlreadyInstalled"),
        (false, true) => ("ui-download", ButtonLook::Primary, "common.downloadPack"),
        (false, false) => ("ui-download", ButtonLook::Primary, "common.downloadPreset"),
    };

    let (id, title) = (id.to_string(), title.to_string());
    icon_button(s, theme, key, look, icon, tr(label), installed, move |s| {
        download_shared(s, is_pack, &id, &title)
    })
}

pub(super) fn share_button(s: &AppState, theme: &Theme, key: &str, is_pack: bool, id: &str) -> El {
    let label = tr(if is_pack {
        "common.sharePack"
    } else {
        "common.sharePreset"
    });
    let id = id.to_string();
    icon_button(s, theme, key, ButtonLook::Edged, "ui-share", label, false, move |s| {
        s.copy_share_link(is_pack, &id)
    })
}

/// A moderator's star: what it marks is among the featured rows of the home page.
pub(super) fn feature_button(s: &AppState, theme: &Theme, key: &str, item: &CommunityItem) -> Option<El> {
    let approved = matches!(item.moderation_status.trim(), "" | "approved");

    if !s.is_sharing_moderator() || !approved {
        return None;
    }

    let on = item.featured;
    let (is_pack, id) = (item.is_pack(), item.id.clone());
    Some(icon_button(
        s,
        theme,
        key,
        if on { ButtonLook::Active } else { ButtonLook::Edged },
        if on { "ui-star-filled" } else { "ui-star" },
        tr(if on {
            "toneSharing.featuredClickToUnfeature"
        } else {
            "toneSharing.featureOnTheHomePage"
        }),
        false,
        move |s| s.feature_shared(is_pack, &id, !on),
    ))
}

const ADMIN_MENU_W: f32 = 140.0;

/// Moderators' tools for anyone's preset or pack: feature it, edit it, delete it. Their own, in My
/// Content, have the last two already.
pub(super) fn admin_menu_button(s: &AppState, theme: &Theme, key: &str, item: &CommunityItem) -> Option<El> {
    if !s.is_sharing_moderator() {
        return None;
    }

    if s.tones_community_section == CommunitySection::MyContent {
        return feature_button(s, theme, key, item);
    }

    let label = tr("toneSharing.adminActions");
    let (item, menu_key, bounds_key) = (item.clone(), key.to_string(), key.to_string());
    let button = icon_button(s, theme, key, ButtonLook::Edged, "ui-more", label, false, move |s| {
        let [x, y, w, h] = s.anchor_rects.get(&bounds_key).copied().unwrap_or_default();
        let anchor = [(x + w - ADMIN_MENU_W).max(8.0), y, ADMIN_MENU_W, h];
        open_admin_menu(s, menu_key.clone(), anchor, &item);
    });
    Some(crate::ui::widgets::record_anchor(button, key))
}

/// The pack view's edit and delete, for moderators.
pub(super) fn pack_admin_buttons(s: &AppState, theme: &Theme, id: &str, title: &str) -> Vec<El> {
    if !s.is_sharing_moderator() {
        return Vec::new();
    }

    let (edited, deleted, title) = (id.to_string(), id.to_string(), title.to_string());
    let edit = tr("toneSharing.editPackAdmin");
    let delete = tr("toneSharing.deletePackAdmin");
    vec![
        icon_button(
            s,
            theme,
            "tspd/edit",
            ButtonLook::Edged,
            "ui-pencil",
            edit,
            false,
            move |s| s.open_sharing_admin(true, &edited),
        ),
        icon_button(
            s,
            theme,
            "tspd/delete",
            ButtonLook::Unsaved,
            "ui-trash",
            delete,
            false,
            move |s| s.delete_shared_as_admin(true, &deleted, &title),
        ),
    ]
}

fn open_admin_menu(s: &mut AppState, key: String, anchor: [f32; 4], item: &CommunityItem) {
    let (is_pack, id, title, featured) = (item.is_pack(), item.id.clone(), item.title.clone(), item.featured);
    let mut picks: Vec<&'static str> = Vec::new();

    if matches!(item.moderation_status.trim(), "" | "approved") {
        picks.push(if featured {
            "toneSharing.unfeature"
        } else {
            "toneSharing.feature"
        });
    }

    picks.extend(["common.edit", "common.delete"]);
    let items: Vec<DropdownItem> = picks.iter().map(|pick| DropdownItem::new(tr(pick), false)).collect();
    s.dropdown = Some(DropdownMenu {
        key,
        anchor,
        highlighted: DropdownMenu::initial_highlight(&items),
        items,
        on_pick: std::rc::Rc::new(move |s: &mut AppState, at: usize| match picks.get(at) {
            Some(&"common.edit") => s.open_sharing_admin(is_pack, &id),
            Some(&"common.delete") => s.delete_shared_as_admin(is_pack, &id, &title),
            Some(_) => s.feature_shared(is_pack, &id, !featured),
            None => {}
        }),
    });
}

/// What is asked before an installed pack is removed.
pub(super) fn uninstall_question(records: Option<&serde_json::Value>, id: &str, title: &str) -> String {
    let records = records.and_then(|v| v.as_array()).into_iter().flatten();
    let record = records.into_iter().find(|r| r["id"] == id);
    let count = |key: &str| record.and_then(|r| r[key].as_array()).map_or(0, Vec::len);
    let file = record.and_then(|r| r["archiveFileName"].as_str()).unwrap_or("");
    let archive = if file.is_empty() {
        String::new()
    } else {
        tr_args("toneSharing.archive", &[("archiveFileName", &file)])
    };
    tr_args(
        "toneSharing.deleteInstalledPackPresetsIn",
        &[
            ("title", &title),
            ("presetCount", &count("presetIds")),
            ("resourceCount", &count("resources")),
            ("archiveLine", &archive),
        ],
    )
}

fn uninstall_button(s: &AppState, theme: &Theme, item: &CommunityItem) -> El {
    let label = tr("toneSharing.deleteInstalledPack2");
    let (id, title) = (item.id.clone(), item.title.clone());
    let key = format!("com/uninst/{id}");
    icon_button(
        s,
        theme,
        &key,
        ButtonLook::Unsaved,
        "ui-trash",
        label,
        false,
        move |s| {
            let records = s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS);
            let question = uninstall_question(records, &id, &title);
            s.ask_confirm(
                tr("toneSharing.deleteInstalledPack"),
                question,
                tr("common.delete"),
                ConfirmAction::UninstallCommunityPack(id.clone(), title.clone()),
            );
        },
    )
}

/// The buttons of a card in the section on show.
pub(super) fn card_actions(s: &AppState, theme: &Theme, item: &CommunityItem, installed: bool) -> El {
    let buttons = row().gap(4.0).center_y();

    if item.installed {
        return buttons.child(uninstall_button(s, theme, item));
    }

    let id = item.id.as_str();
    let is_pack = item.is_pack();
    let key = |action: &str| format!("com/{action}/{id}");
    let section = s.tones_community_section;
    let download_key = key(if installed { "installed" } else { "inst" });
    let mut buttons = buttons.child(view_button(s, theme, &key("view"), item));

    if !is_pack {
        buttons = buttons.child(preview_button(s, theme, &key("prev"), id, &item.title));
    }

    buttons = buttons
        .child(download_button(
            s,
            theme,
            &download_key,
            is_pack,
            id,
            &item.title,
            installed,
        ))
        .child(share_button(s, theme, &key("open"), is_pack, id));

    if section == CommunitySection::Review {
        let (yes, no) = (id.to_string(), id.to_string());
        buttons = buttons
            .child(icon_button(
                s,
                theme,
                &key("approve"),
                ButtonLook::Primary,
                "ui-check",
                tr("common.approve"),
                false,
                move |s| s.moderate_shared(is_pack, &yes, true, ""),
            ))
            .child(icon_button(
                s,
                theme,
                &key("reject"),
                ButtonLook::Edged,
                "ui-close",
                tr("common.reject"),
                false,
                move |s| {
                    s.ask_prompt(
                        tr("common.reject"),
                        tr("toneSharing.whyIsItNotBeing"),
                        "",
                        "",
                        tr("common.reject"),
                        ConfirmAction::RejectShared(is_pack, no.clone()),
                    )
                },
            ));
    }

    if section == CommunitySection::MyContent {
        if is_pack {
            let pack = item.clone();
            buttons = buttons.child(icon_button(
                s,
                theme,
                &key("edit-pk"),
                ButtonLook::Edged,
                "ui-pencil",
                tr("toneSharing.editPack"),
                false,
                move |s| s.open_pack_editor(Some(&pack), ""),
            ));
        }

        let (del, title) = (id.to_string(), item.title.clone());
        buttons = buttons.child(icon_button(
            s,
            theme,
            &key("del"),
            ButtonLook::Unsaved,
            "ui-trash",
            tr("common.delete"),
            false,
            move |s| {
                s.ask_confirm(
                    tr("tones.deletePublishedTone"),
                    tr_args("tones.permanentlyDeleteFromToneSharing", &[("titleDel", &title)]),
                    tr("common.delete"),
                    ConfirmAction::DeleteCommunityItem(is_pack, del.clone()),
                );
            },
        ));
    }

    buttons.children(admin_menu_button(s, theme, &key("admin"), item))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstalling_says_what_is_in_the_pack() {
        let records = json!([{
            "id": "p",
            "presetIds": ["a", "b"],
            "resources": [{ "type": "nam", "id": "1" }, { "type": "ir", "id": "2" }, { "type": "ir", "id": "3" }],
            "archiveFileName": "pack.zip",
        }]);
        let question = uninstall_question(Some(&records), "p", "Pack");
        assert!(question.contains("Presets in pack: 2"), "{question}");
        assert!(question.contains("Models and IRs in pack: 3"), "{question}");
        assert!(question.contains("Archive: pack.zip"), "{question}");
        assert!(!uninstall_question(None, "p", "Pack").contains("Archive"));
    }
}
