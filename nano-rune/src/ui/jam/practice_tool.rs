use super::*;
use crate::ui::scroll_bar::ScrollBar;

pub(super) fn build_practice_tool_section(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;

    use crate::app_state::PracticeTab;
    let sub_tab = |tab: PracticeTab, icon: &'static str, lbl: String| {
        let active = s.jam_practice_tab == tab;
        row()
            .key(format!("pt/sub/{}", tab.as_usize()))
            .role("tab")
            .focusable(true)
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { theme.input() })
            .border(1.0, if active { theme.accent() } else { theme.border() })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.finish_practice_loop_edit();
                s.jam_practice_tab = tab;
                s.sync_practice_tab_bounds();
            })
            .child(icon_el(
                &s.assets,
                icon,
                12.0,
                if active { theme.accent() } else { theme.text_muted() },
            ))
            .child(
                text(lbl)
                    .font(theme.ui_font(11.0, if active { 700.0 } else { 500.0 }))
                    .color(if active { theme.text() } else { theme.text_secondary() }),
            )
    };

    let sub_body = match s.jam_practice_tab {
        PracticeTab::Loops => practice_loops::build_practice_loops_tab(s, theme, pt),
        PracticeTab::Tablature => practice_tabs::build_practice_tablature_tab(s, theme, pt),
        PracticeTab::StemsAndBeat => practice_stems::build_practice_stems_tab(s, theme, pt),
        PracticeTab::Links => practice_tabs::build_practice_links_tab(s, theme),
    };

    let empty = s.practice_empty();
    let section = || {
        col()
            .w_full()
            .padding(12.0)
            .gap(10.0)
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border())
    };

    col()
        .key("pt/scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .scroll_with_bar(theme)
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            s.practice_tab_sync.scroll_viewport = Some(r);
            s.sync_practice_tab_bounds();
            tx.live_only();
        })
        .children((!empty || !crate::practice_projects::list(s).is_empty()).then(|| practice_project_bar(s, theme)))
        .child(
            section()
                .child(practice_wave::practice_waveform(s, theme))
                .children((!empty).then(|| practice_transport::transport_row(s, theme))),
        )
        .children((!empty).then(|| {
            section()
                .child({
                    let loops_lbl = if pt.saved_loops.is_empty() {
                        tr("common.loops").to_string()
                    } else {
                        tr_args("practice.loops2", &[("loopCount", &pt.saved_loops.len())])
                    };
                    let link_cnt = crate::practice_projects::selected_project_links(s).len();
                    let links_lbl = if link_cnt == 0 {
                        tr("common.links").to_string()
                    } else {
                        tr_args("practice.links", &[("linkCount", &link_cnt)])
                    };
                    row()
                        .gap(6.0)
                        .child(sub_tab(PracticeTab::Loops, "ui-loop-region", loops_lbl))
                        .child(sub_tab(
                            PracticeTab::Tablature,
                            "ui-tab-staff",
                            tr("common.tablature").to_string(),
                        ))
                        .child(sub_tab(
                            PracticeTab::StemsAndBeat,
                            "ui-stems",
                            tr("common.stemsBeat").to_string(),
                        ))
                        .child(sub_tab(PracticeTab::Links, "ui-link", links_lbl))
                })
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(sub_body)
        }))
}
