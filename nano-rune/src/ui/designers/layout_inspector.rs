//! The designer's properties panel for the layout itself
//! (`canvasProperties.ts`, `switchProperties.ts`, `shadowProperties.ts`).

use super::*;
use crate::app_state::{LayoutPick, LayoutTextCommit};
use serde_json::Value;
use std::rc::Rc;

pub(super) const FRAMES: Num = Num {
    min: 2.0,
    max: 1024.0,
    shown: 1.0,
    whole: true,
    optional: true,
};

/// The properties of what is picked.
pub(super) fn build_layout_inspector(s: &AppState, theme: &Theme) -> El {
    let p = Props::new(s, theme);
    let pick = s.layout_designer.selected;
    let ptr = pick_ptr(pick);

    if !on_layout(p.doc, pick) {
        return p.canvas();
    }

    match pick {
        LayoutPick::Layout => p.canvas(),
        LayoutPick::StandardControls => p.standard_controls(),
        LayoutPick::Control(_) => p.control(&ptr),
        LayoutPick::Label(_) => p.label(&ptr),
        LayoutPick::Overlay(_) => p.overlay(&ptr),
        LayoutPick::Background(_) => p.background(&ptr),
    }
}

impl Props<'_> {
    fn canvas(&self) -> El {
        col()
            .w_full()
            .gap(6.0)
            .child(
                row().w_full().pb(4.0).child(
                    self.button("size-preview", tr("layouts.previewAtPanelSize"), |s| {
                        s.layout_designer.size_preview = Some(layout_size_preview::LAPTOP);
                    })
                    .help(tr("layouts.seeTheLayoutAsThe")),
                ),
            )
            .child(self.size_and_grid())
            .child(self.container())
            .child(self.control_text())
            .child(
                self.group(
                    tr("layouts.knobs"),
                    std::iter::once(self.hint(tr_args("layouts.theImageEveryKnobIs", &[("isBackdrop", &"")])))
                        .chain(self.knob_image("/knobImage", "", tr("common.standard"))),
                ),
            )
            .child(self.switches())
            .child(self.shadows())
            .child(self.fit_to_panel())
            .children(self.compatibility())
            .children(self.images_in_layout())
    }

    fn size_and_grid(&self) -> El {
        let side = |axis: &'static str, at: usize, label: &str| {
            let range = if at == 0 {
                crate::layouts::LAYOUT_WIDTH_RANGE
            } else {
                crate::layouts::LAYOUT_HEIGHT_RANGE
            };
            let field = self.number_with(
                &format!("/dimensions/{axis}"),
                label,
                Some(canvas_size(self.doc)[at]),
                Num::range(f64::from(range.0), f64::from(range.1)),
                "",
                move |doc, v| set_dimension(doc, axis, v),
            );
            self.row(label, field)
        };
        let standard = bool_at(self.doc, "/useDefaultControls") == Some(true);
        let kinds = [
            ("placed", tr("layouts.placedOnTheLayout")),
            ("standard", tr("layouts.standardOnABackdrop")),
        ];
        self.group(
            tr("layouts.canvas"),
            [
                side("width", 0, tr("layouts.width")),
                side("height", 1, tr("layouts.height")),
                self.number_row(
                    tr("layouts.snapPx"),
                    "/gridSize",
                    Num::range(1.0, 64.0).whole().optional(),
                    None,
                    "8",
                )
                .help(tr("layouts.snapStepForDraggingAnd")),
                self.select(
                    "/useDefaultControls",
                    tr("common.controls"),
                    &kinds,
                    kinds[usize::from(standard)].0,
                    |s, v| {
                        let on = v == "standard";
                        edit(s, "", |doc| put(doc, "/useDefaultControls", Some(json!(on))));
                    },
                )
                .help(tr("layouts.useTheStandardControlsInstead")),
            ],
        )
    }

    /// What older versions of the app cannot draw of the layout, if there is anything.
    fn compatibility(&self) -> Option<El> {
        let newer = layout_requirements::newer_feature_names(self.doc);
        (!newer.is_empty()).then(|| {
            let words = tr_args("layouts.usesFeaturesOlderVersionsOf", &[("list", &newer.join(", "))]);
            self.group(tr("layouts.compatibility"), [self.hint(words)])
        })
    }

    fn container(&self) -> El {
        let themes = [
            ("", tr("layouts.inheritAppTheme")),
            ("dark", tr("layouts.dark")),
            ("light", tr("layouts.light")),
            ("classic", tr("layouts.classic")),
        ];
        let now = str_at(self.doc, "/containerTheme");
        self.group(
            tr("layouts.container"),
            [self
                .select("/containerTheme", tr("common.theme"), &themes, now, |s, v| {
                    let value = (!v.is_empty()).then(|| json!(v));
                    edit(s, "", |doc| put(doc, "/containerTheme", value));
                })
                .help(tr("layouts.overrideCssColourVariablesInside"))],
        )
    }

    fn control_text(&self) -> El {
        let size = Num::range(6.0, 96.0).optional();
        let own = Some(tr("common.theme"));
        self.group(
            tr("layouts.controlText"),
            [
                self.colour(tr("layouts.labelColor"), "/controlLabelColor", "#ffffff", own),
                self.colour(tr("layouts.valueColor"), "/controlValueColor", "#a0a0a0", own),
                self.number_row(tr("layouts.labelSize"), "/controlLabelFontSize", size, None, "10"),
                self.number_row(tr("layouts.valueSize"), "/controlValueFontSize", size, None, "9"),
                self.text_row(tr("layouts.font"), "/controlFontFamily", tr("layouts.themeFont")),
                self.number_row(
                    tr("layouts.labelWidth"),
                    "/controlLabelMaxWidth",
                    Num::range(16.0, 2048.0).optional(),
                    None,
                    "80",
                ),
            ],
        )
    }

    /// The rows of the knob image at `ptr`. `none` names the choice that draws none of its own, and
    /// `face_ptr` is the older single face an image starts from.
    pub(super) fn knob_image(&self, ptr: &str, face_ptr: &str, none: &str) -> Vec<El> {
        let modes = [
            ("", none),
            ("rotate", tr("layouts.turningFace")),
            ("filmstrip", tr("layouts.filmstrip")),
        ];
        let mode = str_at(self.doc, &format!("{ptr}/mode")).to_string();
        let (at, face) = (ptr.to_string(), face_ptr.to_string());
        let mut rows = vec![
            self.select(
                &format!("{ptr}/mode"),
                tr("layouts.imageKnob"),
                &modes,
                &mode,
                move |s, v| {
                    let sizes = s.client.ext.layout_images.clone();
                    let v = v.to_string();
                    edit(s, "", |doc| {
                        if v.is_empty() {
                            put(doc, &at, None);
                            return;
                        }

                        let first = str_at(doc, &face).to_string();

                        if doc.pointer(&format!("{at}/imageId")).is_none() {
                            put(doc, &format!("{at}/imageId"), Some(json!(first)));
                        }

                        put(doc, &format!("{at}/mode"), Some(json!(v)));

                        if v == "filmstrip" && doc.pointer(&format!("{at}/frames")).is_none() {
                            put(doc, &format!("{at}/frames"), Some(json!(64)));
                        }

                        fit_frames(doc, &at, &sizes);
                    });
                },
            )
            .help(tr("layouts.drawTheKnobFromImages")),
        ];

        if self.doc.pointer(ptr).is_none_or(Value::is_null) {
            return rows;
        }

        let strip = mode == "filmstrip";
        let at = ptr.to_string();
        rows.push(self.image(
            if strip {
                tr("layouts.framesImage")
            } else {
                tr("layouts.faceImage")
            },
            &format!("{ptr}/imageId"),
            str_at(self.doc, &format!("{ptr}/imageId")),
            "knob",
            Rc::new(move |s, id| {
                let sizes = s.client.ext.layout_images.clone();
                edit(s, "", |doc| {
                    put(doc, &format!("{at}/imageId"), Some(json!(id)));
                    fit_frames(doc, &at, &sizes);
                });
            }),
        ));

        if strip {
            let columns = Num::range(1.0, 1024.0).whole().optional();
            rows.push(self.number_row(tr("layouts.frames"), &format!("{ptr}/frames"), FRAMES, None, "64"));
            rows.push(self.number_row(tr("layouts.columns"), &format!("{ptr}/columns"), columns, None, "1"));
        } else {
            let angle = Num::range(-360.0, 360.0).whole().optional();
            rows.push(self.number_row(tr("layouts.minAngle"), &format!("{ptr}/minAngle"), angle, None, "-135"));
            rows.push(self.number_row(tr("layouts.maxAngle"), &format!("{ptr}/maxAngle"), angle, None, "135"));
            rows.push(self.switch_unless(tr("layouts.clipCircle"), &format!("{ptr}/clip"), true));
        }

        rows.push(self.image_at(tr("layouts.baseImage"), &format!("{ptr}/baseImageId"), "knob"));
        rows.push(self.image_at(tr("layouts.glareImage"), &format!("{ptr}/glareImageId"), "knob"));
        rows
    }

    /// The rows of the strip in the picture object at `owner`: its picture, then its frames.
    pub(super) fn strip(&self, label: &str, owner: &str, frames: u64, category: &'static str, help: &str) -> Vec<El> {
        let ptr = format!("{owner}/strip");
        let own = owner.to_string();
        let set: LayoutTextCommit = Rc::new(move |s, id| {
            let sizes = s.client.ext.layout_images.clone();
            edit(s, "", |doc| {
                let had = num_at(doc, &format!("{own}/strip/frames")).map_or(frames, |f| f as u64);
                let strip = (!id.is_empty()).then(|| strip_for(id, image_shape(&sizes, id), had));
                put_in_part(doc, &own, "strip", strip);

                if own == "/switchImage" {
                    drop_bare_switch(doc);
                }
            });
        });
        let id = str_at(self.doc, &format!("{ptr}/imageId"));
        let mut rows = vec![self.image(label, &ptr, id, category, set)];

        if !id.is_empty() {
            let (key, at) = (format!("{ptr}/frames"), ptr.clone());
            let now = num_at(self.doc, &key);
            let field = self.field(
                &field_key(&key),
                tr("layouts.stripFrames"),
                &now.map(|n| FRAMES.show(n)).unwrap_or_default(),
                "2",
                Rc::new(move |s, typed| {
                    let sizes = s.client.ext.layout_images.clone();

                    if let Ok(Some(n)) = FRAMES.read(typed) {
                        edit(s, "", |doc| {
                            let id = str_at(doc, &format!("{at}/imageId")).to_string();
                            put(doc, &at, Some(strip_for(&id, image_shape(&sizes, &id), n as u64)));
                        });
                    }
                }),
            );
            rows.push(self.row(tr("layouts.stripFrames"), field).help(help));
        }

        rows
    }

    fn switches(&self) -> El {
        let at = "/switchImage";
        let mut rows = vec![self.hint(tr_args("layouts.theSwitchEveryToggleIs", &[("isBackdrop", &"")]))];
        rows.push(self.image(
            tr("layouts.offImage"),
            "/switchImage/offImageId",
            str_at(self.doc, "/switchImage/offImageId"),
            "switch",
            Rc::new(|s, id| {
                let shape = image_shape(&s.client.ext.layout_images, id);
                edit(s, "", |doc| {
                    // The off picture sets the switch's shape.
                    put(
                        doc,
                        "/switchImage/aspect",
                        shape.map(|[w, h]| super::layout_serialization::num(h / w)),
                    );
                    set_switch(doc, "offImageId", (!id.is_empty()).then(|| json!(id)));
                });
            }),
        ));
        rows.push(self.image(
            tr("layouts.onImage"),
            "/switchImage/onImageId",
            str_at(self.doc, "/switchImage/onImageId"),
            "switch",
            Rc::new(|s, id| {
                edit(s, "", |doc| {
                    set_switch(doc, "onImageId", (!id.is_empty()).then(|| json!(id)));
                });
            }),
        ));
        rows.extend(self.strip(
            tr("layouts.switchStrip"),
            at,
            2,
            "switch",
            tr("layouts.framesInTheStripOff"),
        ));

        if self.doc.pointer(at).is_some() {
            let size = Num::range(8.0, 512.0).whole().optional();
            rows.push(
                self.number_row(tr("layouts.width"), "/switchImage/width", size, None, "36")
                    .help(tr("layouts.theSwitchsDrawnWidthPx")),
            );
            rows.push(
                self.number_row(
                    tr("layouts.height"),
                    "/switchImage/height",
                    size,
                    None,
                    tr("common.auto"),
                )
                .help(tr("layouts.theSwitchsDrawnHeightPx")),
            );
        }

        self.group(tr("layouts.switches"), rows)
    }

    fn shadows(&self) -> El {
        let at = "/controlShadow";
        let on = self.doc.pointer(at).is_some_and(Value::is_object);
        let mut rows = vec![
            self.hint(tr("layouts.eachKnobAndToggleStands")),
            self.switch(at, tr("layouts.castShadows"), on, move |s, on| {
                let light = json!({ "angle": 315, "elevation": 45, "softness": 0.4, "opacity": 0.5 });
                edit(s, "", |doc| put(doc, at, on.then_some(light)));
            })
            .help(tr("layouts.knobsAndTogglesCastShadows")),
        ];

        if on {
            let angle = num_at(self.doc, "/controlShadow/angle").unwrap_or(315.0).round();
            let (own, own_name) = (format!("{angle}"), format!("{angle}°"));
            let mut from = vec![
                ("0", tr("layouts.top")),
                ("45", tr("layouts.topRight")),
                ("90", tr("common.right")),
                ("135", tr("layouts.bottomRight")),
                ("180", tr("layouts.bottom")),
                ("225", tr("layouts.bottomLeft")),
                ("270", tr("common.left")),
                ("315", tr("layouts.topLeft")),
            ];

            if !from.iter().any(|f| f.0 == own) {
                from.push((&own, &own_name));
            }

            rows.push(
                self.select("/controlShadow/angle", tr("layouts.lightFrom"), &from, &own, |s, v| {
                    let v = v.parse::<f64>().unwrap_or(315.0);
                    edit(s, "", |doc| {
                        put(doc, "/controlShadow/angle", Some(super::layout_serialization::num(v)));
                    });
                })
                .help(tr("layouts.whereTheLightComesFrom")),
            );
            let percent = Num::range(0.0, 100.0).percent();
            let part = |label: &str, key: &str, num: Num, plain: f64, help: &str| {
                self.number_row(label, &format!("{at}/{key}"), num, Some(plain), "")
                    .help(help)
            };
            rows.push(part(
                tr("layouts.lightHeight"),
                "elevation",
                Num::range(15.0, 80.0),
                45.0,
                tr("layouts.howHighTheLightIs"),
            ));
            rows.push(part(
                tr("layouts.softness"),
                "softness",
                percent,
                0.4,
                tr("layouts.howBlurredTheShadowsAre"),
            ));
            rows.push(part(
                tr("layouts.darkness"),
                "opacity",
                percent,
                0.5,
                tr("layouts.howDarkTheShadowsAre"),
            ));
        }

        self.group(tr("layouts.shadows"), rows)
    }

    fn fit_to_panel(&self) -> El {
        let modes = [
            ("fit-width", tr("layouts.fitWidth")),
            ("fit", tr("layouts.fitWidthAndHeight")),
            ("fixed", tr("layouts.fixedSize")),
        ];
        let sides = [("centre", tr("layouts.centre")), ("start", tr("common.left"))];

        let mode = match str_at(self.doc, "/scaling/mode") {
            now @ ("fit" | "fixed") => now,
            _ => "fit-width",
        };

        let side = if str_at(self.doc, "/scaling/align") == "start" {
            "start"
        } else {
            "centre"
        };
        let scale = |label: &str, key: &'static str, min: f64, plain: &str, help: &str| {
            let ptr = format!("/scaling/{key}");
            let field = self.number_with(
                &ptr,
                label,
                num_at(self.doc, &ptr),
                Num::range(min, 8.0).optional(),
                plain,
                move |doc, v| put_in_part(doc, "/scaling", key, v.map(super::layout_serialization::num)),
            );
            self.row(label, field).help(help)
        };
        self.group(
            tr("layouts.fitToPanel"),
            [
                self.select("/scaling/mode", tr("common.mode"), &modes, mode, |s, v| {
                    let value = (v != "fit-width").then(|| json!(v));
                    edit(s, "", |doc| put_in_part(doc, "/scaling", "mode", value));
                })
                .help(tr("layouts.howTheLayoutIsSized")),
                scale(
                    tr("layouts.maxScale"),
                    "maxScale",
                    0.25,
                    "1",
                    tr("layouts.largestTheLayoutIsDrawn"),
                ),
                scale(
                    tr("layouts.minScale"),
                    "minScale",
                    0.0,
                    "0",
                    tr("layouts.smallestTheLayoutIsDrawn"),
                ),
                self.select("/scaling/align", tr("layouts.align"), &sides, side, |s, v| {
                    let value = (v == "start").then(|| json!(v));
                    edit(s, "", |doc| put_in_part(doc, "/scaling", "align", value));
                }),
            ],
        )
    }
}

/// Sets a picture of the layout's switch, which goes once it has none left.
fn set_switch(doc: &mut Value, key: &str, id: Option<Value>) {
    put(doc, &format!("/switchImage/{key}"), id);
    drop_bare_switch(doc);
}

fn drop_bare_switch(doc: &mut Value) {
    let pictures = ["offImageId", "onImageId", "strip"];

    if pictures
        .iter()
        .all(|k| doc.pointer(&format!("/switchImage/{k}")).is_none())
    {
        put(doc, "/switchImage", None);
    }
}
