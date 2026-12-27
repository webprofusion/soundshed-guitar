//! The designer's properties panel for the layout itself and for its backgrounds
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
    snap: false,
    optional: true,
};

/// The properties of what is picked.
pub(super) fn build_layout_inspector(s: &AppState, theme: &Theme) -> El {
    let p = Props::new(s, theme);
    let ptr = pick_ptr(s.layout_designer.selected);

    if p.doc.pointer(&ptr).is_none() {
        return p.canvas();
    }

    match s.layout_designer.selected {
        LayoutPick::Layout => p.canvas(),
        LayoutPick::Control(_) => p.control(&ptr),
        LayoutPick::Label(_) => p.label(&ptr),
        LayoutPick::Overlay(_) => p.overlay(&ptr),
        LayoutPick::Background(_) => p.background(&ptr),
    }
}

impl Props<'_> {
    fn canvas(&self) -> El {
        let backdrop = bool_at(self.doc, "/useDefaultControls") == Some(true);
        let mut out = col().w_full().gap(6.0);
        out = if backdrop {
            out.child(self.default_controls())
        } else {
            out.child(self.hint(tr("layouts.selectAControlLabelBackground")))
        };
        out.child(self.container())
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
            .child(
                self.group(
                    tr("layouts.grid"),
                    [self
                        .number_row(
                            tr("layouts.snapPx"),
                            "/gridSize",
                            Num::range(1.0, 64.0).whole().optional(),
                            None,
                            "8",
                        )
                        .help(tr("layouts.snapStepForDraggingAnd"))],
                ),
            )
            .child(
                self.group(
                    tr("common.preview"),
                    [row().w_full().child(
                        self.button("size-preview", tr("layouts.previewAtPanelSize"), |s| {
                            s.layout_designer.size_preview = Some(1);
                        })
                        .help(tr("layouts.seeTheLayoutAsThe")),
                    )],
                ),
            )
            .children(self.images_in_layout())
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

                    if let Ok(Some(n)) = FRAMES.read(&s.layout_designer.doc, typed) {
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

    /// What a layout keeps for the effect's standard controls, drawn on its backdrop.
    fn default_controls(&self) -> El {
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
                        area_json(size)
                    });
                    put(doc, "/defaultControlsArea", next);
                },
            );
            self.row(label, field).help(help)
        };
        let offset = Num::range(-4096.0, 4096.0).whole();
        let scale = Num::range(0.1, 100.0);
        let mut buttons = row().w_full().gap(5.0).child(
            self.button("area-fit", tr("layouts.fitToCanvas"), |s| {
                edit(s, "", |doc| {
                    let [w, h] = canvas_size(doc);
                    let off = |a: &str| num_at(doc, &format!("/defaultControlsOffset/{a}")).unwrap_or(0.0);
                    let size = [(w - 2.0 * off("x")).max(1.0), (h - 2.0 * off("y")).max(1.0)];
                    put(doc, "/defaultControlsArea", Some(area_json(size)));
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
                    tr("layouts.defaultControls"),
                    [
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
                    half("defaultControlsOffset", "x", tr("layouts.leftPx"), offset, 0.0),
                    half("defaultControlsOffset", "y", tr("layouts.topPx"), offset, 0.0),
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

    fn background(&self, at: &str) -> El {
        let kind = str_at(self.doc, &format!("{at}/type")).to_string();
        let layer = num_at(self.doc, &format!("{at}/layerIndex")).unwrap_or(0.0) as i64 + 1;
        let value = format!("{at}/value");
        let mut first = Vec::new();

        if kind == "image" {
            first.push(
                self.row(
                    tr("layouts.type"),
                    text(tr("common.image"))
                        .font(self.theme.ui_font(11.0, 500.0))
                        .color(self.theme.modal_text()),
                ),
            );
        } else {
            let kinds = [("color", tr("layouts.solidColor")), ("gradient", tr("common.gradient"))];
            let own = at.to_string();
            first.push(
                self.select(&format!("{at}/type"), tr("layouts.type"), &kinds, &kind, move |s, v| {
                    let value = if v == "gradient" {
                        DEFAULT_GRADIENT
                    } else {
                        DEFAULT_COLOUR
                    };
                    edit(s, "", |doc| {
                        // Picking the kind it already is keeps its colours.
                        if str_at(doc, &format!("{own}/type")) != v {
                            put(doc, &format!("{own}/type"), Some(json!(v)));
                            put(doc, &format!("{own}/value"), Some(json!(value)));
                        }
                    });
                }),
            );
            first.push(if kind == "gradient" {
                self.text_row(tr("common.gradient"), &value, tr("layouts.linearGradient"))
            } else {
                self.colour(tr("layouts.color"), &value, DEFAULT_COLOUR, None)
            });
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

    /// A slider over a fraction stored at `ptr`, with its percentage.
    pub(super) fn percent_slider(&self, label: &str, ptr: &str, [min, max]: [f64; 2], plain: f64) -> El {
        let now = num_at(self.doc, ptr).unwrap_or(plain);
        let part = |v: f64| ((v - min) / (max - min)) as f32;
        let at = ptr.to_string();
        let slider = h_slider(
            &field_key(ptr),
            self.theme,
            110.0,
            part(now),
            part(plain),
            move |s, n| {
                let v = ((min + f64::from(n) * (max - min)) * 100.0).round() / 100.0;
                edit(s, &format!("slide{at}"), |doc| {
                    put(doc, &at, Some(super::layout_serialization::num(v)));
                });
            },
        )
        .help(label);
        self.row(
            label,
            row().grow(1.0).gap(6.0).center_y().child(slider).child(
                text(format!("{:.0}%", now * 100.0))
                    .font(self.theme.ui_font(10.5, 600.0))
                    .color(self.theme.modal_text()),
            ),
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

/// The area the standard controls stay in, when it is one that can be used.
fn controls_area(doc: &Value) -> Option<[f64; 2]> {
    let size = |a: &str| num_at(doc, &format!("/defaultControlsArea/{a}")).filter(|v| *v > 0.0);
    Some([size("width")?, size("height")?])
}

fn area_json([w, h]: [f64; 2]) -> Value {
    json!({ "width": super::layout_serialization::num(w), "height": super::layout_serialization::num(h) })
}
