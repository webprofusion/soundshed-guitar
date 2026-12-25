use super::*;

/// The WebView Practice Tool's project bar (`practiceTool/projectsPanel.ts`): pick a saved
/// project, delete it, or save the loaded track, its loops and settings under a name.
pub(super) fn practice_project_bar(s: &AppState, theme: &Theme) -> El {
    let projects = crate::practice_projects::list(s);
    let has_track = !s.client.ext.practice.file_path.is_empty();
    let sel = projects.iter().position(|p| p.id == s.pt_project_sel);

    let label = match sel {
        Some(i) => projects[i].name.clone(),
        None if projects.is_empty() => tr("jam.noSavedProjects").to_string(),
        None => tr("practice.savedProjects").to_string(),
    };

    let ids: Vec<String> = projects.iter().map(|p| p.id.clone()).collect();
    let items: Vec<DropdownItem> = projects
        .iter()
        .enumerate()
        .map(|(i, p)| {
            DropdownItem::new(
                if p.has_preset {
                    format!("{} ♪", p.name)
                } else {
                    p.name.clone()
                },
                sel == Some(i),
            )
        })
        .collect();
    let picker = dropdown("pt/proj", s, theme, &label, Some(170.0), 26.0, items, move |s, i| {
        if let Some(id) = ids.get(i) {
            let id = id.clone();
            s.recall_practice_project(&id);
        }
    });
    let sel_id = s.pt_project_sel.clone();
    let sel_name = sel.map(|i| projects[i].name.clone()).unwrap_or_default();
    let sel_link_count = crate::practice_projects::selected_project_links(s).len();
    let include = s.pt_project_include_preset;
    let hint = crate::practice_projects::hint(s);
    let no_preset = s.client.active_preset_id.is_empty();
    let include = include && !no_preset;
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(fit_row(s, "pt/project-bar", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.practiceTool"))
                        .font(theme.ui_font(12.5, 800.0))
                        .color(theme.text()),
                )
                .child(picker)
                .child(skinned_button(
                    "pt/proj-del",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-trash"),
                    Some(tr("common.delete")),
                    None,
                    26.0,
                    10.5,
                    sel.is_none(),
                    move |s| {
                        let link_note = if sel_link_count > 0 {
                            tr_args("practice.itsSavedLinksGoWith", &[("count", &sel_link_count)])
                        } else {
                            String::new()
                        };
                        s.ask_confirm(
                            tr("practice.deleteProject"),
                            tr_args(
                                "practice.deleteTheSavedProjectThe",
                                &[("name", &sel_name), ("linkNote", &link_note)],
                            ),
                            tr("common.delete"),
                            ConfirmAction::DeletePracticeProject(sel_id.clone()),
                        );
                    },
                ))
                .child(spacer())
                .child(
                    row()
                        .w(150.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.pt_project_name, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.projectName"))
                                .placeholder(tr("common.projectName"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.pt_project_name)
                                .on_submit(|s: &mut AppState, _tx| s.request_save_practice_project()),
                        ),
                )
                .child(
                    row()
                        .key("pt/proj-preset")
                        .role("checkbox")
                        .focusable(true)
                        .h(26.0)
                        .gap(5.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .opacity(if no_preset { 0.45 } else { 1.0 })
                        .disabled(no_preset)
                        .help(tr("jam.alsoSaveTheCurrentlySelected"))
                        .on_press(move |s: &mut AppState| {
                            s.pt_project_include_preset = !include;
                            // Ticked by hand it means the preset being played.
                            s.pt_opened_without_preset = None;
                        })
                        .child(
                            el().size(14.0, 14.0)
                                .radius(3.0)
                                .center()
                                .fill(if include { theme.accent() } else { theme.input() })
                                .border(
                                    1.5,
                                    if include {
                                        theme.accent()
                                    } else {
                                        set_alpha(theme.text(), 0.55)
                                    },
                                )
                                .child(if include {
                                    icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(tr("common.preset"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_secondary()),
                        ),
                )
                .child(skinned_button(
                    "pt/proj-save",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-save"),
                    Some(tr("common.save")),
                    None,
                    26.0,
                    10.5,
                    !has_track || s.pt_project_name.text.trim().is_empty(),
                    AppState::request_save_practice_project,
                ))
        }))
        .child(
            text(hint)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
}
