use super::*;

/// Multi-select Tags & Categories popover panel and active filter chips bar for Riff Library (A5-54).
pub(super) fn append_riff_tags_popover_and_chips(
    s: &AppState,
    theme: &Theme,
    tag_counts: &std::collections::BTreeMap<String, (String, bool, usize)>,
    sel_tags: &[String],
    mut tb: El,
) -> El {
    if s.jam_riff_tags_popover_open {
        let tq = s.jam_riff_tag_search.text.trim().to_lowercase();
        let mut chips = row().w_full().gap(6.0).flex_wrap().center_y();

        for (k, (label, is_cat, count)) in tag_counts {
            if !tq.is_empty() && !label.to_lowercase().contains(&tq) {
                continue;
            }

            let lbl_c = label.clone();
            let is_sel = s.jam_riff_selected_tags.iter().any(|x| x.eq_ignore_ascii_case(&lbl_c));
            let disp = if *is_cat {
                format!("{label} ({count})")
            } else {
                format!("#{label} ({count})")
            };
            chips = chips.child(
                row()
                    .key(format!("riff/tpop/{k}"))
                    .h(24.0)
                    .px(8.0)
                    .gap(5.0)
                    .center_y()
                    .radius(12.0)
                    .fill(if is_sel { theme.accent() } else { theme.input() })
                    .border(
                        1.0,
                        if is_sel {
                            theme.accent()
                        } else if *is_cat {
                            set_alpha(theme.accent(), 0.4)
                        } else {
                            theme.border()
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if let Some(existing) = s
                            .jam_riff_selected_tags
                            .iter()
                            .find(|x| x.eq_ignore_ascii_case(&lbl_c))
                            .cloned()
                        {
                            s.jam_riff_selected_tags.remove(&existing);
                        } else {
                            s.jam_riff_selected_tags.insert(lbl_c.clone());
                        }
                    })
                    .child(
                        text(disp)
                            .font(theme.ui_font(10.0, if is_sel { 700.0 } else { 500.0 }))
                            .color(if is_sel {
                                theme.on_accent()
                            } else if *is_cat {
                                theme.accent()
                            } else {
                                theme.text()
                            }),
                    ),
            );
        }

        tb = tb.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border_medium())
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
                                    text_input(&s.jam_riff_tag_search, theme.ui_font(11.0, 400.0))
                                        .single_line()
                                        .label(tr("library.findATag2"))
                                        .placeholder(tr("library.findATag"), theme.text_muted())
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.jam_riff_tag_search),
                                ),
                        )
                        .children((!sel_tags.is_empty()).then(|| {
                            skinned_button(
                                "riff/tpop-clr",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("common.clearAll")),
                                None,
                                24.0,
                                10.0,
                                false,
                                |s| s.jam_riff_selected_tags.clear(),
                            )
                        }))
                        .child(skinned_button(
                            "riff/tpop-close",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(24.0),
                            24.0,
                            11.0,
                            false,
                            |s| s.jam_riff_tags_popover_open = false,
                        )),
                )
                .child(if tag_counts.is_empty() {
                    text(tr("common.allTags"))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.text_muted())
                } else {
                    chips
                }),
        );
    }

    if !sel_tags.is_empty() {
        let mut active_row = row().w_full().gap(6.0).center_y().flex_wrap();

        for st in sel_tags {
            let st_c = st.clone();
            active_row = active_row.child(
                row()
                    .key(format!("riff/act-tag/{st}"))
                    .h(22.0)
                    .px(7.0)
                    .gap(5.0)
                    .center_y()
                    .radius(11.0)
                    .fill(theme.accent_tint())
                    .border(1.0, set_alpha(theme.accent(), 0.5))
                    .child(text(st.as_str()).font(theme.ui_font(10.0, 600.0)).color(theme.accent()))
                    .child(
                        el().size(13.0, 13.0)
                            .center()
                            .cursor(Cursor::Pointer)
                            .help(tr("common.remove"))
                            .on_press(move |s: &mut AppState| {
                                s.jam_riff_selected_tags.remove(&st_c);
                            })
                            .child(icon_el(&s.assets, "ui-close", 8.0, theme.accent())),
                    ),
            );
        }

        active_row = active_row.child(skinned_button(
            "riff/act-clr",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr("common.clearAll")),
            None,
            22.0,
            9.5,
            false,
            |s| s.jam_riff_selected_tags.clear(),
        ));
        tb = tb.child(active_row);
    }

    tb
}
