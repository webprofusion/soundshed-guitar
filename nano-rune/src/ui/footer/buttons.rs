//! The footer's buttons (`footer.css`, `.footer-btn`).

use crate::app_state::AppState;
use crate::theme::{Theme, set_alpha};
use crate::ui::widgets::icon_el;
use rune::{Color, Cursor, El, row, text};

pub(super) const FT_BTN: f32 = 28.0;
const FT_ICON: f32 = 16.0;

/// `.footer-btn.footer-icon-btn`: 28 px, flat, the footer ink; tinted while on (`--footer-on-*`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn ft_icon_btn<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: &str,
    on: bool,
    disabled: bool,
    ink: Option<Color>,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    let face = ft_icon_btn_face(key, s, theme, icon, on, disabled, ink);

    if disabled { face } else { face.on_press(on_click) }
}

fn ft_icon_btn_face(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: &str,
    on: bool,
    disabled: bool,
    ink: Option<Color>,
) -> El {
    let fg = ink.unwrap_or(if on { theme.text() } else { theme.text_secondary() });
    let b = row()
        .key(key)
        .role("button")
        .size(FT_BTN, FT_BTN)
        .center()
        .radius(6.0)
        .border(
            1.0,
            if on {
                set_alpha(theme.accent(), 0.62)
            } else {
                Color::TRANSPARENT
            },
        )
        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
        .hover_fill(if on {
            theme.accent_tint()
        } else {
            set_alpha(theme.text(), 0.10)
        })
        .child(icon_el(&s.assets, icon, FT_ICON, fg));

    if disabled {
        b.opacity(0.4).disabled(true).focusable(false)
    } else {
        b.focusable(true).cursor(Cursor::Pointer)
    }
}

/// A tool's button (`.footer-tools-group`): its icon, and its name once the group has room for the names.
#[allow(clippy::too_many_arguments)]
pub(super) fn ft_tool_btn<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: &str,
    label: &str,
    on: bool,
    ink: Option<Color>,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    if !tools_named(s) {
        return ft_icon_btn(key, s, theme, icon, on, false, ink, on_click);
    }

    let fg = if on { theme.text() } else { theme.text_secondary() };
    ft_text_box(key, theme, on)
        .child(icon_el(&s.assets, icon, FT_ICON, ink.unwrap_or(fg)))
        .child(text(label).font(theme.ui_font(12.0, 600.0)).color(fg))
        .on_press(on_click)
}

/// The tools' group is 330 px or wider, which the footer's equal shares give it at this width.
pub(super) fn tools_named(s: &AppState) -> bool {
    s.viewport[0] >= 1540.0
}

/// `.footer-btn` with a text label (BPM, TAP, Theme).
#[inline]
pub(super) fn ft_text_btn<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: Option<&str>,
    label: &str,
    on: bool,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    ft_text_btn_face(key, s, theme, icon, label, on).on_press(on_click)
}

fn ft_text_btn_face(key: &str, s: &AppState, theme: &Theme, icon: Option<&str>, label: &str, on: bool) -> El {
    ft_text_box(key, theme, on)
        .children(icon.map(|ic| icon_el(&s.assets, ic, FT_ICON, theme.text_secondary())))
        .child(text(label).font(theme.ui_font(12.0, 600.0)).color(if on {
            theme.text()
        } else {
            theme.text_secondary()
        }))
}

/// The button around an icon and a text.
fn ft_text_box(key: &str, theme: &Theme, on: bool) -> El {
    row()
        .key(key)
        .role("button")
        .h(FT_BTN)
        .px(8.0)
        .gap(6.0)
        .center()
        .radius(6.0)
        .border(
            1.0,
            if on {
                set_alpha(theme.accent(), 0.62)
            } else {
                Color::TRANSPARENT
            },
        )
        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
        .hover_fill(if on {
            theme.accent_tint()
        } else {
            set_alpha(theme.text(), 0.10)
        })
        .focusable(true)
        .cursor(Cursor::Pointer)
}
