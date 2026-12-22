use super::*;

pub(super) fn format_custom_chord_token(deg: &str, qual: &str) -> String {
    let lower_deg = |d: &str| -> String {
        if let Some(rest) = d.strip_prefix('♭') {
            format!("♭{}", rest.to_lowercase())
        } else {
            d.to_lowercase()
        }
    };

    match qual {
        "m" => lower_deg(deg),
        "m7" => format!("{}7", lower_deg(deg)),
        "m6" => format!("{}6", lower_deg(deg)),
        "m9" => format!("{}9", lower_deg(deg)),
        "mMaj7" => format!("{}Maj7", lower_deg(deg)),
        "dim" => format!("{}°", lower_deg(deg)),
        "dim7" => format!("{}°7", lower_deg(deg)),
        "m7b5" => format!("{}ø7", lower_deg(deg)),
        _ => format!("{deg}{qual}"),
    }
}

/// Custom progression builder & editor card (A5-19).
pub(super) fn build_custom_progression_card(s: &AppState, theme: &Theme, sg: &crate::model_ext::ScaleGuideState) -> El {
    // 12 chromatic scale degrees (incl. flat degrees) × 22 chord qualities (A5-19)
    const DEGREES: [&str; 12] = [
        "I", "♭II", "II", "♭III", "III", "IV", "♭V", "V", "♭VI", "VI", "♭VII", "VII",
    ];
    const QUALS: [(&str, &str); 22] = [
        ("", "maj"),
        ("m", "m"),
        ("7", "7"),
        ("maj7", "maj7"),
        ("m7", "m7"),
        ("dim", "dim"),
        ("dim7", "dim7"),
        ("m7b5", "m7b5"),
        ("aug", "aug"),
        ("sus2", "sus2"),
        ("sus4", "sus4"),
        ("7sus4", "7sus4"),
        ("6", "6"),
        ("m6", "m6"),
        ("add9", "add9"),
        ("9", "9"),
        ("maj9", "maj9"),
        ("m9", "m9"),
        ("11", "11"),
        ("13", "13"),
        ("5", "5"),
        ("mMaj7", "mMaj7"),
    ];
    let deg_lbl = DEGREES.get(s.sg_custom_deg_idx).copied().unwrap_or("I");
    let qual_disp = QUALS.get(s.sg_custom_qual_idx).map(|(_, l)| *l).unwrap_or("maj");

    // Sync removable pills from `sg_custom_prog_list` (fallback to splitting text field if edited).
    let active_pills: Vec<String> = if !s.sg_custom_prog_list.is_empty() {
        s.sg_custom_prog_list.clone()
    } else {
        s.sg_custom_prog_chords
            .text
            .split(|c: char| c == ',' || c == '-' || c.is_whitespace())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect()
    };

    let mut pills_row = row().w_full().gap(5.0).flex_wrap().center_y();

    for (pi, ch) in active_pills.iter().enumerate() {
        pills_row = pills_row.child(
            row()
                .key(format!("sg/cp-pill/{pi}"))
                .h(24.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(12.0)
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.55))
                .child(text(ch.as_str()).font(theme.ui_font(10.5, 700.0)).color(theme.accent()))
                .child(
                    el().key(format!("sg/cp-pill-rm/{pi}"))
                        .size(14.0, 14.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .help(tr("common.remove"))
                        .on_press(move |s: &mut AppState| {
                            if pi < s.sg_custom_prog_list.len() {
                                s.sg_custom_prog_list.remove(pi);
                                s.sg_custom_prog_chords =
                                    crate::text_field::TextEdit::new(s.sg_custom_prog_list.join(", "));
                            }
                        })
                        .child(icon_el(&s.assets, "ui-close", 8.0, theme.accent())),
                ),
        );
    }

    let edit_uid = s
        .sg_custom_prog_edit_id
        .clone()
        .or_else(|| sg.progression.strip_prefix("u:").map(String::from));
    let can_save = !s.sg_custom_prog_name.text.trim().is_empty() && !active_pills.is_empty();

    col()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(8.0)
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    row()
                        .w(200.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.sg_custom_prog_name, theme.ui_font(11.0, 500.0))
                                .single_line()
                                .label(tr("jam.progressionName"))
                                .placeholder(tr("jam.progressionName2"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.sg_custom_prog_name),
                        ),
                )
                .child(
                    text(tr("jam.chordBuilder"))
                        .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                        .color(theme.text_muted()),
                )
                .child(dropdown(
                    "sg/cp-deg",
                    s,
                    theme,
                    deg_lbl,
                    Some(66.0),
                    26.0,
                    DEGREES
                        .iter()
                        .enumerate()
                        .map(|(i, d)| DropdownItem::new(*d, i == s.sg_custom_deg_idx))
                        .collect(),
                    |s, i| s.sg_custom_deg_idx = i,
                ))
                .child(dropdown(
                    "sg/cp-qual",
                    s,
                    theme,
                    qual_disp,
                    Some(84.0),
                    26.0,
                    QUALS
                        .iter()
                        .enumerate()
                        .map(|(i, (_, l))| DropdownItem::new(*l, i == s.sg_custom_qual_idx))
                        .collect(),
                    |s, i| s.sg_custom_qual_idx = i,
                ))
                .child(skinned_button(
                    "sg/cp-add-chord",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-plus"),
                    Some(tr("jam.append")),
                    None,
                    26.0,
                    10.0,
                    false,
                    move |s| {
                        let d = DEGREES.get(s.sg_custom_deg_idx).copied().unwrap_or("I");
                        let q = QUALS.get(s.sg_custom_qual_idx).map(|(k, _)| *k).unwrap_or("");
                        let token = format_custom_chord_token(d, q);

                        s.sg_custom_prog_list.push(token);
                        s.sg_custom_prog_chords = crate::text_field::TextEdit::new(s.sg_custom_prog_list.join(", "));
                    },
                )),
        )
        .children((!active_pills.is_empty()).then_some(pills_row))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.sg_custom_prog_chords, theme.ui_font(10.5, 400.0))
                                .single_line()
                                .label(tr("jam.romanNumeralChords"))
                                .placeholder(tr("jam.chordsEGIV"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| {
                                    s.sg_custom_prog_list.clear();
                                    &mut s.sg_custom_prog_chords
                                }),
                        ),
                )
                .child(skinned_button(
                    "sg/custom-prog-cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    10.5,
                    false,
                    |s| {
                        s.sg_custom_prog_open = false;
                        s.sg_custom_prog_edit_id = None;
                    },
                ))
                .child(skinned_button(
                    "sg/custom-prog-save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.save")),
                    None,
                    28.0,
                    10.5,
                    !can_save,
                    |s| {
                        let name = s.sg_custom_prog_name.text.trim().to_string();
                        let chords: Vec<String> = if !s.sg_custom_prog_list.is_empty() {
                            s.sg_custom_prog_list.clone()
                        } else {
                            s.sg_custom_prog_chords
                                .text
                                .split(|c: char| c == ',' || c == '-' || c.is_whitespace())
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect()
                        };

                        if !name.is_empty() && !chords.is_empty() {
                            let target_id = if let Some(eid) = s.sg_custom_prog_edit_id.clone() {
                                if let Some(slot) = s
                                    .client
                                    .ext
                                    .scale_guide
                                    .user_progressions
                                    .iter_mut()
                                    .find(|(id, _, _)| *id == eid)
                                {
                                    slot.1 = name.clone();
                                    slot.2 = chords.clone();
                                } else {
                                    s.client.ext.scale_guide.user_progressions.push((
                                        eid.clone(),
                                        name.clone(),
                                        chords.clone(),
                                    ));
                                }

                                eid
                            } else {
                                let existing_ids: std::collections::HashSet<&str> = s
                                    .client
                                    .ext
                                    .scale_guide
                                    .user_progressions
                                    .iter()
                                    .map(|(id, _, _)| id.as_str())
                                    .collect();
                                let mut n = existing_ids.len() + 1;
                                let mut new_id = format!("p{n}");

                                while existing_ids.contains(new_id.as_str()) {
                                    n += 1;
                                    new_id = format!("p{n}");
                                }

                                s.client.ext.scale_guide.user_progressions.push((
                                    new_id.clone(),
                                    name.clone(),
                                    chords.clone(),
                                ));
                                new_id
                            };

                            s.client.ext.scale_guide.progression = format!("u:{target_id}");
                            s.client.ext.scale_guide.progression_step = 0;
                            s.client.ext.scale_guide.progression_anchor_step = 0;
                            sg_commit(s);
                            s.proto.scale_guide_progression_action(json!({
                                "action": "save",
                                "progression": {
                                    "id": target_id,
                                    "name": name,
                                    "chords": chords,
                                }
                            }));
                        }

                        s.sg_custom_prog_edit_id = None;
                        s.sg_custom_prog_list.clear();
                        s.sg_custom_prog_name = crate::text_field::TextEdit::new("");
                        s.sg_custom_prog_chords = crate::text_field::TextEdit::new("");
                        s.sg_custom_prog_open = false;
                    },
                ))
                .children(edit_uid.map(|del_id| {
                    let del_name = s.sg_custom_prog_name.text.trim().to_string();
                    let shown_name = if del_name.is_empty() {
                        tr("common.myProgression").to_string()
                    } else {
                        del_name
                    };
                    skinned_button(
                        "sg/custom-prog-del",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("jam.deleteCurrent")),
                        None,
                        28.0,
                        10.5,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("jam.deleteCurrent"),
                                tr_args("common.deleteThisCannotBeUndone", &[("riffTitle", &shown_name)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteScaleProgression(del_id.clone()),
                            );
                        },
                    )
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_chord_token_handles_flat_degrees_and_qualities() {
        assert_eq!(format_custom_chord_token("I", ""), "I");
        assert_eq!(format_custom_chord_token("♭VII", ""), "♭VII");
        assert_eq!(format_custom_chord_token("♭III", "m"), "♭iii");
        assert_eq!(format_custom_chord_token("II", "m7"), "ii7");
        assert_eq!(format_custom_chord_token("VII", "m7b5"), "viiø7");
        assert_eq!(format_custom_chord_token("♭V", "dim7"), "♭v°7");
        assert_eq!(format_custom_chord_token("V", "7sus4"), "V7sus4");
    }
}
