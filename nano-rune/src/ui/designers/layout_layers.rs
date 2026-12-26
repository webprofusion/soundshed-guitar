//! The list of what is on a layout, front to back, to pick any of it from (`layersList.ts`).

use super::layout_serialization::*;
use super::*;
use crate::app_state::LayoutPick;
use serde_json::Value;

struct Layer {
    pick: LayoutPick,
    name: String,
    kind: &'static str,
}

fn layers(s: &AppState) -> Vec<(&'static str, Vec<Layer>)> {
    let doc = &s.layout_designer.doc;
    let items = |key: &str| doc[key].as_array().map(Vec::as_slice).unwrap_or_default();
    let layer = |pick, name, kind| Layer { pick, name, kind };
    let labels = items("textLabels").iter().enumerate().map(|(i, l)| {
        let words = match str_at(l, "/text") {
            "" => tr("common.label"),
            words => words,
        };

        layer(LayoutPick::Label(i), words.to_string(), tr("layouts.text"))
    });
    let controls: Vec<Layer> = if bool_at(doc, "/useDefaultControls") == Some(true) {
        vec![layer(
            LayoutPick::Layout,
            tr("layouts.defaultControls2").to_string(),
            tr("common.layout"),
        )]
    } else {
        let params = draft_params(s);
        let kind = |c: &Value| match str_at(c, "/type") {
            _ if is_resource_control(c) => tr("common.dropdown"),
            "slider" => tr("common.slider"),
            "toggle" => tr("common.toggle"),
            _ => tr("common.knob"),
        };
        items("controls")
            .iter()
            .enumerate()
            .rev()
            .map(|(i, c)| layer(LayoutPick::Control(i), control_title(s, &params, c), kind(c)))
            .collect()
    };
    let overlays = items("overlays").iter().enumerate().map(|(i, o)| {
        let kind = if bool_at(o, "/style/toggleBypassOnClick") == Some(true) {
            tr("layouts.power")
        } else if !str_at(o, "/style/imageId").is_empty() {
            tr("common.image")
        } else {
            tr("common.shape")
        };
        layer(
            LayoutPick::Overlay(i),
            tr_args("layouts.rectangle", &[("index", &(i + 1))]),
            kind,
        )
    });
    let index = |b: &Value| num_at(b, "/layerIndex").unwrap_or(0.0) as i64;
    let mut backgrounds: Vec<(usize, &Value)> = items("backgrounds").iter().enumerate().collect();
    backgrounds.sort_by_key(|(_, b)| -index(b));
    let backgrounds = backgrounds.into_iter().map(|(i, b)| {
        let kind = match str_at(b, "/type") {
            "image" => tr("common.image"),
            "gradient" => tr("common.gradient"),
            _ => tr("layouts.colour"),
        };

        layer(
            LayoutPick::Background(i),
            tr_args("layouts.background2", &[("layerIndex", &(index(b) + 1))]),
            kind,
        )
    });
    vec![
        (tr("layouts.labels"), labels.rev().collect()),
        (tr("common.controls"), controls),
        (tr("layouts.rectangles"), overlays.rev().collect()),
        (tr("layouts.backgrounds"), backgrounds.collect()),
    ]
}

fn layer_key(pick: LayoutPick, group: usize) -> String {
    match pick {
        LayoutPick::Layout => format!("ld/layer/layout/{group}"),
        LayoutPick::Control(i) => format!("ld/layer/c/{i}"),
        LayoutPick::Label(i) => format!("ld/layer/l/{i}"),
        LayoutPick::Overlay(i) => format!("ld/layer/o/{i}"),
        LayoutPick::Background(i) => format!("ld/layer/b/{i}"),
    }
}

pub(super) fn build_layers(s: &AppState, theme: &Theme) -> El {
    let selected = s.layout_designer.selected;
    let line = |layer: &Layer, group: usize| {
        let pick = layer.pick;
        // "Default controls" stands for the layout but is not the row that shows it picked.
        let sel = pick == selected && (pick != LayoutPick::Layout || group == 0);
        row()
            .key(layer_key(pick, group))
            .role("button")
            .label(format!("{} {}", layer.name, layer.kind))
            .focusable(true)
            .w_full()
            .h(24.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .fill(if sel { theme.accent_tint() } else { theme.input() })
            .border(1.0, if sel { theme.accent() } else { theme.modal_border() })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| select(s, pick))
            .child(
                text(layer.name.as_str())
                    .font(theme.ui_font(10.5, if sel { 700.0 } else { 500.0 }))
                    .color(theme.modal_text())
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                text(layer.kind)
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.modal_text_muted()),
            )
    };
    let layout = Layer {
        pick: LayoutPick::Layout,
        name: tr("common.layout").to_string(),
        kind: tr("layouts.sizeTextFit"),
    };
    let mut out = col().w_full().gap(3.0).child(line(&layout, 0));

    for (g, (title, layers)) in layers(s).iter().enumerate() {
        if layers.is_empty() {
            continue;
        }

        out = out
            .child(
                text(*title)
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.modal_text_muted())
                    .mt(3.0),
            )
            .children(layers.iter().map(|l| line(l, g + 1)));
    }

    out
}
