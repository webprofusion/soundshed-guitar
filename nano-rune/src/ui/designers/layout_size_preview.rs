//! The layout in effect panels of different sizes, over the designer.

use super::layout_stage::still_canvas;
use super::*;
use crate::layouts::compute_layout_scale;
use crate::ui::scroll_bar::ScrollBar;

/// The panel sizes a layout can be previewed at (`PREVIEW_PANELS`).
const PANELS: [(&str, f32, f32); 4] = [
    ("layouts.narrow", 360.0, 480.0),
    ("layouts.laptop", 760.0, 520.0),
    ("layouts.desktop", 1200.0, 700.0),
    ("layouts.large", 1800.0, 1000.0),
];
/// The size it opens at.
pub(super) const LAPTOP: usize = 1;

/// The layout in a panel of a chosen size, over the designer.
pub(super) fn build_size_preview(s: &AppState, theme: &Theme) -> Option<El> {
    let open = s.layout_designer.size_preview?.min(PANELS.len() - 1);
    let layout = parsed(&s.layout_designer);
    let (_, w, h) = PANELS[open];
    let landed = compute_layout_scale(layout.width, layout.height, w, h, &layout.scaling);
    let bar = |out: El| {
        out.children(PANELS.iter().enumerate().map(|(i, (name, w, h))| {
            skinned_button(
                &format!("ld/size/{i}"),
                theme,
                &s.assets,
                if i == open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(&format!("{} {w:.0} × {h:.0}", tr(name))),
                None,
                26.0,
                10.0,
                false,
                move |s| s.layout_designer.size_preview = Some(i),
            )
        }))
    };
    let drawn = still_canvas(s, &layout, landed.scale, theme);
    let mut line = row().w_full();

    if landed.centred {
        line = line.justify_center();
    }

    if landed.overflows {
        line = line.scroll_x();
    }

    let scale = format!("{:.0}", landed.scale * 100.0);
    let ratio = (s.layout_designer.pixel_ratio * 100.0).round() / 100.0;
    let report = tr_args(
        "layouts.drawnAtOnAScreen",
        &[("scale", &scale), ("pixelRatio", &ratio), ("count", &"")],
    );
    Some(
        col()
            .key("ld/size-preview")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .padding(16.0)
            .gap(12.0)
            .fill(theme.modal_bg())
            .on_press(|_: &mut AppState| {})
            .child(
                bar(row().w_full().gap(8.0).center_y().flex_wrap().child(
                    text(tr("layouts.previewAtPanelSize2"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                ))
                .child(
                    text(report)
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ld/size-x",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| s.layout_designer.size_preview = None,
                )),
            )
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .key("ld/size-scroll")
                    .scroll_with_bar(theme)
                    .child(
                        row().w_full().min_w(0.0).scroll_x().child(
                            col()
                                .size(w, h)
                                .fill(theme.surface())
                                .border(1.0, theme.modal_border())
                                .key("ld/size-stage")
                                .scroll_with_bar(theme)
                                .child(line.child(drawn)),
                        ),
                    ),
            ),
    )
}
