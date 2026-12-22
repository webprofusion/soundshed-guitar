use super::*;

/// Unsaved Changes prompt shown when switching away from an edited preset (Save / Discard / Cancel).
pub fn build_unsaved_changes_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pending) = s.pending_preset_action.clone() else {
        return el();
    };
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory");
    let preset_name = s.client.preset_title();

    let p_discard = pending.clone();
    let p_save = pending;

    let card = col()
        .key("unsaved-modal/card")
        .w(s.fit_w(420.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("common.unsavedChanges"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "unsaved/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    |s| {
                        s.pending_preset_action = None;
                    },
                )),
        )
        .child(
            text(tr_args("app.hasUnsavedChangesDoYou", &[("presetName", &preset_name)]))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .pt(4.0)
                .child(skinned_button(
                    "unsaved/cancel",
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
                        s.pending_preset_action = None;
                    },
                ))
                .child(skinned_button(
                    "unsaved/discard",
                    theme,
                    &s.assets,
                    ButtonLook::Unsaved,
                    None,
                    Some(tr("common.discard")),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        s.execute_preset_action(p_discard.clone());
                    },
                ))
                .child(skinned_button(
                    "unsaved/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(if is_factory {
                        tr("app.saveAs")
                    } else {
                        tr("common.save")
                    }),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        s.pending_preset_action = None;
                        s.after_save_action = Some(p_save.clone());

                        if is_factory || s.client.active_preset_created {
                            open_save_modal(s, is_factory);
                        } else {
                            s.proto.save_preset(&s.client);
                        }
                    },
                )),
        );

    el().key("unsaved-modal/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.pending_preset_action = None)
        .child(card)
}

pub(super) fn is_safe_http_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://")
}

pub(super) fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((maj, min, pat))
}

pub(super) fn is_newer_semver(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => !candidate.trim().is_empty() && candidate.trim() != current.trim(),
    }
}

/// A line of markdown as one wrapping text: `**bold**`, `*italic*` and `[label](url)`.
pub(super) fn render_markdown_inline_row(line: &str, theme: &Theme, base_col: Color) -> El {
    let mut shown = String::new();
    let mut spans = Vec::new();
    let mut links = Vec::new();
    let mut rest = line;

    while let Some(ch) = rest.chars().next() {
        let from = shown.len();

        if let Some((bold, after)) = rest.strip_prefix("**").and_then(|r| r.split_once("**")) {
            shown.push_str(bold);
            spans.push(Span::new(from, shown.len()).weight(700.0).color(theme.modal_text()));
            rest = after;
        } else if let Some((italic, after)) = rest
            .strip_prefix('*')
            .and_then(|r| r.split_once('*'))
            .filter(|(t, _)| !t.is_empty())
        {
            shown.push_str(italic);
            spans.push(
                Span::new(from, shown.len())
                    .italic()
                    .color(theme.modal_text_secondary()),
            );
            rest = after;
        } else if let Some((label, (href, after))) = rest
            .strip_prefix('[')
            .and_then(|r| r.split_once("]("))
            .and_then(|(label, r)| Some((label, r.split_once(')')?)))
        {
            shown.push_str(label);
            let safe = is_safe_http_url(href);
            spans.push(
                Span::new(from, shown.len())
                    .weight(600.0)
                    .color(if safe { theme.accent() } else { base_col }),
            );

            if safe {
                links.push(Link::new(from..shown.len(), href.trim()).help(href.trim()));
            }

            rest = after;
        } else {
            shown.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }

    let line = rich(shown, spans)
        .font(theme.ui_font(11.0, 400.0))
        .color(base_col)
        .w_full()
        .on_link(|s: &mut AppState, href, _tx| s.proto.open_url(href));
    links.into_iter().fold(line, El::link)
}

/// Update Available Modal (`update-modal.html`).
pub fn build_update_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.update_modal_open {
        return el();
    }

    let ai = &s.client.ext.app_info;
    let url = ai.update_url.clone();
    let url_safe = is_safe_http_url(&url);
    let is_newer = is_newer_semver(&ai.version, &ai.update_available_version);
    let card = col()
        .key("upd-modal/card")
        .w(s.fit_w(480.0))
        .max_h(s.fit_h((s.viewport[1] - 64.0).max(300.0)))
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(if is_newer {
                        tr("app.updateAvailable").to_string()
                    } else {
                        tr_args("app.soundshedGuitarVUpTo", &[("version", &ai.version)])
                    })
                    .font(theme.title_font(15.0))
                    .color(theme.modal_text())
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
                )
                .child(skinned_button(
                    "upd/x",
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
                        s.update_modal_open = false;
                    },
                )),
        )
        .child(
            text(if is_newer {
                tr_args(
                    "app.isAvailableYouAreRunning2",
                    &[
                        ("product", &tr("common.soundshedGuitar")),
                        ("version", &ai.update_available_version),
                        ("current", &ai.version),
                    ],
                )
            } else {
                tr_args(
                    "app.installedVersionV",
                    &[("version", &ai.version), ("value", &ai.os), ("cpu", &ai.cpu)],
                )
            })
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap(),
        )
        .child({
            let raw_notes = if ai.update_notes.is_empty() {
                tr("app.aNewerVersionOfSoundshed")
            } else {
                ai.update_notes.as_str()
            };
            let mut notes_col = col().w_full().gap(4.0);

            for line in raw_notes.lines() {
                let trimmed = line.trim();

                if trimmed.is_empty() {
                    notes_col = notes_col.child(el().h(4.0));
                } else if let Some(h) = trimmed
                    .strip_prefix("### ")
                    .or_else(|| trimmed.strip_prefix("## "))
                    .or_else(|| trimmed.strip_prefix("# "))
                {
                    notes_col = notes_col.child(
                        text(h.trim())
                            .font(theme.ui_font(12.0, 700.0))
                            .color(theme.modal_text()),
                    );
                } else if let Some(q) = trimmed.strip_prefix("> ") {
                    notes_col = notes_col.child(
                        row()
                            .w_full()
                            .pl(8.0)
                            .py(3.0)
                            .gap(8.0)
                            .child(el().w(2.5).h(16.0).radius(1.0).fill(theme.accent()))
                            .child(
                                render_markdown_inline_row(q.trim(), theme, theme.modal_text_muted())
                                    .grow(1.0)
                                    .min_w(0.0),
                            ),
                    );
                } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
                    notes_col = notes_col.child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(text("•").font(theme.ui_font(11.0, 700.0)).color(theme.accent()))
                            .child(
                                render_markdown_inline_row(b.trim(), theme, theme.modal_text_secondary())
                                    .grow(1.0)
                                    .min_w(0.0),
                            ),
                    );
                } else {
                    notes_col =
                        notes_col.child(render_markdown_inline_row(trimmed, theme, theme.modal_text_secondary()));
                }
            }

            col()
                .w_full()
                .grow(1.0)
                .min_h(80.0)
                .max_h(240.0)
                .padding(10.0)
                .radius(8.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .scroll(ScrollSpec::default())
                .child(notes_col)
        })
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "upd/later",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.later")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.update_modal_open = false;
                    },
                ))
                .child(if url_safe && is_newer {
                    skinned_button(
                        "upd/dl",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-share"),
                        Some(tr("app.downloadUpdate")),
                        None,
                        28.0,
                        11.0,
                        false,
                        move |s| {
                            s.proto.open_url(&url);
                            s.update_modal_open = false;
                        },
                    )
                } else {
                    el()
                }),
        );

    el().key("upd-modal/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.update_modal_open = false)
        .child(card)
}
