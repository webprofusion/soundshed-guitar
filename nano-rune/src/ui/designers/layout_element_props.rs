//! The designer's properties panel for a control, a text label and a rectangle
//! (`elementProperties.ts`, `controlImageProperties.ts`, `controlWidth.ts`).

use super::layout_drag::MIN_OVERLAY;
use super::*;
use serde_json::Value;
use std::rc::Rc;

/// The narrowest a resource selector is made.
pub(super) const MIN_RESOURCE_WIDTH: f64 = 120.0;

const SIDES: [&str; 2] = ["width", "height"];

const FONTS: [(&str, &str, &str); 8] = [
    ("Arial, sans-serif", "Arial", "arial"),
    ("'Helvetica Neue', Helvetica, sans-serif", "Helvetica", "helvetica"),
    ("'Segoe UI', Tahoma, sans-serif", "Segoe UI", "segoe"),
    ("Georgia, serif", "Georgia", "georgia"),
    ("'Times New Roman', Times, serif", "layouts.timesNewRoman", "times"),
    ("'Courier New', Courier, monospace", "Courier New", "courier"),
    ("Impact, sans-serif", "layouts.impact", "impact"),
    ("'Comic Sans MS', cursive", "layouts.comicSans", "comic"),
];

/// A resource selector's width held between the least it can be and the canvas's right edge.
pub(super) fn clamped_control_width(doc: &Value, ptr: &str, width: f64) -> f64 {
    let x = num_at(doc, &format!("{ptr}/position/x")).unwrap_or(0.0);
    let room = (canvas_size(doc)[0] - x).round().max(MIN_RESOURCE_WIDTH);
    width.round().clamp(MIN_RESOURCE_WIDTH, room)
}

/// Sets a control's width, or with none leaves it to the name; a stored height is kept.
pub(super) fn set_control_width(doc: &mut Value, ptr: &str, width: Option<f64>) {
    let height = num_at(doc, &format!("{ptr}/size/height")).unwrap_or(0.0);
    let size = width.map(|w| {
        json!({
            "width": super::layout_serialization::num(clamped_control_width(doc, ptr, w)),
            "height": super::layout_serialization::num(height),
        })
    });
    put(doc, &format!("{ptr}/size"), size);
}

impl Props<'_> {
    pub(super) fn control(&self, at: &str) -> El {
        let Some(control) = self.doc.pointer(at) else {
            return el();
        };
        let style = format!("{at}/style");
        let resource = is_resource_control(control);
        let params = draft_params(self.s);
        let key = str_at(control, "/paramKey");
        let binding = binding_name(self.s, &params, key);

        let kind = match str_at(control, "/type") {
            "" => "knob",
            kind => kind,
        };

        let known =
            params.iter().any(|p| p.key == key) || self.s.layout_designer.resource_slots.iter().any(|r| r.key == key);
        let kinds = [
            ("knob", tr("common.knob")),
            ("toggle", tr("common.toggle")),
            ("slider", tr("common.slider")),
        ];
        let plain = |words: &str| {
            text(words)
                .font(self.theme.ui_font(11.0, 500.0))
                .color(self.theme.modal_text())
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .truncate()
        };
        let first = self.group(
            tr("common.control"),
            [
                self.row(tr("layouts.binding"), plain(&binding)),
                if resource {
                    self.row(tr("layouts.type"), plain(tr("common.dropdown")))
                } else {
                    self.select_at(tr("layouts.type"), &format!("{at}/type"), &kinds, "knob")
                },
            ]
            .into_iter()
            .chain((!known).then(|| self.hint(tr("layouts.thisEffectHasNoSuch")))),
        );
        let mut out = col()
            .w_full()
            .gap(6.0)
            .child(first)
            .child(self.position())
            .child(self.control_label(at, &style, &binding, resource));

        if resource {
            out = out.child(self.control_width(at));
        }

        out = out.child(self.align());

        if !resource {
            if kind == "knob" {
                out = out.child(self.control_style(&style));
            }

            out = out.child(self.control_images(&style, kind));

            if kind != "slider" && self.doc.pointer("/controlShadow").is_some_and(Value::is_object) {
                out = out.child(
                    self.group(
                        tr("common.shadow"),
                        [self
                            .switch_unless(tr("layouts.castShadow"), &format!("{style}/castShadow"), true)
                            .help(tr("layouts.castAShadowFromThe"))],
                    ),
                );
            }
        }

        out.child(self.remove_button(tr("layouts.removeFromLayout")))
    }

    /// The label's settings, and the value's for a control that has one.
    fn control_label(&self, at: &str, style: &str, binding: &str, resource: bool) -> El {
        let sides = [
            ("top", tr("layouts.top")),
            ("bottom", tr("layouts.bottom")),
            ("left", tr("common.left")),
            ("right", tr("common.right")),
            ("none", tr("layouts.hidden")),
        ];
        let size = Num::range(6.0, 96.0).optional();
        let of_layout = |key: &str, plain: f64| format!("{}", num_at(self.doc, key).unwrap_or(plain));

        let all = match str_at(self.doc, "/controlLabelColor") {
            "" => "#ffffff",
            all => all,
        };

        let value_ink = match str_at(self.doc, "/controlValueColor") {
            "" => "#a0a0a0",
            all => all,
        };

        let label = [
            self.switch_at(tr("layouts.hideLabel"), &format!("{style}/hideLabel"), false),
            self.text_row(tr("layouts.override"), &format!("{at}/labelOverride"), binding),
            self.select_at(tr("common.position"), &format!("{style}/labelPosition"), &sides, "top"),
            self.colour(
                tr("layouts.color"),
                &format!("{style}/labelColor"),
                all,
                Some(tr("common.default")),
            ),
            self.number_row(
                tr("common.size"),
                &format!("{style}/labelFontSize"),
                size,
                None,
                &of_layout("/controlLabelFontSize", 10.0),
            )
            .help(tr("layouts.labelTextSizePxEmpty")),
        ];
        let value = || {
            [
                self.number_row(
                    tr("layouts.valueSize"),
                    &format!("{style}/valueFontSize"),
                    size,
                    None,
                    &of_layout("/controlValueFontSize", 9.0),
                )
                .help(tr("layouts.valueTextSizePxEmpty")),
                self.switch_at(tr("layouts.showValue"), &format!("{style}/showValue"), true),
                self.colour(
                    tr("layouts.valueColor"),
                    &format!("{style}/valueColor"),
                    value_ink,
                    Some(tr("common.default")),
                ),
            ]
        };
        self.group(
            tr("common.label"),
            label.into_iter().chain((!resource).then(value).into_iter().flatten()),
        )
    }

    fn control_width(&self, at: &str) -> El {
        let own = at.to_string();
        let ptr = format!("{at}/size/width");
        // An older layout may hold no more than a height here, which sets no width.
        let now = num_at(self.doc, &ptr).filter(|w| *w > 0.0);
        let field = self.number_with(
            &ptr,
            tr("layouts.width"),
            now,
            Num::range(MIN_RESOURCE_WIDTH, 4096.0).whole().optional(),
            tr("layouts.fitName"),
            move |doc, v| set_control_width(doc, &own, v),
        );
        self.group(
            tr("layouts.width"),
            [self
                .row(tr("layouts.width"), field)
                .help(tr("layouts.theRoomTheNameCan"))],
        )
    }

    fn control_style(&self, style: &str) -> El {
        let looks = [
            ("default", tr("common.default")),
            ("pedal", tr("common.pedal")),
            ("amp", tr("common.amp")),
            ("minimal", tr("layouts.minimal")),
            ("custom", tr("layouts.customImage")),
        ];
        let look = format!("{style}/knobStyle");
        let mut rows = vec![self.select_at(tr("layouts.knobStyle"), &look, &looks, "default")];

        if str_at(self.doc, &look) == "custom" {
            rows.push(self.image_at(tr("common.image"), &format!("{style}/knobImageId"), "knob"));
        }

        self.group(tr("common.style"), rows)
    }

    /// A picture of the pair at `{style}/{part}`, which goes with its last one.
    fn part_image(&self, label: &str, style: &str, part: &str, key: &'static str, category: &'static str) -> El {
        let owner = format!("{style}/{part}");
        let ptr = format!("{owner}/{key}");
        self.image(
            label,
            &ptr,
            str_at(self.doc, &ptr),
            category,
            Rc::new(move |s, id| {
                let value = (!id.is_empty()).then(|| json!(id));
                edit(s, "", |doc| put_in_part(doc, &owner, key, value));
            }),
        )
    }

    fn control_images(&self, style: &str, kind: &str) -> El {
        let size = |label: &str, key: &str, min: f64, max: f64, plain: &str| {
            let num = Num::range(min, max).whole().optional();
            self.number_row(label, &format!("{style}/{key}"), num, None, plain)
        };

        let rows = match kind {
            "toggle" => {
                let mut rows = vec![
                    size(tr("layouts.width"), "toggleWidth", 8.0, 512.0, "36"),
                    size(tr("layouts.height"), "toggleHeight", 8.0, 512.0, "20"),
                    self.part_image(tr("layouts.offImage"), style, "toggleImage", "offImageId", "switch"),
                    self.part_image(tr("layouts.onImage"), style, "toggleImage", "onImageId", "switch"),
                ];
                rows.extend(self.strip(
                    tr("layouts.switchStrip"),
                    &format!("{style}/toggleImage"),
                    2,
                    "switch",
                    tr("layouts.framesInTheStripOff"),
                ));
                rows
            }
            "slider" => {
                let mut rows = vec![
                    size(tr("common.length"), "sliderLength", 24.0, 2048.0, "80"),
                    self.part_image(
                        tr("layouts.trackImage"),
                        style,
                        "sliderImage",
                        "trackImageId",
                        "general",
                    ),
                    self.part_image(
                        tr("layouts.thumbImage"),
                        style,
                        "sliderImage",
                        "thumbImageId",
                        "general",
                    ),
                ];
                rows.extend(self.strip(
                    tr("layouts.sliderStrip"),
                    &format!("{style}/sliderImage"),
                    64,
                    "general",
                    tr("layouts.framesInTheStripFirst"),
                ));
                rows
            }
            _ => {
                let look = str_at(self.doc, &format!("{style}/knobStyle"));
                let takes_layouts =
                    self.doc.pointer("/knobImage").is_some_and(Value::is_object) && matches!(look, "" | "default");
                let none = tr(if takes_layouts {
                    "layouts.layoutsKnob"
                } else {
                    "common.none"
                });
                let mut rows = vec![
                    size(tr("layouts.diameter"), "knobDiameter", 16.0, 512.0, "38")
                        .help(tr("layouts.knobSizeInPxEmpty")),
                ];
                rows.extend(self.knob_image(&format!("{style}/knobImage"), &format!("{style}/knobImageId"), none));
                rows
            }
        };

        self.group(tr("layouts.imageSize"), rows)
    }

    pub(super) fn label(&self, at: &str) -> El {
        let words = format!("{at}/text");
        let own = words.clone();
        let content = self.field(
            &field_key(&words),
            tr("layouts.text"),
            str_at(self.doc, &words),
            tr("common.label"),
            Rc::new(move |s, typed| {
                let typed = if typed.trim().is_empty() {
                    tr("common.label")
                } else {
                    typed
                };
                edit(s, "", |doc| put(doc, &own, Some(json!(typed))));
            }),
        );
        let family = format!("{at}/fontFamily");
        let stored = str_at(self.doc, &family);
        let mut fonts: Vec<(&str, &str)> = vec![("", tr("common.default"))];
        fonts.extend(
            FONTS
                .iter()
                .map(|f| (f.0, if f.1.starts_with("layouts.") { tr(f.1) } else { f.1 })),
        );
        // A font named another way than the list's is still that font; one of its own is kept.
        let now = FONTS
            .iter()
            .find(|f| stored == f.0 || stored.to_lowercase().contains(f.2))
            .map_or(stored, |f| f.0);
        let own = family.clone();
        let font = self.select(&family, tr("layouts.font"), &fonts, now, move |s, v| {
            let value = (!v.is_empty()).then(|| json!(v));
            edit(s, "", |doc| put(doc, &own, value));
        });
        let own = family.clone();
        let own_font = self
            .row(
                "",
                self.field(
                    &field_key(&format!("{family}/typed")),
                    tr("layouts.font"),
                    stored,
                    tr("layouts.themeFont"),
                    Rc::new(move |s, typed| {
                        let value = (!typed.trim().is_empty()).then(|| json!(typed.trim()));
                        edit(s, "", |doc| put(doc, &own, value));
                    }),
                ),
            )
            .help(tr("layouts.theAppsInterOswaldSerif"));
        let weights = [
            ("normal", tr("layouts.normal")),
            ("600", tr("layouts.semibold")),
            ("bold", tr("layouts.bold")),
        ];
        // Written as a name or as a number.
        let weight = format!("{at}/fontWeight");
        let heavy = match self
            .doc
            .pointer(at)
            .map(|l| crate::layout_parse::parse_text_label(l).weight)
        {
            Some(w) if w >= 700.0 => "bold",
            Some(w) if w >= 600.0 => "600",
            _ => "normal",
        };
        let own = weight.clone();
        let weight = self.select(&weight, tr("layouts.weight"), &weights, heavy, move |s, v| {
            let v = json!(v);
            edit(s, "", |doc| put(doc, &own, Some(v)));
        });
        let sides = [
            ("left", tr("common.left")),
            ("center", tr("layouts.center")),
            ("right", tr("common.right")),
        ];
        col()
            .w_full()
            .gap(6.0)
            .child(self.group(tr("common.textLabel"), [self.row(tr("layouts.text"), content)]))
            .child(self.position())
            .child(self.group(
                tr("common.style"),
                [
                    font,
                    own_font,
                    self.number_row(
                        tr("layouts.fontSize"),
                        &format!("{at}/fontSize"),
                        Num::range(4.0, 200.0),
                        Some(14.0),
                        "",
                    ),
                    weight,
                    self.colour(tr("layouts.color"), &format!("{at}/color"), "#ffffff", None),
                    self.select_at(tr("layouts.align"), &format!("{at}/textAlign"), &sides, "center"),
                ],
            ))
            .child(self.align())
            .child(self.remove_button(tr("layouts.deleteLabel")))
    }

    pub(super) fn overlay(&self, at: &str) -> El {
        let style = format!("{at}/style");
        let shows = [
            ("always", tr("layouts.always")),
            ("enabled", tr("layouts.whenEnabled")),
            ("bypassed", tr("layouts.whenBypassed")),
        ];
        let side = |label: &str, axis: usize| {
            let own = at.to_string();
            let key = SIDES[axis];
            let ptr = format!("{at}/size/{key}");
            self.number_with(
                &ptr,
                label,
                Some(num_at(self.doc, &ptr).unwrap_or(MIN_OVERLAY)),
                Num::range(MIN_OVERLAY, 4096.0),
                "",
                move |doc, v| set_overlay_side(doc, &own, axis, v.unwrap_or(MIN_OVERLAY)),
            )
        };
        col()
            .w_full()
            .gap(6.0)
            .child(self.group(
                tr("layouts.rectangleOverlay"),
                [
                    self.select_at(
                        tr("layouts.visible"),
                        &format!("{style}/visibilityMode"),
                        &shows,
                        "always",
                    ),
                    self.toggles_bypass(&style),
                ],
            ))
            .child(self.position())
            .child(self.group(tr("common.size"), [self.pair(("W", side("W", 0)), ("H", side("H", 1)))]))
            .child(self.group(
                tr("layouts.appearance"),
                [
                    self.colour(tr("layouts.fill"), &format!("{style}/backgroundColor"), "#000000", None),
                    self.percent_slider(
                        tr("layouts.fillOpacity"),
                        &format!("{style}/backgroundOpacity"),
                        [0.0, 1.0],
                        0.25,
                    ),
                    self.colour(tr("layouts.border"), &format!("{style}/borderColor"), "#ffffff", None),
                    self.number_row(
                        tr("layouts.borderW"),
                        &format!("{style}/borderWidth"),
                        Num::range(0.0, 40.0),
                        Some(1.0),
                        "",
                    ),
                    self.number_row(
                        tr("layouts.radius"),
                        &format!("{style}/borderRadius"),
                        Num::range(0.0, 500.0),
                        Some(0.0),
                        "",
                    ),
                ],
            ))
            .child(self.align())
            .child(self.overlay_image(&style))
            .child(self.remove_button(tr("layouts.deleteRectangle")))
    }

    fn toggles_bypass(&self, style: &str) -> El {
        let ptr = format!("{style}/toggleBypassOnClick");
        let label = tr("layouts.toggleBypass");
        let on = bool_at(self.doc, &ptr).unwrap_or(false);
        let at = ptr.clone();
        let switch = toggle_switch(&field_key(&ptr), self.theme, on, false, move |s: &mut AppState| {
            commit_fields(s);
            edit(s, &at, |doc| put(doc, &at, Some(json!(!on))));
        });
        self.row(
            tr("layouts.onClick"),
            row().gap(7.0).center_y().child(switch.help(label).label(label)).child(
                text(label)
                    .font(self.theme.ui_font(10.5, 500.0))
                    .color(self.theme.modal_text()),
            ),
        )
    }

    fn overlay_image(&self, style: &str) -> El {
        let fits = [
            ("contain", tr("layouts.contain")),
            ("cover", tr("layouts.cover")),
            ("stretch", tr("layouts.stretch")),
        ];
        let (own, fit) = (style.to_string(), format!("{style}/imageFit"));

        let now = match str_at(self.doc, &fit) {
            now @ ("cover" | "stretch") => now,
            _ => "contain",
        };

        let ptr = format!("{style}/imageId");
        let picture = self.image(
            tr("common.image"),
            &ptr,
            str_at(self.doc, &ptr),
            "background",
            Rc::new(move |s, id| edit(s, "", |doc| set_overlay_image(doc, &own, id))),
        );
        let at = fit.clone();
        let fill = self.select(&fit, tr("layouts.fit"), &fits, now, move |s, v| {
            let value = (v != "contain").then(|| json!(v));
            edit(s, "", |doc| put(doc, &at, value));
        });
        self.group(tr("common.image"), [picture, fill])
    }
}

/// Gives a rectangle a side as long as it was typed, but no longer than reaches the canvas's edge.
fn set_overlay_side(doc: &mut Value, at: &str, axis: usize, v: f64) {
    let ptr = format!("{at}/size/{}", SIDES[axis]);
    let was = num_at(doc, &ptr).unwrap_or(MIN_OVERLAY);
    let from = num_at(doc, &format!("{at}/position/{}", ["x", "y"][axis])).unwrap_or(0.0);
    let room = (canvas_size(doc)[axis] - from).max(MIN_OVERLAY);
    // One that reaches past the edge already may stay so.
    let v = v.min(room.max(was));
    put(doc, &ptr, Some(super::layout_serialization::num(v)));
}

/// The first picture a rectangle gets clears its fill and border: an older app draws no picture,
/// and would show a grey box in its place.
fn set_overlay_image(doc: &mut Value, style: &str, id: &str) {
    let ptr = format!("{style}/imageId");

    if id.is_empty() {
        put(doc, &ptr, None);
        put(doc, &format!("{style}/imageFit"), None);
        return;
    }

    if str_at(doc, &ptr).is_empty() {
        put(doc, &format!("{style}/backgroundOpacity"), Some(json!(0)));
        put(doc, &format!("{style}/borderWidth"), Some(json!(0)));
    }

    put(doc, &ptr, Some(json!(id)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selectors_width_stays_on_the_canvas_and_keeps_its_height() {
        let mut doc = json!({
            "dimensions": { "width": 400, "height": 300 },
            "controls": [{ "position": { "x": 100, "y": 0 }, "size": { "width": 180, "height": 36 } }]
        });
        set_control_width(&mut doc, "/controls/0", Some(900.0));
        assert_eq!(doc["controls"][0]["size"], json!({ "width": 300, "height": 36 }));
        set_control_width(&mut doc, "/controls/0", Some(5.0));
        assert_eq!(doc["controls"][0]["size"]["width"], 120);
        set_control_width(&mut doc, "/controls/0", None);
        assert!(doc["controls"][0].get("size").is_none());
    }

    #[test]
    fn a_rectangles_typed_side_is_exact_and_stops_at_the_edge() {
        let mut doc = json!({
            "dimensions": { "width": 400, "height": 300 },
            "overlays": [{ "position": { "x": 100, "y": 0 }, "size": { "width": 50, "height": 500 } }]
        });
        set_overlay_side(&mut doc, "/overlays/0", 0, 77.0);
        assert_eq!(doc["overlays"][0]["size"]["width"], 77);
        set_overlay_side(&mut doc, "/overlays/0", 0, 900.0);
        assert_eq!(doc["overlays"][0]["size"]["width"], 300);
        set_overlay_side(&mut doc, "/overlays/0", 1, 450.0);
        assert_eq!(doc["overlays"][0]["size"]["height"], 450);
    }

    #[test]
    fn a_rectangles_first_picture_clears_its_box_and_a_second_does_not() {
        let mut doc = json!({ "overlays": [{ "style": { "backgroundOpacity": 0.5, "borderWidth": 2 } }] });
        set_overlay_image(&mut doc, "/overlays/0/style", "a");
        assert_eq!(
            doc["overlays"][0]["style"],
            json!({ "backgroundOpacity": 0, "borderWidth": 0, "imageId": "a" })
        );
        put(&mut doc, "/overlays/0/style/borderWidth", Some(json!(3)));
        put(&mut doc, "/overlays/0/style/imageFit", Some(json!("cover")));
        set_overlay_image(&mut doc, "/overlays/0/style", "b");
        assert_eq!(doc["overlays"][0]["style"]["borderWidth"], 3);
        set_overlay_image(&mut doc, "/overlays/0/style", "");
        assert_eq!(
            doc["overlays"][0]["style"],
            json!({ "backgroundOpacity": 0, "borderWidth": 3 })
        );
    }
}
