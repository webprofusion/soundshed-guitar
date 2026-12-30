//! The layout designer's window. It fills the app: the toolbar, what can be added on the left, the
//! surface, and the layers above the properties on the right. A narrower window opens the Add list
//! from the toolbar, and the smallest has one panel at a time below the surface.

use super::layout_image_library::build_image_library;
use super::layout_layers::{build_layers, picked_name};
use super::layout_picker::build_layout_add;
use super::layout_save::build_thumbnail;
use super::layout_size_preview::build_size_preview;
use super::layout_toolbar::build_toolbar;
use super::*;
use crate::app_state::{LayoutPick, LayoutTab};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

const ADD_W: f32 = 200.0;
const PANEL_W: f32 = 292.0;
/// The one panel of a small window, where it is beside the surface.
const SIDE_PANEL_W: f32 = 260.0;
const ADD_CARD_W: f32 = 240.0;
const ADD_CARD_H: f32 = 420.0;
const PADDING: f32 = 10.0;
const GAP: f32 = 8.0;
/// The toolbar and the status line, for the room the surface has before it is first laid out.
const BARS_H: f32 = 76.0;

/// How the window is arranged for its width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Room {
    /// The Add list and the file actions are always there.
    Wide,
    Narrow,
    /// The surface, and one panel below it.
    Small,
}

fn room_of(width: f32) -> Room {
    if width >= 1100.0 {
        Room::Wide
    } else if width >= 720.0 {
        Room::Narrow
    } else {
        Room::Small
    }
}

pub(super) fn room_for(s: &AppState) -> Room {
    let [left, _, right, _] = area(s);
    room_of(if s.is_wide() { s.viewport[0] } else { right - left })
}

pub(super) fn is_small(s: &AppState) -> bool {
    room_for(s) == Room::Small
}

/// A phone on its side: the one panel is beside the surface, for below it neither has the height.
fn is_panel_beside(s: &AppState) -> bool {
    is_small(s) && s.is_short()
}

/// Its edges in the window: left, top, right and bottom. The navigation stays beside or over it in a
/// small window.
fn area(s: &AppState) -> [f32; 4] {
    let (left, top) = match (s.is_wide(), s.has_nav_rail()) {
        (true, _) => (0.0, 0.0),
        (false, true) => (61.0, 0.0),
        (false, false) => (0.0, 39.0),
    };

    [
        s.left_edge() + left,
        s.top_edge() + top,
        s.right_edge(),
        s.bottom_edge(),
    ]
}

/// Where the surface is about to be, so that a layout opens whole in its first frame.
pub(super) fn surface_guess(s: &AppState) -> [f32; 4] {
    let [left_edge, top_edge, right_edge, bottom_edge] = area(s);
    let (w, h) = (right_edge - left_edge, bottom_edge - top_edge);

    let (left, right) = match room_for(s) {
        Room::Wide => (ADD_W + GAP, PANEL_W + GAP),
        Room::Narrow => (0.0, PANEL_W + GAP),
        Room::Small if is_panel_beside(s) => (0.0, SIDE_PANEL_W + GAP),
        Room::Small => (0.0, 0.0),
    };

    let tall = h - PADDING * 2.0 - BARS_H;
    let tall = if is_small(s) && !is_panel_beside(s) {
        tall * 0.5
    } else {
        tall
    };
    [
        left_edge + PADDING + left,
        top_edge + PADDING + 36.0,
        (w - PADDING * 2.0 - left - right).max(1.0),
        tall.max(1.0),
    ]
}

pub fn build_layout_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.layout_designer.open {
        return el();
    }

    let ld = &*s.layout_designer;
    // A page is clear of the system's bars already.
    let [top, right, bottom, left] = if s.is_wide() { s.safe_area.get() } else { [0.0; 4] };
    let page = col()
        .key("ld/page")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pt(top + PADDING)
        .pr(right + PADDING)
        .pb(bottom + PADDING)
        .pl(left + PADDING)
        .gap(GAP)
        .fill(theme.modal_bg())
        .child(build_toolbar(s, theme))
        .children((!ld.save_error.is_empty()).then(|| save_error(theme, &ld.save_error)))
        .child(body(s, theme))
        .child(status_line(s, theme));

    el().key("ld/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(theme.modal_bg())
        // Nothing under the designer is pressed through it.
        .on_press(|_: &mut AppState| {})
        .children(build_thumbnail(s, theme))
        .child(page)
}

/// What the designer opens over itself, placed in the whole window.
pub fn layout_designer_overlays(s: &AppState, theme: &Theme) -> Vec<El> {
    [
        add_flyout(s, theme),
        build_size_preview(s, theme),
        build_image_library(s, theme),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn save_error(theme: &Theme, words: &str) -> El {
    el().key("ld/save-error")
        .w_full()
        .px(8.0)
        .py(5.0)
        .radius(6.0)
        .fill(set_alpha(theme.error(), 0.14))
        .border(1.0, theme.error())
        .child(
            text(words)
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.error())
                .w_full()
                .wrap(),
        )
}

fn heading(theme: &Theme, words: &str) -> El {
    text(words.to_uppercase())
        .font(theme.ui_font(11.0, 700.0).tracking(0.8))
        .color(theme.modal_text_muted())
}

fn panel(theme: &Theme) -> El {
    col()
        .min_h(0.0)
        .padding(8.0)
        .gap(6.0)
        .radius(8.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
}

/// Something that scrolls on its own, so that the surface never moves with it.
fn scrolled(theme: &Theme, key: &str, child: El) -> El {
    col()
        .key(key)
        .w_full()
        .min_h(0.0)
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(child)
}

fn body(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let surface = layout_viewport::build_surface(s, theme, layout_stage::build_layout_stage(s, theme));

    if is_small(s) {
        let beside = is_panel_beside(s);
        let out = if beside {
            row().child(col().grow(1.0).w(0.0).min_w(0.0).h_full().min_h(0.0).child(surface))
        } else {
            col().child(surface)
        }
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(GAP);

        if ld.preview {
            return out;
        }

        // The tabs stay where they are, whatever is under them.
        let shown = panel(theme).w_full().child(
            match ld.tab {
                LayoutTab::Properties => {
                    scrolled(theme, "ld/props", layout_inspector::build_layout_inspector(s, theme))
                }
                LayoutTab::Layers => scrolled(theme, "ld/layers", build_layers(s, theme)),
                LayoutTab::Add => scrolled(theme, "ld/rail", build_layout_add(s, theme)),
            }
            .grow(1.0),
        );
        return if beside {
            out.child(
                col()
                    .w(SIDE_PANEL_W)
                    .min_w(SIDE_PANEL_W)
                    .h_full()
                    .min_h(0.0)
                    .gap(GAP)
                    .child(tabs(s, theme))
                    .child(shown.grow(1.0)),
            )
        } else {
            out.child(tabs(s, theme))
                .child(shown.h((s.viewport[1] * 0.4).max(120.0)))
        };
    }

    let surface = col().grow(1.0).w(0.0).min_w(0.0).h_full().min_h(0.0).child(surface);
    let out = row().w_full().grow(1.0).min_h(0.0).gap(GAP);

    if ld.preview {
        return out.child(surface);
    }

    let add = (room_for(s) == Room::Wide).then(|| {
        panel(theme)
            .w(ADD_W)
            .min_w(ADD_W)
            .h_full()
            .child(heading(theme, tr("layouts.decoration")))
            .child(scrolled(theme, "ld/rail", build_layout_add(s, theme)).grow(1.0))
    });
    out.children(add).child(surface).child(
        panel(theme)
            .w(PANEL_W)
            .min_w(PANEL_W)
            .h_full()
            .child(heading(theme, tr("common.layers")))
            .child(scrolled(theme, "ld/layers", build_layers(s, theme)).max_h(s.viewport[1] * 0.28))
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(heading(theme, tr("common.properties")))
            .child(scrolled(theme, "ld/props", layout_inspector::build_layout_inspector(s, theme)).grow(1.0)),
    )
}

fn tabs(s: &AppState, theme: &Theme) -> El {
    let all = [
        (LayoutTab::Properties, "ld/tab/props", tr("common.properties")),
        (LayoutTab::Layers, "ld/tab/layers", tr("common.layers")),
        (LayoutTab::Add, "ld/tab/add", tr("common.add")),
    ];
    row().w_full().gap(6.0).children(all.map(|(tab, key, words)| {
        let look = if s.layout_designer.tab == tab {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        };
        skinned_button(
            key,
            theme,
            &s.assets,
            look,
            None,
            Some(words),
            None,
            30.0,
            11.0,
            false,
            move |s| {
                commit_fields(s);
                s.layout_designer.tab = tab;
                s.layout_designer.reveal = true;
            },
        )
        .grow(1.0)
    }))
}

/// The Add list over the designer, where the toolbar or a menu opened it.
fn add_flyout(s: &AppState, theme: &Theme) -> Option<El> {
    let [x, y] = s.layout_designer.add_at?;
    let h = s.fit_h(ADD_CARD_H);
    let card = panel(theme)
        .key("ld/add-card")
        .absolute(s.place_x(x, ADD_CARD_W), s.place_y(y, h))
        .w(ADD_CARD_W)
        .max_h(h)
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(heading(theme, tr("layouts.decoration")))
        .child(scrolled(theme, "ld/add-list", build_layout_add(s, theme)));
    Some(
        el().key("ld/add-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(|s: &mut AppState| s.layout_designer.add_at = None)
            .child(card),
    )
}

/// What is picked and what can be done with it, in a line.
fn status_words(s: &AppState) -> String {
    let ld = &*s.layout_designer;
    let keys = !is_small(s);

    if ld.preview {
        return tr(if layout_stage::previews_live(s) {
            "layouts.previewTheControlsPlayTheEffect"
        } else {
            "app.addThisEffectToThe"
        })
        .to_string();
    }

    let pick = ld.selected;
    let Some((name, kind)) = picked_name(s, pick) else {
        let [w, h] = canvas_size(&ld.doc);
        let size = tr_args("layouts.layoutSizeIs", &[("width", &w), ("height", &h)]);
        return if keys {
            tr_args("layouts.rightClickToAddDrag", &[("size", &size)])
        } else {
            size
        };
    };
    let mut out = format!("{kind}: {name}");

    if is_movable(pick) {
        let ([x, y], [w, h]) = (position(&ld.doc, pick), drawn_size(ld, &ld.doc, pick));
        out += &format!("  ·  x {x:.0}  y {y:.0}  ·  {w:.0}×{h:.0}");

        if keys {
            out += tr("layouts.arrowsNudgeShiftAGrid");
            out += match pick {
                LayoutPick::Control(_) => tr("layouts.deleteReturnsItToAdd"),
                LayoutPick::StandardControls => "",
                _ => tr("layouts.ctrlDDuplicates"),
            };
        }
    }

    out
}

fn status_line(s: &AppState, theme: &Theme) -> El {
    text(status_words(s))
        .key("ld/status")
        .font(theme.ui_font(11.0, 500.0))
        .color(theme.modal_text_muted())
        .w_full()
        .truncate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_arranged_by_its_width() {
        assert_eq!(room_of(1280.0), Room::Wide);
        assert_eq!(room_of(1099.0), Room::Narrow);
        assert_eq!(room_of(719.0), Room::Small);
    }

    #[test]
    fn the_status_line_says_what_is_picked_and_where() {
        let mut s = AppState::for_tests();
        s.viewport = [1280.0, 820.0];
        let doc = json!({
            "effectType": "fx", "dimensions": { "width": 400, "height": 300 },
            "overlays": [{ "id": "o", "position": { "x": 12, "y": 8 }, "size": { "width": 90, "height": 40 } }]
        });
        open_draft(&mut s, doc, "", false);
        assert!(status_words(&s).contains("400"));
        select(&mut s, LayoutPick::Overlay(0));
        let words = status_words(&s);
        assert!(words.contains("x 12  y 8") && words.contains("90×40"));
        s.viewport = [390.0, 844.0];
        assert!(!status_words(&s).contains(tr("layouts.ctrlDDuplicates")));
    }
}
