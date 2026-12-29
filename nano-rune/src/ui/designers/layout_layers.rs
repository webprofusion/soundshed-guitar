//! The list of what is on a layout, front to back, to pick any of it from (`layersList.ts`).

use super::layout_drag::pick_key;
use super::*;
use crate::app_state::LayoutPick;
use rune::PointerPress;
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
            LayoutPick::StandardControls,
            tr("common.standardControls").to_string(),
            tr("common.controls"),
        )]
    } else {
        let params = draft_params(s);
        let kind = |c: &Value| match str_at(c, "/type") {
            _ if !layout_stage::panel_draws(s, str_at(c, "/paramKey")) => tr("common.missing"),
            _ if is_resource_control(c) => tr("common.slot"),
            "slider" => tr("common.slider"),
            "toggle" => tr("layouts.switch"),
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

pub(super) fn layer_key(pick: LayoutPick) -> String {
    format!("ld/layer/{}", pick_key(pick))
}

/// What is picked in words: its name and its kind.
pub(super) fn picked_name(s: &AppState, pick: LayoutPick) -> Option<(String, &'static str)> {
    layers(s)
        .into_iter()
        .flat_map(|(_, layers)| layers)
        .find(|l| l.pick == pick)
        .map(|l| (l.name, l.kind))
}

pub(super) fn build_layers(s: &AppState, theme: &Theme) -> El {
    let selected = s.layout_designer.selected;
    let line = |layer: &Layer| {
        let pick = layer.pick;
        let sel = pick == selected;
        let missing = layer.kind == tr("common.missing");
        let out = row()
            .key(layer_key(pick))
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
            .on_secondary_press(move |s: &mut AppState, at: PointerPress, _: &mut Tx| {
                open_element_menu(s, pick, [at.x, at.y]);
            })
            .child(
                text(layer.name.as_str())
                    .font(theme.ui_font(10.5, if sel { 700.0 } else { 500.0 }))
                    .color(theme.modal_text())
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(text(layer.kind).font(theme.ui_font(11.0, 500.0)).color(if missing {
                theme.warning()
            } else {
                theme.modal_text_muted()
            }));

        if missing {
            out.help(tr("layouts.thisEffectHasNoSuch"))
        } else {
            out
        }
    };
    let layout = Layer {
        pick: LayoutPick::Layout,
        name: tr("common.layout").to_string(),
        kind: tr("layouts.sizeTextFit"),
    };
    let mut out = col().w_full().gap(3.0).child(line(&layout));

    for (title, layers) in &layers(s) {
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
            .children(layers.iter().map(line));
    }

    out
}
