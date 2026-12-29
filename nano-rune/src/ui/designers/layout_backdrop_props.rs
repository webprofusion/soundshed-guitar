//! The designer's properties panel for the backgrounds, and for the effect's standard controls on
//! the layout's backdrop.

use super::*;
use serde_json::Value;
use std::rc::Rc;

impl Props<'_> {
    /// What a layout keeps for the effect's standard controls, drawn on its backdrop.
    pub(super) fn standard_controls(&self) -> El {
        // Written whole, as both halves have to be there.
        let half = |part: &'static str, axis: &'static str, label: &str, num: Num, plain: f64| {
            let ptr = format!("/{part}/{axis}");
            let now = num_at(self.doc, &ptr).unwrap_or(plain);
            let field = self.number_with(&ptr, label, Some(now), num, "", move |doc, v| {
                let part_of = |a: &str| num_at(doc, &format!("/{part}/{a}")).unwrap_or(plain);
                let (mut x, mut y) = (part_of("x"), part_of("y"));
                *(if axis == "x" { &mut x } else { &mut y }) = v.unwrap_or(plain);
                put(doc, &format!("/{part}"), Some(point(x, y)));
            });
            self.row(label, field)
        };
        let area = controls_area(self.doc);
        let side = |axis: &'static str, i: usize, label: &str, plain: &str, help: &str| {
            let field = self.number_with(
                &format!("/defaultControlsArea/{axis}"),
                label,
                area.map(|a| a[i]),
                Num::range(1.0, 4096.0).whole().optional(),
                plain,
                move |doc, v| {
                    let next = v.map(|v| {
                        let mut size = controls_area(doc).unwrap_or_else(|| {
                            // One size alone takes the other from the canvas, out to its edge.
                            let [w, h] = canvas_size(doc);
                            let off = |a: &str| num_at(doc, &format!("/defaultControlsOffset/{a}")).unwrap_or(0.0);
                            [(w - off("x")).max(1.0), (h - off("y")).max(1.0)]
                        });
                        size[i] = v;
                        size_json(size)
                    });
                    put(doc, "/defaultControlsArea", next);
                },
            );
            self.row(label, field).help(help)
        };
        let scale = Num::range(0.1, 3.0);
        let mut buttons = row().w_full().gap(5.0).child(
            self.button("area-fit", tr("layouts.fitToCanvas"), |s| {
                edit(s, "", |doc| {
                    let [w, h] = canvas_size(doc);
                    let off = |a: &str| num_at(doc, &format!("/defaultControlsOffset/{a}")).unwrap_or(0.0);
                    let size = [(w - 2.0 * off("x")).max(1.0), (h - 2.0 * off("y")).max(1.0)];
                    put(doc, "/defaultControlsArea", Some(size_json(size)));
                });
            })
            .help(tr("layouts.sizeTheBoxToThe")),
        );

        if area.is_some() {
            buttons = buttons.child(
                self.button("area-clear", tr("common.clear"), |s| {
                    edit(s, "", |doc| put(doc, "/defaultControlsArea", None));
                })
                .help(tr("layouts.letTheControlsWrapAt")),
            );
        }

        col()
            .w_full()
            .gap(6.0)
            .child(
                self.group(
                    tr("common.standardControls"),
                    [
                        self.hint(tr("layouts.drawnByTheEffectPage")),
                        self.switch_unless(tr("layouts.mainTabOnly"), "/defaultControlsMainOnly", false)
                            .help(tr("layouts.showOnlyTheMainTabs")),
                        self.switch_unless(tr("layouts.groupPanels"), "/defaultControlsPanels", true)
                            .help(tr("layouts.drawEachGroupsHeadingAnd")),
                    ],
                ),
            )
            .child(self.group(
                tr("layouts.defaultControlsPosition"),
                [
                    self.row(tr("layouts.leftPx"), self.place(0, tr("layouts.leftPx"))),
                    self.row(tr("layouts.topPx"), self.place(1, tr("layouts.topPx"))),
                    self.hint(tr("layouts.theBoxTheControlsStay")),
                    side(
                        "width",
                        0,
                        tr("layouts.widthPx"),
                        tr("layouts.canvas"),
                        tr("layouts.widthOfTheBoxThe"),
                    ),
                    side(
                        "height",
                        1,
                        tr("layouts.heightPx"),
                        tr("common.any"),
                        tr("layouts.heightTheControlsShrinkTo"),
                    ),
                    buttons,
                ],
            ))
            .child(self.align())
            .child(
                self.group(
                    tr("layouts.defaultControlsScale"),
                    [
                        half("defaultControlsScale", "x", tr("layouts.scaleX"), scale, 1.0),
                        half("defaultControlsScale", "y", tr("layouts.scaleY"), scale, 1.0),
                        row()
                            .w_full()
                            .child(self.button("scale-reset", tr("layouts.resetTo11"), |s| {
                                edit(s, "", |doc| put(doc, "/defaultControlsScale", Some(point(1.0, 1.0))));
                            })),
                    ],
                ),
            )
    }

    pub(super) fn background(&self, at: &str) -> El {
        let kind = str_at(self.doc, &format!("{at}/type")).to_string();
        let layer = num_at(self.doc, &format!("{at}/layerIndex")).unwrap_or(0.0) as i64 + 1;
        let value = format!("{at}/value");
        let kinds = [
            ("color", tr("layouts.solidColor")),
            ("gradient", tr("common.gradient")),
            ("image", tr("common.image")),
        ];
        let own = at.to_string();
        let mut first = vec![
            self.select(&format!("{at}/type"), tr("layouts.type"), &kinds, &kind, move |s, v| {
                set_background_type(s, &own, v);
            }),
        ];

        match kind.as_str() {
            "gradient" => first.push(self.text_row(tr("common.gradient"), &value, tr("layouts.linearGradient"))),
            "image" => {}
            _ => first.push(self.colour(tr("layouts.color"), &value, DEFAULT_COLOUR, None)),
        }

        let mut out = col()
            .w_full()
            .gap(6.0)
            .child(self.group(&tr_args("layouts.backgroundLayer", &[("layerIndex", &layer)]), first));

        if kind == "image" {
            let own = at.to_string();
            out = out
                .child(self.group(
                    tr("layouts.imageSource"),
                    [self.image(
                        tr("common.image"),
                        &value,
                        str_at(self.doc, &value),
                        "background",
                        Rc::new(move |s, id| {
                            // A background without a picture is no background: Remove takes it away.
                            if !id.is_empty() {
                                edit(s, "", |doc| put(doc, &format!("{own}/value"), Some(json!(id))));
                            }
                        }),
                    )],
                ))
                .child(self.background_size(at));
        }

        out.child(self.group(
            tr("layouts.appearance"),
            [self.percent_slider(tr("layouts.opacity"), &format!("{at}/opacity"), [0.0, 1.0], 1.0)],
        ))
        .child(self.remove_button(tr("layouts.removeBackground")))
    }

    fn background_size(&self, at: &str) -> El {
        let modes = [
            ("cover", tr("layouts.cover")),
            ("contain", tr("layouts.contain")),
            ("stretch", tr("layouts.stretch")),
            ("tile", tr("layouts.tile")),
            ("custom", tr("layouts.customScale")),
        ];
        let size = format!("{at}/size");
        let own = at.to_string();

        let now = match str_at(self.doc, &size) {
            "" => "contain",
            now => now,
        };

        let mut rows = vec![self.select(&size, tr("layouts.sizeMode"), &modes, now, move |s, v| {
            edit(s, "", |doc| {
                put(doc, &format!("{own}/size"), Some(json!(v)));
                let scale = format!("{own}/scale");

                if v == "custom" && doc.pointer(&scale).is_none() {
                    put(doc, &scale, Some(json!(1)));
                }
            });
        })];

        if now == "custom" {
            rows.push(self.percent_slider(tr("common.scale"), &format!("{at}/scale"), [0.1, 3.0], 1.0));
        }

        let offset = Num::range(-8192.0, 8192.0).whole();
        rows.push(self.number_row(tr("layouts.offsetX"), &format!("{at}/offsetX"), offset, Some(0.0), ""));
        rows.push(self.number_row(tr("layouts.offsetY"), &format!("{at}/offsetY"), offset, Some(0.0), ""));
        self.group(tr("layouts.sizePosition"), rows)
    }
}

/// Changes what a background is. What it had as the kind it was is kept, for changing it back; a
/// picture it never had is chosen first.
fn set_background_type(s: &mut AppState, at: &str, to: &str) {
    let ld = &mut *s.layout_designer;
    let part = |key: &str| str_at(&ld.doc, &format!("{at}/{key}")).to_string();
    let (was, value) = (part("type"), part("value"));
    let layer = num_at(&ld.doc, &format!("{at}/layerIndex")).unwrap_or(0.0) as i64;

    if was == to {
        return;
    }

    let kept = ld.background_was.get(&(layer, to.to_string())).cloned();
    ld.background_was.insert((layer, was), json!(value));
    let own = at.to_string();
    let set = move |s: &mut AppState, to: &str, value: Value| {
        edit(s, "", |doc| {
            put(doc, &format!("{own}/type"), Some(json!(to)));
            put(doc, &format!("{own}/value"), Some(value));
        });
    };

    match (kept, to) {
        (Some(value), _) => set(s, to, value),
        (None, "gradient") => set(s, to, json!(DEFAULT_GRADIENT)),
        (None, "image") => {
            let apply = Rc::new(move |s: &mut AppState, id: &str| {
                if !id.is_empty() {
                    set(s, "image", json!(id));
                }
            });
            layout_image_library::open_library(s, "", "background", apply);
        }
        _ => set(s, to, json!(DEFAULT_COLOUR)),
    }
}

/// The area the standard controls stay in, when it is one that can be used.
pub(super) fn controls_area(doc: &Value) -> Option<[f64; 2]> {
    let size = |a: &str| num_at(doc, &format!("/defaultControlsArea/{a}")).filter(|v| *v > 0.0);
    Some([size("width")?, size("height")?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_changed_and_back_has_what_it_had() {
        let mut s = AppState::for_tests();
        s.layout_designer.doc = json!({
            "backgrounds": [{ "layerIndex": 0, "type": "color", "value": "#123456", "opacity": 0.5 }]
        });
        let value = |s: &AppState| s.layout_designer.doc["backgrounds"][0]["value"].clone();
        set_background_type(&mut s, "/backgrounds/0", "gradient");
        assert_eq!(value(&s), DEFAULT_GRADIENT);
        // A picture is chosen before anything changes.
        set_background_type(&mut s, "/backgrounds/0", "image");
        assert_eq!(value(&s), DEFAULT_GRADIENT);
        let pick = s.layout_designer.image_pick.take().unwrap();
        (pick.apply)(&mut s, "art");
        assert_eq!(value(&s), "art");
        set_background_type(&mut s, "/backgrounds/0", "color");
        assert_eq!(value(&s), "#123456");
        set_background_type(&mut s, "/backgrounds/0", "image");
        assert_eq!(value(&s), "art");
        assert_eq!(s.layout_designer.doc["backgrounds"][0]["opacity"], 0.5);
    }
}
