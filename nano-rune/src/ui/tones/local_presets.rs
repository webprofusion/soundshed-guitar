use super::*;
use crate::ui::presets::{Place, folders_and_presets, preset_list, search_box, source_chips, tags_and_sort};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

/// Your Presets: the library under the preset name at the size of the page, with the setlist beside it.
pub(super) fn build_your_presets_tab(s: &AppState, theme: &Theme) -> El {
    if s.is_phone() {
        return on_a_phone(s, theme);
    }

    let on = Place::page(theme);
    let narrow = s.is_narrow();
    let beside = s.viewport[0] >= 900.0;
    let setlist_w = 310.0;
    let in_folder = s.chooser_folder_presets().len();
    let found = s.chooser_presets().len();
    let count = if found == in_folder {
        tr_args("mixer.presets", &[("count", &found)])
    } else {
        tr_args("tones.ofPresets", &[("count", &found), ("inFolderCount", &in_folder)])
    };
    let toolbar = fit_row(s, "tl/toolbar", || {
        row()
            .gap(8.0)
            .center_y()
            .child(search_box(s, theme, on).w(0.0).grow(1.0).min_w(140.0).max_w(300.0))
            .child(source_chips(s, theme, on))
            .child(spacer())
            .child(
                text(count)
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_secondary()),
            )
            .child(setlist_toggle(s, theme))
    });
    let taken = if s.is_wide() || s.is_portrait_stack() {
        0.0
    } else {
        61.0
    } + if s.tones_local_setlist_open && beside {
        setlist_w + 1.0
    } else {
        0.0
    } + 28.0;
    let (lists, _) = folders_and_presets(s, theme, on, s.viewport[0] - taken, narrow);
    let page = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(toolbar)
        .child(tags_and_sort(s, theme, on))
        .child(lists);
    let mut root_row = row().w_full().grow(1.0).min_h(110.0).clip_rounded(0.0).child(page);

    if s.tones_local_setlist_open && beside {
        root_row = root_row.child(el().w(1.0).h_full().fill(theme.border())).child(
            col()
                .w(setlist_w)
                .h_full()
                .min_h(0.0)
                .clip_rounded(0.0)
                .padding(12.0)
                .child(setlist::build_setlist_bank_view(s, theme, true)),
        );
    } else if s.tones_local_setlist_open {
        let sl_h = (s.viewport[1] * 0.40).clamp(120.0, 220.0);
        let close_btn = skinned_button(
            "tl/sl-close",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-close"),
            None,
            Some(24.0),
            24.0,
            11.0,
            false,
            |s| {
                s.tones_local_setlist_open = false;
                s.proto
                    .set_app_setting(&mut s.client, app_config::TONES_LOCAL_SETLIST_PANEL, json!(false));
            },
        )
        .help(tr("common.close"));
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(root_row)
            .child(el().w_full().h(1.0).fill(theme.border()))
            .child(
                col()
                    .key("tl/sl-scroll")
                    .w_full()
                    .h(sl_h)
                    .min_h(0.0)
                    .clip_rounded(0.0)
                    .padding(8.0)
                    .pr(SCROLL_BAR_W)
                    .fill(theme.surface())
                    .scroll_with_bar(theme)
                    .child(setlist::build_setlist_bank_view_with_close(s, theme, close_btn)),
            );
    }

    root_row
}

/// The list alone under its bar: the folders and the filters open from there. The setlist comes up
/// beside it, or under it in a window held upright.
fn on_a_phone(s: &AppState, theme: &Theme) -> El {
    let upright = s.is_narrow();
    let width = s.compact_strip_width() - 20.0;
    let setlist_w = if s.phone_setlist_open && !upright { 250.0 } else { 0.0 };
    let list = col()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .pl(10.0)
        .pr(4.0)
        .py(4.0)
        .child(preset_list(s, theme, Place::page(theme), width - setlist_w));
    let setlist = s.phone_setlist_open.then(|| {
        col()
            .key("tl/sl-scroll")
            .min_h(0.0)
            .padding(8.0)
            .pr(SCROLL_BAR_W)
            .fill(theme.surface())
            .scroll_with_bar(theme)
            .child(setlist::build_setlist_bank_view(s, theme, true))
    });
    let both = if upright {
        col()
            .child(list.w_full())
            .children(setlist.map(|p| p.w_full().h((s.viewport[1] * 0.4).min(260.0))))
    } else {
        row()
            .child(list.h_full())
            .children(setlist.map(|p| p.w(setlist_w).h_full()))
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(phone::presets_bar(s, theme))
        .child(both.w_full().grow(1.0).min_h(0.0))
}

fn setlist_toggle(s: &AppState, theme: &Theme) -> El {
    skinned_button(
        "tl/sl-toggle",
        theme,
        &s.assets,
        if s.tones_local_setlist_open {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        },
        Some("ui-pads"),
        Some(tr("common.setlist")),
        None,
        30.0,
        11.0,
        false,
        |s| {
            s.tones_local_setlist_open = !s.tones_local_setlist_open;
            s.proto.set_app_setting(
                &mut s.client,
                app_config::TONES_LOCAL_SETLIST_PANEL,
                json!(s.tones_local_setlist_open),
            );
        },
    )
    .help(tr("tones.showTheSetlistBuilder"))
}

// ── Tab 2: TONE3000 Browser (`tones_t3k.rs`) ───────────────────────────────────

// ── Tab 3: Library — Models & IRs (`tones-models.html`) ────────────────────────
