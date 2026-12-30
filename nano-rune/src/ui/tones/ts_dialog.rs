//! The frame and parts the tone sharing dialogs share: title bar, scrolled body as tall as its
//! content, and a footer of buttons.

use super::*;
use crate::ui::dialog::{Centred, hosted, title_bar};
use crate::ui::scroll_bar::ScrollBar;

/// What a dialog's close button, backdrop and Cancel do.
pub(super) type OnClose = fn(&mut AppState);

/// Over the app in a window of any size.
#[allow(clippy::too_many_arguments)]
pub(super) fn dialog(
    s: &AppState,
    theme: &Theme,
    key: &str,
    title: &str,
    width: f32,
    on_close: OnClose,
    body: El,
    footer: Vec<El>,
) -> El {
    el().key(format!("{key}/backdrop"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(0x99000000))
        .on_press(on_close)
        .child(card(s, theme, key, title, width, on_close, body, footer, false))
}

/// A page in a small window (`DialogPage`), with its buttons in the title bar where it is low.
#[allow(clippy::too_many_arguments)]
pub(super) fn dialog_or_page(
    s: &AppState,
    theme: &Theme,
    key: &str,
    title: &str,
    width: f32,
    on_close: OnClose,
    body: El,
    footer: Vec<El>,
) -> El {
    let card = card(s, theme, key, title, width, on_close, body, footer, true);
    hosted(s, key, 0x99000000, card, on_close)
}

#[allow(clippy::too_many_arguments)]
fn card(
    s: &AppState,
    theme: &Theme,
    key: &str,
    title: &str,
    width: f32,
    on_close: OnClose,
    body: El,
    footer: Vec<El>,
    as_page: bool,
) -> El {
    let rule = || el().w_full().h(1.0).fill(theme.modal_border());
    let (beside, footer) = if as_page && s.is_low_page() {
        (footer, Vec::new())
    } else {
        (Vec::new(), footer)
    };
    let has_footer = !footer.is_empty();
    let header = title_bar(s, theme, &format!("{key}/x"), title, beside, on_close)
        .px(16.0)
        .py(s.dialog_pad(12.0));
    let mut buttons = row()
        .w_full()
        .px(16.0)
        .py(s.dialog_pad(12.0))
        .gap(8.0)
        .center_y()
        .justify_end()
        .flex_wrap();

    for button in footer {
        buttons = buttons.child(button);
    }

    col()
        .key(format!("{key}/card"))
        .w(s.fit_w(width))
        .max_h(s.dialog_room())
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(rule())
        .child(
            body.key(format!("{key}/body"))
                .w_full()
                .min_h(0.0)
                .shrink()
                .px(16.0)
                .py(if as_page && s.is_low_page() { 8.0 } else { 14.0 })
                .gap(12.0)
                .scroll_with_bar(theme),
        )
        .children(has_footer.then(rule))
        .children(has_footer.then_some(buttons))
}

/// A form's fields one under another, or in two columns on a low page. What it has to say comes last,
/// or first where the end is out of sight.
pub(super) fn form(s: &AppState, theme: &Theme, left: Vec<El>, right: Vec<El>, (message, busy): (&str, bool)) -> El {
    let status = status_line(theme, message, busy);

    if !s.is_low_page() {
        return col().children(left).children(right).child(status);
    }

    let column = |fields: Vec<El>| col().w(0.0).grow(1.0).min_w(0.0).gap(10.0).children(fields);
    col().children((!message.is_empty()).then_some(status)).child(
        row()
            .w_full()
            .items_start()
            .gap(16.0)
            .child(column(left))
            .child(column(right)),
    )
}

pub(super) fn footer_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    look: ButtonLook,
    label: &str,
    disabled: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        look,
        None,
        Some(label),
        None,
        30.0,
        11.5,
        disabled,
        on_press,
    )
}

/// A label over its control.
pub(super) fn field(theme: &Theme, label: &str, control: El) -> El {
    col()
        .w_full()
        .gap(5.0)
        .child(
            text(label)
                .font(theme.ui_font(10.0, 700.0))
                .color(theme.modal_text_secondary()),
        )
        .child(control)
}

/// The box an input sits in: one line, or at least `lines` of them.
pub(super) fn input_box(theme: &Theme, lines: u32, input: El) -> El {
    let frame = col()
        .w_full()
        .px(10.0)
        .radius(7.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border());

    if lines <= 1 {
        frame
            .h(32.0)
            .justify_center()
            .child(input.single_line().w_full().min_w(0.0))
    } else {
        frame.py(7.0).child(input.w_full().min_h(17.0 * lines as f32))
    }
}

pub(super) fn status_line(theme: &Theme, message: &str, busy: bool) -> El {
    if message.is_empty() {
        return el();
    }

    let line = text(message)
        .font(theme.ui_font(11.0, 500.0))
        .color(if busy {
            theme.modal_text()
        } else {
            theme.modal_text_secondary()
        })
        .w_full()
        .wrap();

    if !busy {
        return line;
    }

    row()
        .w_full()
        .px(12.0)
        .py(10.0)
        .radius(8.0)
        .fill(theme.accent_tint())
        .border(1.0, set_alpha(theme.accent(), 0.55))
        .child(line.grow(1.0).min_w(0.0))
}

/// A ticked or empty box with what it stands for, the whole row pressing it.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_row(
    s: &AppState,
    theme: &Theme,
    key: String,
    label: &str,
    hint: &str,
    checked: bool,
    disabled: bool,
    on_toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    let tick = el()
        .w(14.0)
        .h(14.0)
        .center()
        .radius(3.0)
        .fill(if checked { theme.accent() } else { theme.input() })
        .border(1.0, if checked { theme.accent() } else { theme.modal_border() })
        .child(if checked {
            icon_el(&s.assets, "ui-check", 9.0, theme.on_accent())
        } else {
            el()
        });
    let line = row()
        .key(key)
        .role("checkbox")
        .w_full()
        .gap(8.0)
        .padding(8.0)
        .center_y()
        .child(tick)
        .child(
            text(label)
                .font(theme.ui_font(11.5, 500.0))
                .color(if disabled {
                    theme.modal_text_muted()
                } else {
                    theme.modal_text()
                })
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(if hint.is_empty() {
            el()
        } else {
            text(hint)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.modal_text_muted())
        });

    if disabled {
        line
    } else {
        line.focusable(true)
            .cursor(Cursor::Pointer)
            .hover_fill(theme.accent_tint())
            .on_press(on_toggle)
    }
}

/// The chosen picture, or the one there is, beside the button that picks one.
pub(super) fn picture_row(
    s: &AppState,
    theme: &Theme,
    key: &str,
    chosen: Option<&Picture>,
    current: &str,
    target: PictureFor,
    disabled: bool,
) -> El {
    let shown = match chosen {
        Some(picture) => s
            .assets
            .image_data_url(&picture.cache_key(), &picture.data_url(), 128.0),
        None => s.assets.remote_image(current, 128.0),
    };

    let radius = if target == PictureFor::Avatar { 22.0 } else { 6.0 };
    let name = chosen.map_or(tr("toneSharing.noImageSelected"), |p| p.file_name.as_str());
    let button = if shown.is_some() {
        tr("common.changeImage")
    } else {
        tr("common.chooseImage")
    };
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(match &shown {
            Some(pixels) => el()
                .w(44.0)
                .h(44.0)
                .clip_rounded(radius)
                .pixels_fit(pixels, SurfaceFit::Fill),
            None => el(),
        })
        .child(skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(button),
            None,
            28.0,
            11.0,
            disabled,
            move |s| s.pick_sharing_picture(target),
        ))
        .child(if shown.is_some() && chosen.is_none() {
            el()
        } else {
            text(name)
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .truncate()
                .grow(1.0)
                .min_w(0.0)
        })
}
