//! The rows the layout designer's properties panel is built from. Each edits one field of the
//! layout's JSON: a typed one when it is left, a picked one at once.

use super::*;
use crate::app_state::{DropdownItem, LayoutField, LayoutImagePick, LayoutTextCommit};
use crate::theme::{color_to_argb, hsl_to_color, parse_css_color};
use crate::ui::widgets::dropdown;
use rune::SurfaceFit;
use serde_json::Value;
use std::rc::Rc;

/// The panel's width inside its padding.
pub(super) const PROPS_W: f32 = 264.0;
const LABEL_W: f32 = 92.0;
const ROW_H: f32 = 26.0;

pub(super) struct Props<'a> {
    pub s: &'a AppState,
    pub theme: &'a Theme,
    /// The document as it is drawn.
    pub doc: &'a Value,
}

/// A number field: its range, and how it is shown.
#[derive(Clone, Copy)]
pub(super) struct Num {
    pub min: f64,
    pub max: f64,
    /// Shown as this many times what is stored: 100 for a percentage.
    pub shown: f64,
    pub whole: bool,
    /// Placed on the layout's grid.
    pub snap: bool,
    /// Emptying it removes the field; else it goes back to what it was.
    pub optional: bool,
}

impl Num {
    pub fn range(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            shown: 1.0,
            whole: false,
            snap: false,
            optional: false,
        }
    }
    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }
    pub fn snap(mut self) -> Self {
        self.snap = true;
        self
    }
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
    pub fn percent(mut self) -> Self {
        self.shown = 100.0;
        self.whole = true;
        self
    }

    /// What typing `text` stores: `Err` leaves the field, `Ok(None)` removes it.
    pub fn read(&self, doc: &Value, text: &str) -> Result<Option<f64>, ()> {
        let text = text.trim();

        if text.is_empty() && self.optional {
            return Ok(None);
        }

        let v = crate::ui::widgets::parse_typed_number(text).ok_or(())?;
        let v = if self.whole { v.round() } else { v }.clamp(self.min, self.max);
        let v = if self.snap { snap(doc, v).max(self.min) } else { v };
        Ok(Some(v / self.shown))
    }

    pub fn show(&self, stored: f64) -> String {
        let v = ((stored * self.shown) * 100.0).round() / 100.0;
        format!("{v}")
    }
}

impl<'a> Props<'a> {
    pub fn new(s: &'a AppState, theme: &'a Theme) -> Self {
        Self {
            s,
            theme,
            doc: &s.layout_designer.doc,
        }
    }

    pub fn group(&self, title: &str, rows: impl IntoIterator<Item = El>) -> El {
        col()
            .w_full()
            .gap(5.0)
            .pb(8.0)
            .child(
                text(title.to_uppercase())
                    .font(self.theme.ui_font(11.0, 700.0).tracking(0.6))
                    .color(self.theme.modal_text_muted()),
            )
            .children(rows)
    }

    pub fn hint(&self, words: impl Into<String>) -> El {
        text(words.into())
            .font(self.theme.ui_font(10.0, 400.0))
            .color(self.theme.modal_text_muted())
            .w_full()
            .wrap()
    }

    pub fn row(&self, label: &str, control: El) -> El {
        row()
            .w_full()
            .min_h(ROW_H)
            .gap(6.0)
            .center_y()
            .child(
                text(label)
                    .font(self.theme.ui_font(10.5, 500.0))
                    .color(self.theme.modal_text_secondary())
                    .w(LABEL_W),
            )
            .child(control)
    }

    /// A text field that calls `commit` with what was typed when it is left or Enter is pressed.
    pub fn field(&self, key: &str, label: &str, now: &str, placeholder: &str, commit: LayoutTextCommit) -> El {
        let open = self
            .s
            .layout_designer
            .fields
            .get(key)
            .filter(|f| f.edit.focused || f.edit.text != f.was);
        let shown = open.map_or_else(|| TextEdit::new(now), |f| f.edit.clone());
        let (theme, id, on_blur, was) = (self.theme, key.to_string(), key.to_string(), now.to_string());
        row()
            .grow(1.0)
            .min_w(0.0)
            .h(ROW_H)
            .px(7.0)
            .center_y()
            .radius(5.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .child(
                text_input(&shown, theme.ui_font(11.0, 500.0))
                    .key(key)
                    .single_line()
                    .label(label)
                    .help(label)
                    .placeholder(placeholder, theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(move |s: &mut AppState| {
                        let fields = &mut s.layout_designer.fields;

                        // One nobody typed in is thrown away when the layout has moved on.
                        if fields.get(&id).is_some_and(|f| f.edit.text == f.was && f.was != was) {
                            fields.remove(&id);
                        }

                        &mut fields
                            .entry(id.clone())
                            .or_insert_with(|| LayoutField {
                                edit: TextEdit::new(was.clone()),
                                was: was.clone(),
                                commit: commit.clone(),
                            })
                            .edit
                    })
                    .on_submit(|_: &mut AppState, tx: &mut Tx| tx.blur())
                    .on_focus_lost(move |s: &mut AppState, _| commit_field(s, &on_blur)),
            )
    }

    /// Text stored at `ptr`; an empty one removes it.
    pub fn text_row(&self, label: &str, ptr: &str, placeholder: &str) -> El {
        let at = ptr.to_string();
        let commit: LayoutTextCommit = Rc::new(move |s, typed| {
            let typed = typed.trim().to_string();
            let value = (!typed.is_empty()).then(|| json!(typed));
            edit(s, "", |doc| put(doc, &at, value));
        });
        self.row(
            label,
            self.field(&field_key(ptr), label, str_at(self.doc, ptr), placeholder, commit),
        )
    }

    /// A number field whose value goes where `set` puts it.
    pub fn number_with(
        &self,
        key: &str,
        label: &str,
        now: Option<f64>,
        num: Num,
        placeholder: &str,
        set: impl Fn(&mut Value, Option<f64>) + 'static,
    ) -> El {
        let shown = now.map(|v| num.show(v)).unwrap_or_default();
        self.field(
            &field_key(key),
            label,
            &shown,
            placeholder,
            Rc::new(move |s, typed| {
                if let Ok(v) = num.read(&s.layout_designer.doc, typed) {
                    edit(s, "", |doc| set(doc, v));
                }
            }),
        )
    }

    /// A number stored at `ptr`, shown as `plain` while it is not.
    pub fn number(&self, label: &str, ptr: &str, num: Num, plain: Option<f64>, placeholder: &str) -> El {
        let at = ptr.to_string();
        let now = num_at(self.doc, ptr).or(plain);
        self.number_with(ptr, label, now, num, placeholder, move |doc, v| {
            put(doc, &at, v.map(super::layout_serialization::num));
        })
    }

    pub fn number_row(&self, label: &str, ptr: &str, num: Num, plain: Option<f64>, placeholder: &str) -> El {
        self.row(label, self.number(label, ptr, num, plain, placeholder))
    }

    /// Two number fields on one line, each with a letter or a short name before it.
    pub fn pair(&self, a: (&str, El), b: (&str, El)) -> El {
        let part = |(label, field): (&str, El)| {
            row()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(5.0)
                .center_y()
                .child(
                    text(label)
                        .font(self.theme.ui_font(10.5, 600.0))
                        .color(self.theme.modal_text_secondary()),
                )
                .child(field)
        };
        row().w_full().gap(8.0).child(part(a)).child(part(b))
    }

    /// The position group of a control, label or rectangle.
    pub fn position(&self, at: &str) -> El {
        let place = |axis: &str| {
            let ptr = format!("{at}/position/{axis}");
            self.number(
                &axis.to_uppercase(),
                &ptr,
                Num::range(0.0, 4096.0).snap(),
                Some(0.0),
                "",
            )
        };
        self.group(tr("common.position"), [self.pair(("X", place("x")), ("Y", place("y")))])
    }

    /// A choice; `pick` gets the chosen value.
    pub fn select(
        &self,
        key: &str,
        label: &str,
        choices: &[(&str, &str)],
        now: &str,
        pick: impl Fn(&mut AppState, &str) + 'static,
    ) -> El {
        let chosen = choices.iter().position(|c| c.0 == now);
        let items = choices
            .iter()
            .enumerate()
            .map(|(i, c)| DropdownItem::new(c.1, chosen == Some(i)))
            .collect();
        let values: Vec<String> = choices.iter().map(|c| c.0.to_string()).collect();
        // A value none of the choices has is shown as it is, not as one of them.
        let shown = chosen.map_or(now, |i| choices[i].1);
        self.row(
            label,
            dropdown(
                &field_key(key),
                self.s,
                self.theme,
                shown,
                None,
                ROW_H,
                items,
                move |s, i| {
                    commit_fields(s);

                    if let Some(v) = values.get(i) {
                        pick(s, v);
                    }
                },
            )
            .help(label)
            .grow(1.0)
            .w(0.0)
            .min_w(0.0),
        )
    }

    /// A choice stored at `ptr` as it is; `plain` is what a layout without it shows.
    pub fn select_at(&self, label: &str, ptr: &str, choices: &[(&str, &str)], plain: &str) -> El {
        let at = ptr.to_string();

        let now = match str_at(self.doc, ptr) {
            "" => plain,
            now => now,
        };

        self.select(ptr, label, choices, now, move |s, v| {
            let v = json!(v);
            edit(s, "", |doc| put(doc, &at, Some(v)));
        })
    }

    pub fn switch(&self, key: &str, label: &str, on: bool, set: impl Fn(&mut AppState, bool) + 'static) -> El {
        self.row(
            label,
            toggle_switch(&field_key(key), self.theme, on, false, move |s: &mut AppState| {
                commit_fields(s);
                set(s, !on);
            })
            .help(label)
            .label(label),
        )
    }

    /// A yes or no stored at `ptr`.
    pub fn switch_at(&self, label: &str, ptr: &str, plain: bool) -> El {
        let at = ptr.to_string();
        self.switch(ptr, label, bool_at(self.doc, ptr).unwrap_or(plain), move |s, on| {
            edit(s, "", |doc| put(doc, &at, Some(json!(on))));
        })
    }

    /// A yes or no that is only stored when it is not `plain`.
    pub fn switch_unless(&self, label: &str, ptr: &str, plain: bool) -> El {
        let at = ptr.to_string();
        self.switch(ptr, label, bool_at(self.doc, ptr).unwrap_or(plain), move |s, on| {
            edit(s, "", |doc| put(doc, &at, (on != plain).then(|| json!(on))));
        })
    }

    /// A colour at `ptr`: a swatch that opens sliders, and its hex. `reset` is a button that
    /// removes the colour, shown while there is one.
    pub fn colour(&self, label: &str, ptr: &str, plain: &str, reset: Option<&str>) -> El {
        let theme = self.theme;
        let stored = str_at(self.doc, ptr);
        let now = if stored.is_empty() { plain } else { stored };
        let shown = parse_css_color(now).unwrap_or(Color::BLACK);
        let open = self.s.layout_designer.colour_open == ptr;
        let (at, toggle) = (ptr.to_string(), ptr.to_string());
        let commit: LayoutTextCommit = Rc::new(move |s, typed| {
            if let Some(v) = colour_text(typed) {
                edit(s, "", |doc| put(doc, &at, Some(json!(v))));
            }
        });
        let swatch = el()
            .key(format!("{}/swatch", field_key(ptr)))
            .role("button")
            .label(tr("layouts.pickAColour"))
            .help(tr("layouts.pickAColour"))
            .focusable(true)
            .size(ROW_H, ROW_H)
            .radius(5.0)
            .fill(shown)
            .border(
                if open { 2.0 } else { 1.0 },
                if open { theme.accent() } else { theme.modal_border() },
            )
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                commit_fields(s);
                let ld = &mut s.layout_designer;
                ld.colour_open = if ld.colour_open == toggle {
                    String::new()
                } else {
                    toggle.clone()
                };
            });
        let mut line = row()
            .grow(1.0)
            .min_w(0.0)
            .gap(5.0)
            .center_y()
            .child(swatch)
            .child(self.field(&field_key(ptr), label, now, "", commit));

        if let Some(words) = reset.filter(|_| !stored.is_empty()) {
            let at = ptr.to_string();
            line = line.child(self.button(&format!("{ptr}/reset"), words, move |s| {
                edit(s, "", |doc| put(doc, &at, None));
            }));
        }

        let mut out = col().w_full().gap(4.0).child(self.row(label, line));

        if open {
            out = out.child(self.colour_sliders(ptr, now));
        }

        out
    }

    fn colour_sliders(&self, ptr: &str, now: &str) -> El {
        let (theme, colour) = (self.theme, parse_css_color(now).unwrap_or(Color::BLACK));
        let hsl = to_hsl(color_to_argb(colour));
        let part = |i: usize, shown: Color| {
            let at = ptr.to_string();
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(el().size(12.0, 12.0).radius(3.0).fill(shown))
                .child(
                    h_slider(
                        &format!("{}/hsl{i}", field_key(ptr)),
                        theme,
                        PROPS_W - 40.0,
                        hsl[i],
                        hsl[i],
                        move |s, v| {
                            // Read again: the other two may have been moved since this was drawn.
                            let now = parse_css_color(str_at(&s.layout_designer.doc, &at)).unwrap_or(colour);
                            let mut next = to_hsl(color_to_argb(now));

                            // A grey has no hue to keep, so the sliders' own is used.
                            if next[1] < 0.02 {
                                next[0] = hsl[0];
                            }

                            next[i] = v;

                            // Black, white and grey would hold on to no hue at all.
                            if i == 0 {
                                next[1] = next[1].max(0.02);
                                next[2] = next[2].clamp(0.03, 0.97);
                            }

                            let hex = hex_of(hsl_to_color(next[0] * 360.0, next[1], next[2]));
                            edit(s, &format!("colour{at}"), |doc| put(doc, &at, Some(json!(hex))));
                        },
                    )
                    .help(tr(["layouts.hue", "layouts.saturation", "layouts.lightness"][i])),
                )
        };
        col()
            .w_full()
            .padding(6.0)
            .gap(5.0)
            .radius(5.0)
            .fill(theme.input())
            .child(part(0, hsl_to_color(hsl[0] * 360.0, 1.0, 0.5)))
            .child(part(1, hsl_to_color(hsl[0] * 360.0, hsl[1], 0.5)))
            .child(part(2, hsl_to_color(0.0, 0.0, hsl[2])))
    }

    pub fn button(&self, key: &str, words: &str, press: impl Fn(&mut AppState) + 'static) -> El {
        skinned_button(
            &field_key(key),
            self.theme,
            &self.s.assets,
            ButtonLook::Edged,
            None,
            Some(words),
            None,
            24.0,
            10.0,
            false,
            move |s| {
                commit_fields(s);
                press(s);
            },
        )
    }

    pub fn remove_button(&self, words: &str) -> El {
        skinned_button(
            "ld/remove",
            self.theme,
            &self.s.assets,
            ButtonLook::Danger,
            Some("ui-trash"),
            Some(words),
            None,
            26.0,
            10.5,
            false,
            remove_selected,
        )
    }

    /// A picture: its thumbnail and name on a button that opens the image library. `apply` gets
    /// the chosen id, or an empty one for none.
    pub fn image(&self, label: &str, key: &str, now: &str, category: &'static str, apply: LayoutTextCommit) -> El {
        let (theme, current) = (self.theme, now.to_string());
        let mut face = row()
            .key(field_key(key))
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .grow(1.0)
            .w(0.0)
            .min_w(0.0)
            .h(30.0)
            .px(5.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                commit_fields(s);
                s.layout_designer.image_category = super::layout_images::opening_category(s, &current, category);
                s.layout_designer.image_pick = Some(LayoutImagePick {
                    current: current.clone(),
                    apply: apply.clone(),
                });
                s.proto.request_layout_images();
            });

        if let Some(px) = image_thumb(self.s, now) {
            face = face.child(el().size(30.0, 22.0).pixels_fit(&px, SurfaceFit::Fit));
        }

        let name = if now.is_empty() {
            tr("layouts.noImage").to_string()
        } else {
            image_name(self.s, now)
        };
        self.row(
            label,
            face.child(
                text(name)
                    .font(theme.ui_font(10.5, 500.0))
                    .color(if now.is_empty() {
                        theme.modal_text_muted()
                    } else {
                        theme.modal_text()
                    })
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(icon_el(
                &self.s.assets,
                "ui-chevron-down",
                9.0,
                theme.modal_text_muted(),
            )),
        )
    }

    /// A picture whose id is stored at `ptr` and removed with it.
    pub fn image_at(&self, label: &str, ptr: &str, category: &'static str) -> El {
        let at = ptr.to_string();
        self.image(
            label,
            ptr,
            str_at(self.doc, ptr),
            category,
            Rc::new(move |s, id| {
                let value = (!id.is_empty()).then(|| json!(id));
                edit(s, "", |doc| put(doc, &at, value));
            }),
        )
    }

    /// Buttons that move the element to an edge or the middle of the canvas, by its drawn size.
    pub fn align(&self) -> El {
        let edges = [
            ("left", tr("common.left")),
            ("center", tr("layouts.centre")),
            ("right", tr("common.right")),
            ("top", tr("layouts.top")),
            ("middle", tr("layouts.middle")),
            ("bottom", tr("layouts.bottom")),
        ];
        let buttons = edges.map(|(edge, words)| {
            self.button(&format!("align/{edge}"), words, move |s| {
                layout_stage::align_selected(s, edge)
            })
            .help(tr_args("layouts.alignToTheCanvas", &[("label", &words.to_lowercase())]))
        });
        self.group(
            tr("layouts.alignToCanvas"),
            [row().w_full().gap(4.0).flex_wrap().children(buttons)],
        )
    }
}

pub(super) fn field_key(ptr: &str) -> String {
    format!("ld/p/{}", ptr.trim_start_matches('/'))
}

pub(super) fn image_thumb(s: &AppState, id: &str) -> Option<rune::Pixels> {
    if id.is_empty() {
        return None;
    }

    s.proto
        .resolve_layout_image(id)
        .and_then(|p| s.assets.image_abs_sized(&p, 72.0))
}

pub(super) fn image_name(s: &AppState, id: &str) -> String {
    s.client
        .ext
        .layout_images
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.file_name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| id.to_string())
}

/// What was typed as a colour the layout can store: `#rgb`, `#rrggbb`, or another CSS form.
fn colour_text(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let bare_hex = matches!(typed.len(), 3 | 6 | 8) && typed.bytes().all(|b| b.is_ascii_hexdigit());
    let text = if bare_hex {
        format!("#{typed}")
    } else {
        typed.to_string()
    };
    layout_art::css_color(&text).map(|_| text)
}

fn hex_of(c: Color) -> String {
    format!("#{:06x}", color_to_argb(c) & 0x00ff_ffff)
}

/// Hue, saturation and lightness, each 0 to 1.
fn to_hsl(argb: u32) -> [f32; 3] {
    let part = |shift: u32| ((argb >> shift) & 0xff) as f32 / 255.0;
    let (r, g, b) = (part(16), part(8), part(0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) * 0.5, max - min);

    if d < 1.0e-4 {
        return [0.0, 0.0, l];
    }

    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1.0e-4);
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, s.min(1.0), l]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_number_is_kept_in_range_on_the_grid_and_in_its_unit() {
        let doc = json!({ "gridSize": 10 });
        let n = Num::range(6.0, 96.0);
        assert_eq!(n.read(&doc, "200"), Ok(Some(96.0)));
        assert_eq!(n.read(&doc, ""), Err(()));
        assert_eq!(n.optional().read(&doc, " "), Ok(None));
        assert_eq!(Num::range(0.0, 100.0).percent().read(&doc, "42.4"), Ok(Some(0.42)));
        assert_eq!(Num::range(0.0, 100.0).percent().show(0.29), "29");
        assert_eq!(Num::range(0.0, 4096.0).snap().read(&doc, "123"), Ok(Some(120.0)));
    }

    #[test]
    fn colours_go_to_sliders_and_back() {
        for hex in ["#ff8000", "#1a1a2e", "#336699", "#ffffff", "#000000", "#808080"] {
            let [h, s, l] = to_hsl(color_to_argb(parse_css_color(hex).unwrap()));
            assert_eq!(hex_of(hsl_to_color(h * 360.0, s, l)), hex);
        }

        assert_eq!(colour_text(" 1a1a2e "), Some("#1a1a2e".into()));
        assert_eq!(colour_text("rgba(1, 2, 3, 0.5)"), Some("rgba(1, 2, 3, 0.5)".into()));
        assert_eq!(colour_text("url(x)"), None);
    }
}
