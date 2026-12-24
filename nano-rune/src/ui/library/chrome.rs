//! What the lists' parts are drawn with: their colours on the page and in the dialog, the menus
//! that open on a press, and the frame of the small dialogs.

use std::rc::Rc;

use rune::{Color, Cursor, El, Tx, col, el, row, spacer, text};

use super::Surface;
use crate::app_state::{AppState, DropdownItem, DropdownMenu};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};

/// The inks of the page, or of a dialog, whose ground is its own.
#[derive(Clone, Copy)]
pub struct Ink {
    pub text: Color,
    pub secondary: Color,
    pub muted: Color,
    pub border: Color,
    pub raised: Color,
}

impl Ink {
    pub fn on(theme: &Theme, on: Surface) -> Self {
        match on {
            Surface::Page => Self {
                text: theme.text(),
                secondary: theme.text_secondary(),
                muted: theme.text_muted(),
                border: theme.border(),
                raised: theme.card(),
            },
            Surface::Picker => Self::dialog(theme),
        }
    }

    pub fn dialog(theme: &Theme) -> Self {
        Self {
            text: theme.modal_text(),
            secondary: theme.modal_text_secondary(),
            muted: theme.modal_text_muted(),
            border: theme.modal_border(),
            raised: theme.modal_bg_raised(),
        }
    }

    /// The wash of a row or button under the pointer.
    pub fn hover(&self) -> Color {
        set_alpha(self.text, 0.08)
    }
}

type Act = Rc<dyn Fn(&mut AppState)>;

/// The items of a ⋯ or right-click menu, each with what it does.
#[derive(Default)]
pub struct Menu(Vec<(DropdownItem, Option<Act>)>);

impl Menu {
    pub fn item(&mut self, label: impl Into<String>, act: impl Fn(&mut AppState) + 'static) {
        self.0.push((DropdownItem::new(label, false), Some(Rc::new(act))));
    }

    pub fn item_if(&mut self, enabled: bool, label: impl Into<String>, act: impl Fn(&mut AppState) + 'static) {
        self.0
            .push((DropdownItem::new(label, false).disabled(!enabled), Some(Rc::new(act))));
    }

    /// A line that says something and does nothing.
    pub fn note(&mut self, label: impl Into<String>) {
        self.0.push((DropdownItem::new(label, false).disabled(true), None));
    }

    /// One of several to choose from, with a count or a word at its end.
    pub fn choice(
        &mut self,
        label: impl Into<String>,
        hint: Option<String>,
        picked: bool,
        act: impl Fn(&mut AppState) + 'static,
    ) {
        let mut item = DropdownItem::new(label, picked);
        item.subtitle = hint;
        self.0.push((item, Some(Rc::new(act))));
    }

    pub fn header(&mut self, label: impl Into<String>) {
        self.0.push((DropdownItem::header(label), None));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Opens it at a rectangle of the window: a button's, or an empty one where the pointer is.
    pub fn open(self, s: &mut AppState, key: &str, anchor: [f32; 4]) {
        if s.dropdown.as_ref().is_some_and(|d| d.key == key) {
            s.dropdown = None;
            return;
        }

        if self.is_empty() {
            return;
        }

        let (items, acts): (Vec<_>, Vec<_>) = self.0.into_iter().unzip();
        s.dropdown = Some(DropdownMenu {
            key: key.to_string(),
            anchor,
            highlighted: DropdownMenu::initial_highlight(&items),
            items,
            on_pick: Rc::new(move |s, i| {
                if let Some(Some(act)) = acts.get(i) {
                    act(s);
                }
            }),
        });
    }
}

/// Keeps where `node` is, for a menu or popover that opens beside it.
pub fn anchored(node: El, key: &str) -> El {
    let key = key.to_string();
    node.on_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
        s.anchor_rects.insert(key.clone(), r);
        tx.live_only();
    })
}

pub fn anchor_of(s: &AppState, key: &str) -> [f32; 4] {
    s.anchor_rects
        .get(key)
        .copied()
        .unwrap_or([s.viewport[0] / 2.0, s.viewport[1] / 3.0, 0.0, 0.0])
}

/// A square button with just an icon, as at the end of a row.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    s: &AppState,
    key: &str,
    icon: &str,
    size: f32,
    ink: Color,
    hover: Color,
    help: &str,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .size(28.0, 28.0)
        .center()
        .radius(5.0)
        .hover_fill(hover)
        .cursor(Cursor::Pointer)
        .help(help)
        .on_press(move |s: &mut AppState| act(s))
        .child(icon_el(&s.assets, icon, size, ink))
}

/// A word or two that does something when pressed, drawn as a link.
pub fn link(theme: &Theme, key: &str, label: &str, size: f32, help: &str, act: impl Fn(&mut AppState) + 'static) -> El {
    let node = el()
        .key(key)
        .role("button")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| act(s))
        .child(text(label).font(theme.ui_font(size, 500.0)).color(theme.accent()));

    if help.is_empty() { node } else { node.help(help) }
}

/// The frame of a small dialog: its title and ✕, a line under the title, its body and its foot.
#[allow(clippy::too_many_arguments)]
pub fn dialog(
    s: &AppState,
    theme: &Theme,
    key: &str,
    width: f32,
    title: &str,
    subtitle: &str,
    body: El,
    foot: El,
    close: impl Fn(&mut AppState) + Clone + 'static,
) -> El {
    let (shut, shut_out) = (close.clone(), close);
    let head = row()
        .w_full()
        .px(18.0)
        .py(12.0)
        .gap(8.0)
        .center_y()
        .fill(theme.modal_bg_raised())
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .font(theme.ui_font(15.0, 600.0))
                        .color(theme.modal_text())
                        .truncate(),
                )
                .children((!subtitle.is_empty()).then(|| {
                    text(subtitle)
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.modal_text_muted())
                        .wrap()
                })),
        )
        .child(icon_button(
            s,
            &format!("{key}/close"),
            "ui-close",
            12.0,
            theme.modal_text_muted(),
            Ink::dialog(theme).hover(),
            crate::i18n::tr("common.close"),
            shut,
        ));
    let rule = || el().w_full().h(1.0).fill(theme.modal_border());
    let card = col()
        .key(format!("{key}/card"))
        .w(s.fit_w(width))
        .max_h((s.viewport[1] - 32.0).max(160.0))
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(head)
        .child(rule())
        .child(body)
        .child(rule())
        .child(
            row()
                .w_full()
                .px(18.0)
                .py(11.0)
                .gap(10.0)
                .center_y()
                .fill(theme.modal_bg_raised())
                .child(foot),
        );
    el().key(format!("{key}/backdrop"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(move |s: &mut AppState| shut_out(s))
        .child(card)
}

/// Cancel, and the button that applies the dialog.
pub fn dialog_buttons(
    s: &AppState,
    theme: &Theme,
    key: &str,
    ok: &str,
    ok_off: bool,
    cancel: impl Fn(&mut AppState) + 'static,
    apply: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(spacer())
        .child(skinned_button(
            &format!("{key}/cancel"),
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(crate::i18n::tr("common.cancel")),
            None,
            28.0,
            11.5,
            false,
            cancel,
        ))
        .child(skinned_button(
            &format!("{key}/ok"),
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(ok),
            None,
            28.0,
            11.5,
            ok_off,
            apply,
        ))
}
