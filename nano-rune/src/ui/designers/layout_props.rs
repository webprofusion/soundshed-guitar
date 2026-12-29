//! The rows the layout designer's properties panel is built from. Each edits one field of the
//! layout's JSON: a typed one when it is left, a picked one at once.

use super::layout_geometry::held;
use super::*;
use crate::app_state::{DropdownItem, LayoutField, LayoutPick, LayoutTextCommit};
use crate::ui::widgets::dropdown;
use rune::SurfaceFit;
use serde_json::Value;
use std::rc::Rc;

const LABEL_W: f32 = 92.0;
pub(super) const ROW_H: f32 = 26.0;
const FOLDED: &str = "layoutDesignerCollapsedGroups";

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
            optional: false,
        }
    }
    pub fn whole(mut self) -> Self {
        self.whole = true;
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
    pub fn read(&self, text: &str) -> Result<Option<f64>, ()> {
        let text = text.trim();

        if text.is_empty() && self.optional {
            return Ok(None);
        }

        let v = crate::ui::widgets::parse_typed_number(text).ok_or(())?;
        let v = if self.whole { v.round() } else { v }.clamp(self.min, self.max);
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

    /// Rows under a title that folds them away. A group stays folded for every element that has it.
    pub fn group(&self, title: &str, rows: impl IntoIterator<Item = El>) -> El {
        let name = group_name(title);
        let folded = self.s.client.ext.ui_settings.layout_groups_folded.contains(&name);
        let icon = if folded { "ui-chevron-right" } else { "ui-chevron-down" };
        let heading = row()
            .key(format!("ld/group/{name}"))
            .role("button")
            .label(title)
            .focusable(true)
            .w_full()
            .min_h(20.0)
            .gap(5.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| fold(s, &name))
            .child(icon_el(&self.s.assets, icon, 9.0, self.theme.modal_text_muted()))
            .child(
                text(title.to_uppercase())
                    .font(self.theme.ui_font(11.0, 700.0).tracking(0.6))
                    .color(self.theme.modal_text_muted())
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .truncate(),
            );
        let out = col().w_full().gap(5.0).child(heading);

        if folded { out } else { out.pb(8.0).children(rows) }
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
            edit(s, &at, |doc| put(doc, &at, value));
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
        let run = key.to_string();
        self.field(
            &field_key(key),
            label,
            &shown,
            placeholder,
            Rc::new(move |s, typed| {
                if let Ok(v) = num.read(typed) {
                    edit(s, &run, |doc| set(doc, v));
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
    pub fn position(&self) -> El {
        let place = |i: usize, name: &'static str| (name, self.place(i, name));
        self.group(tr("common.position"), [self.pair(place(0, "X"), place(1, "Y"))])
    }

    /// Where what is picked is on one axis: just as it is typed, but on the layout.
    pub fn place(&self, axis: usize, label: &str) -> El {
        let ld = &*self.s.layout_designer;
        let pick = ld.selected;
        let num = Num::range(-8192.0, 8192.0);
        self.field(
            &field_key(&format!("place{axis}/{pick:?}")),
            label,
            &num.show(position(self.doc, pick)[axis]),
            "",
            Rc::new(move |s, typed| {
                if let Ok(Some(v)) = num.read(typed) {
                    place_typed(s, pick, axis, v);
                }
            }),
        )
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
            edit(s, &at, |doc| put(doc, &at, Some(v)));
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
            edit(s, &at, |doc| put(doc, &at, Some(json!(on))));
        })
    }

    /// A yes or no that is only stored when it is not `plain`.
    pub fn switch_unless(&self, label: &str, ptr: &str, plain: bool) -> El {
        let at = ptr.to_string();
        self.switch(ptr, label, bool_at(self.doc, ptr).unwrap_or(plain), move |s, on| {
            edit(s, &at, |doc| put(doc, &at, (on != plain).then(|| json!(on))));
        })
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
                super::layout_image_library::open_library(s, &current, category, apply.clone());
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
            ("left", "ui-align-left", tr("layouts.alignLeft")),
            ("center", "ui-align-centre", tr("layouts.alignCentreHorizontally")),
            ("right", "ui-align-right", tr("layouts.alignRight")),
            ("top", "ui-align-top", tr("layouts.alignTop")),
            ("middle", "ui-align-middle", tr("layouts.alignMiddleVertically")),
            ("bottom", "ui-align-bottom", tr("layouts.alignBottom")),
        ];
        let buttons = edges.map(|(edge, icon, words)| {
            skinned_button(
                &field_key(&format!("align/{edge}")),
                self.theme,
                &self.s.assets,
                ButtonLook::Edged,
                Some(icon),
                None,
                Some(30.0),
                26.0,
                14.0,
                false,
                move |s| {
                    commit_fields(s);
                    align_selected(s, edge);
                },
            )
            .label(words)
            .help(words)
        });
        self.group(
            tr("layouts.alignToCanvas"),
            [row().w_full().gap(5.0).flex_wrap().children(buttons)],
        )
    }
}

/// What a group is remembered by: its title without the number of the element it is for.
fn group_name(title: &str) -> String {
    title
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end()
        .to_lowercase()
}

/// Folds a group of properties away, or opens it again.
fn fold(s: &mut AppState, name: &str) {
    commit_fields(s);
    let mut folded = s.client.ext.ui_settings.layout_groups_folded.clone();

    match folded.iter().position(|g| g == name) {
        Some(i) => {
            folded.remove(i);
        }
        None => folded.push(name.to_string()),
    }

    s.proto.set_ui_setting(&mut s.client, FOLDED, json!(folded));
}

/// Puts an element where it was typed on one axis, and no further than the layout goes.
fn place_typed(s: &mut AppState, pick: LayoutPick, axis: usize, v: f64) {
    let ld = &*s.layout_designer;
    let mut at = position(&ld.doc, pick);
    let size = drawn_size(ld, &ld.doc, pick)[axis];
    at[axis] = held(v, at[axis], size, canvas_size(&ld.doc)[axis]);
    edit(s, &format!("place{axis}/{pick:?}"), |doc| set_position(doc, pick, at));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_number_is_kept_in_range_and_in_its_unit() {
        let n = Num::range(6.0, 96.0);
        assert_eq!(n.read("200"), Ok(Some(96.0)));
        assert_eq!(n.read(""), Err(()));
        assert_eq!(n.optional().read(" "), Ok(None));
        assert_eq!(Num::range(0.0, 100.0).percent().read("42.4"), Ok(Some(0.42)));
        assert_eq!(Num::range(0.0, 100.0).percent().show(0.29), "29");
        assert_eq!(Num::range(0.0, 4096.0).read("123.5"), Ok(Some(123.5)));
    }

    #[test]
    fn a_typed_place_is_exact_and_on_the_layout() {
        let mut s = AppState::for_tests();
        s.layout_designer.doc = json!({
            "dimensions": { "width": 400, "height": 300 },
            "controls": [{ "paramKey": "gain", "position": { "x": 40, "y": 40 } }]
        });
        let pick = LayoutPick::Control(0);
        s.layout_designer.sizes.insert(pick, [60.0, 70.0]);
        place_typed(&mut s, pick, 0, 101.0);
        assert_eq!(position(&s.layout_designer.doc, pick), [101.0, 40.0]);
        place_typed(&mut s, pick, 0, 999.0);
        place_typed(&mut s, pick, 1, -5.0);
        assert_eq!(position(&s.layout_designer.doc, pick), [340.0, 0.0]);
    }

    #[test]
    fn a_group_folds_for_every_element_that_has_it() {
        assert_eq!(group_name("Background Layer 2"), "background layer");
        let mut s = AppState::for_tests();
        fold(&mut s, "position");
        assert_eq!(s.client.ext.ui_settings.layout_groups_folded, ["position"]);
        fold(&mut s, "position");
        assert!(s.client.ext.ui_settings.layout_groups_folded.is_empty());
    }
}
