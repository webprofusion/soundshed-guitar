use super::ts_dialog::{check_row, dialog, dialog_or_page, field, footer_button, form, input_box};
use super::*;

pub(super) fn tag_chip(
    theme: &Theme,
    key: &str,
    tag: &str,
    on: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(format!("{key}/tag/{tag}"))
        .role("button")
        .focusable(true)
        .h(24.0)
        .px(10.0)
        .center()
        .radius(999.0)
        .fill(if on {
            theme.accent_tint()
        } else {
            theme.modal_bg_raised()
        })
        .border(1.0, if on { theme.accent() } else { theme.modal_border() })
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(
            text(tag)
                .font(theme.ui_font(10.5, if on { 600.0 } else { 500.0 }))
                .color(if on {
                    theme.accent()
                } else {
                    theme.modal_text_secondary()
                }),
        )
}

/// The picker's tags, and those of the preset's own that it does not have.
fn tag_chips(s: &AppState, theme: &Theme) -> El {
    let chosen = &s.ts_publish_selected_tags;
    let own = chosen.iter().map(String::as_str).filter(|t| {
        !ui_shared::STANDARD_PRESET_TAGS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(t))
    });
    let mut chips = row().w_full().gap(6.0).flex_wrap();

    for tag in ui_shared::STANDARD_PRESET_TAGS.iter().copied().chain(own) {
        let toggled = tag.to_string();
        let on = chosen.iter().any(|t| t.eq_ignore_ascii_case(tag));
        chips = chips.child(tag_chip(theme, "tsp", tag, on, move |s: &mut AppState| {
            let tags = &mut s.ts_publish_selected_tags;

            if tags.iter().any(|t| t.eq_ignore_ascii_case(&toggled)) {
                tags.retain(|t| !t.eq_ignore_ascii_case(&toggled));
            } else {
                tags.push(toggled.clone());
            }
        }));
    }

    chips
}

/// A new pack with the preset in it, or one of the user's drafts.
fn pack_choice(s: &AppState, theme: &Theme) -> El {
    let ui = &s.sharing.publish;
    let none = tr("toneSharing.orAddToExistingDraft");
    let mut options = vec![DropdownItem::new(none, s.ts_publish_pack_id.is_empty())];
    let mut ids = vec![String::new()];
    let mut shown = none;

    for (id, title) in &s.client.ext.community_my_packs {
        let chosen = *id == s.ts_publish_pack_id;

        if chosen {
            shown = title;
        }

        options.push(DropdownItem::new(title.clone(), chosen));
        ids.push(id.clone());
    }

    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(skinned_button(
            "tsp/new-pack",
            theme,
            &s.assets,
            if ui.new_pack {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("toneSharing.newPack")),
            None,
            30.0,
            11.0,
            ui.busy,
            |s| {
                s.sharing.publish.new_pack = !s.sharing.publish.new_pack;
                s.ts_publish_pack_id.clear();
            },
        ))
        .child(
            dropdown(
                "tsp/pack",
                s,
                theme,
                shown,
                Some(if s.is_low_page() { 180.0 } else { 260.0 }),
                30.0,
                options,
                move |s, i| {
                    if let Some(id) = ids.get(i) {
                        s.ts_publish_pack_id = id.clone();
                        s.sharing.publish.new_pack = false;
                    }
                },
            )
            .help(tr("common.pack")),
        )
}

/// Publishes the active preset, or updates the item it already is.
pub fn build_ts_publish_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_publish_modal_open {
        return el();
    }

    let ui = &s.sharing.publish;
    let close = |s: &mut AppState| s.close_form(OpenForm::Publish);
    let title = text_input(&s.ts_publish_title, theme.ui_font(12.0, 400.0))
        .label(tr("common.title"))
        .help(tr("common.title"))
        .placeholder(tr("toneSharing.myHeavyRhythm"), theme.modal_text_muted())
        .color(theme.modal_text())
        .on_edit(|s: &mut AppState| &mut s.ts_publish_title);
    let description = text_input(&s.ts_publish_desc, theme.ui_font(12.0, 400.0))
        .label(tr("common.description"))
        .help(tr("common.description"))
        .placeholder(tr("toneSharing.describeTheToneGuitarAnd"), theme.modal_text_muted())
        .color(theme.modal_text())
        .on_edit(|s: &mut AppState| &mut s.ts_publish_desc);
    let words = vec![
        field(theme, tr("common.title"), input_box(theme, 1, title)),
        field(theme, tr("common.description"), input_box(theme, 3, description)),
    ];
    let places = vec![
        field(theme, tr("common.tags"), tag_chips(s, theme)),
        field(
            theme,
            tr_upper("toneSharing.addToPackAfterPublishing"),
            pack_choice(s, theme),
        ),
    ];
    let body = form(s, theme, words, places, (&ui.status, ui.busy));
    let footer = vec![
        footer_button(
            s,
            theme,
            "tsp/cancel",
            ButtonLook::Edged,
            tr("common.cancel"),
            false,
            close,
        ),
        footer_button(
            s,
            theme,
            "tsp/go",
            ButtonLook::Primary,
            tr(if ui.existing_title.is_some() {
                "toneSharing.updatePublishedPreset"
            } else {
                "toneSharing.uploadPublish"
            }),
            ui.busy || ui.blocked || s.ts_publish_title.text.trim().is_empty(),
            |s| s.publish_active_preset(),
        ),
    ];
    dialog_or_page(s, theme, "tsp", tr("common.publishPreset"), 540.0, close, body, footer)
}

/// The Share Preset Terms, asked for before the first upload. Closing it is a no.
pub fn build_ts_terms_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.sharing.terms_open {
        return el();
    }

    let close = |s: &mut AppState| s.sharing.terms_open = false;
    let ticked = s.sharing.terms_ticked;
    let body = col()
        .child(
            text(tr("app.communityPresetsArePublishedUnder"))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text())
                .w_full()
                .wrap(),
        )
        .child(check_row(
            s,
            theme,
            "tsterms/agree".to_string(),
            tr("app.iAgreeToPublishThis"),
            "",
            ticked,
            false,
            |s| s.sharing.terms_ticked = !s.sharing.terms_ticked,
        ));
    let footer = vec![
        footer_button(
            s,
            theme,
            "tsterms/cancel",
            ButtonLook::Edged,
            tr("common.cancel"),
            false,
            close,
        ),
        footer_button(
            s,
            theme,
            "tsterms/accept",
            ButtonLook::Primary,
            tr("app.agreeAndContinue"),
            !ticked,
            |s| {
                if s.sharing.terms_ticked {
                    s.answer_sharing_yes();
                }
            },
        ),
    ];
    dialog(
        s,
        theme,
        "tsterms",
        tr("app.sharePresetTerms"),
        420.0,
        close,
        body,
        footer,
    )
}
