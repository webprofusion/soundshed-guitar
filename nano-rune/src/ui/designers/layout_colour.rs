//! The designer's colour field: a swatch that opens a picker, and the colour's hex beside it; and
//! the slider its pickers and opacities are set with.

use super::*;
use crate::app_state::LayoutTextCommit;
use crate::theme::{color_to_argb, hsl_to_color, parse_css_color};
use serde_json::Value;
use std::rc::Rc;

/// The ready-made colours a picker offers.
const READY_MADE: [&str; 14] = [
    "#ffffff", "#d8d8d8", "#8a8a8a", "#3a3a3a", "#000000", "#1a1a2e", "#2b3a55", "#c0392b", "#e67e22", "#f1c40f",
    "#27ae60", "#16a085", "#2980b9", "#8e44ad",
];

/// The undo step that a picker's whole choice is, for as long as it is open.
fn choice(ptr: &str) -> String {
    format!("colour{ptr}")
}

fn set_colour(s: &mut AppState, ptr: &str, value: &str) {
    let open = s.layout_designer.colour_open == ptr;
    let set = |doc: &mut Value| put(doc, ptr, Some(json!(value)));

    if open {
        edit_held(s, &choice(ptr), set);
    } else {
        edit(s, "", set);
    }
}

impl Props<'_> {
    /// A colour at `ptr`: a swatch that opens a picker, and its hex. `reset` is a button that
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
                set_colour(s, &at, &v);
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
                let ld = &mut *s.layout_designer;
                end_run(ld);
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
            out = out.child(self.colour_picker(ptr, now));
        }

        out
    }

    fn colour_picker(&self, ptr: &str, now: &str) -> El {
        let (theme, colour) = (self.theme, parse_css_color(now).unwrap_or(Color::BLACK));
        let hsl = to_hsl(color_to_argb(colour));
        let part = |i: usize, shown: Color| {
            let at = ptr.to_string();
            let slider = held_slider(
                &format!("{}/hsl{i}", field_key(ptr)),
                theme,
                (hsl[i], hsl[i]),
                &choice(ptr),
                move |doc, v| {
                    // Read again: the other two may have been moved since this was drawn.
                    let now = parse_css_color(str_at(doc, &at)).unwrap_or(colour);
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
                    put(doc, &at, Some(json!(hex)));
                },
            );
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(el().size(12.0, 12.0).radius(3.0).fill(shown))
                .child(slider.help(tr(["layouts.hue", "layouts.saturation", "layouts.lightness"][i])))
        };
        let ready = READY_MADE.iter().map(|hex| {
            let at = ptr.to_string();
            let on = now.eq_ignore_ascii_case(hex);
            el().key(format!("{}/ready/{}", field_key(ptr), &hex[1..]))
                .role("button")
                .label(*hex)
                .help(*hex)
                .focusable(true)
                .size(20.0, 20.0)
                .radius(4.0)
                .fill(parse_css_color(hex).unwrap_or(Color::BLACK))
                .border(
                    if on { 2.0 } else { 1.0 },
                    if on { theme.accent() } else { theme.modal_border() },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    commit_fields(s);
                    set_colour(s, &at, hex);
                })
        });
        col()
            .w_full()
            .padding(7.0)
            .gap(6.0)
            .radius(5.0)
            .fill(theme.input())
            .child(part(0, hsl_to_color(hsl[0] * 360.0, 1.0, 0.5)))
            .child(part(1, hsl_to_color(hsl[0] * 360.0, hsl[1], 0.5)))
            .child(part(2, hsl_to_color(0.0, 0.0, hsl[2])))
            .child(
                text(tr("layouts.readyMadeColours"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.modal_text_muted()),
            )
            .child(row().w_full().gap(5.0).flex_wrap().children(ready))
    }

    /// A slider over a fraction stored at `ptr`, with its percentage in a field beside it.
    pub(super) fn percent_slider(&self, label: &str, ptr: &str, [min, max]: [f64; 2], plain: f64) -> El {
        let now = num_at(self.doc, ptr).unwrap_or(plain);
        let part = |v: f64| ((v - min) / (max - min)) as f32;
        let at = ptr.to_string();
        let slider = held_slider(
            &format!("{}/slide", field_key(ptr)),
            self.theme,
            (part(now), part(plain)),
            "",
            move |doc, n| {
                let v = ((min + f64::from(n) * (max - min)) * 100.0).round() / 100.0;
                put(doc, &at, Some(super::layout_serialization::num(v)));
            },
        )
        .help(label);
        let percent = Num::range(min * 100.0, max * 100.0).percent();
        self.row(
            label,
            row()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(6.0)
                .center_y()
                .child(slider)
                .child(row().w(52.0).child(self.number(label, ptr, percent, Some(plain), "")))
                .child(
                    text("%")
                        .font(self.theme.ui_font(10.5, 500.0))
                        .color(self.theme.modal_text_muted()),
                ),
        )
    }
}

/// A slider that fills the room there is. Each hold of it is one undo step, or part of `run`'s while
/// that goes on. `at` is where it is and where a double press puts it, both 0 to 1.
fn held_slider(key: &str, theme: &Theme, at: (f32, f32), run: &str, set: impl Fn(&mut Value, f32) + 'static) -> El {
    const THUMB: f32 = 12.0;
    let (now, plain, run) = (at.0.clamp(0.0, 1.0), at.1, run.to_string());
    let track = |ink: Color| el().h(5.0).radius(2.5).fill(ink);
    row()
        .key(key)
        .role("slider")
        .grow(1.0)
        .w(0.0)
        .min_w(40.0)
        .h(20.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .child(track(theme.accent()).w(0.0).grow(now.max(0.0001)))
        .child(
            el().size(THUMB, THUMB)
                .radius(THUMB * 0.5)
                .fill(theme.text())
                .border(1.5, theme.accent()),
        )
        .child(
            track(set_alpha(theme.text(), 0.14))
                .w(0.0)
                .grow((1.0 - now).max(0.0001)),
        )
        .on_drag(move |s: &mut AppState, d: &mut Drag, _: &mut Tx| {
            let to = |d: &Drag| ((d.x - THUMB * 0.5) / (d.w - THUMB).max(1.0)).clamp(0.0, 1.0);

            match d.phase {
                Phase::Down => {
                    commit_fields(s);
                    let ld = &mut *s.layout_designer;
                    ld.drag_from = Some(ld.doc.clone());
                    d.data = if d.clicks >= 2 { 1.0 } else { 0.0 };
                    set(&mut ld.doc, if d.clicks >= 2 { plain } else { to(d) });
                }
                Phase::Move if d.data == 0.0 && s.layout_designer.drag_from.is_some() => {
                    set(&mut s.layout_designer.doc, to(d));
                }
                Phase::Move => {}
                Phase::Up => end_drag_in(&mut s.layout_designer, &run, d.cancelled()),
            }
        })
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
    fn colours_go_to_sliders_and_back() {
        for hex in ["#ff8000", "#1a1a2e", "#336699", "#ffffff", "#000000", "#808080"] {
            let [h, s, l] = to_hsl(color_to_argb(parse_css_color(hex).unwrap()));
            assert_eq!(hex_of(hsl_to_color(h * 360.0, s, l)), hex);
        }

        assert_eq!(colour_text(" 1a1a2e "), Some("#1a1a2e".into()));
        assert_eq!(colour_text("rgba(1, 2, 3, 0.5)"), Some("rgba(1, 2, 3, 0.5)".into()));
        assert_eq!(colour_text("url(x)"), None);
    }

    #[test]
    fn a_pickers_whole_choice_is_one_step_and_the_next_picker_another() {
        let mut s = AppState::for_tests();
        s.layout_designer.doc = json!({});
        s.layout_designer.colour_open = "/a".into();

        for c in ["#111111", "#222222", "#333333"] {
            set_colour(&mut s, "/a", c);
        }

        let ld = &mut *s.layout_designer;
        ld.drag_from = Some(ld.doc.clone());
        put(&mut ld.doc, "/a", Some(json!("#444444")));
        end_drag_in(ld, &choice("/a"), false);
        assert_eq!(ld.undo.len(), 1);
        end_run(ld);
        ld.colour_open = "/b".into();
        set_colour(&mut s, "/b", "#111111");
        assert_eq!(s.layout_designer.undo.len(), 2);
    }
}
