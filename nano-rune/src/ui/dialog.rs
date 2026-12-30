//! What every dialog, panel and menu over the app shares: keeping the keyboard, Escape, and the
//! title bar.

use rune::{Color, El, Tx, el, row, text};

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::theme::{Theme, argb};
use crate::ui::widgets::{ButtonLook, skinned_button};

/// The key of what holds the app and all that opens over it.
pub const APP: &str = "app";

/// Puts what is open over the app, where it keeps the keyboard and the pointer until it closes, and
/// then gives the keyboard back. Escape closes it alone.
pub fn layer(content: El) -> El {
    // Closed after all, such as the menu of an effect that is gone.
    let Some(key) = content.key_ref().map(|k| format!("layer/{k}")) else {
        return content;
    };

    el().key(key.clone())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .role("dialog")
        .modal_trap()
        .modal_scope(APP)
        .on_escape(|s: &mut AppState, tx: &mut Tx| {
            let typing = tx.text_focused();

            if !s.escape(typing) {
                tx.blur();
            }
        })
        .child(content)
        // Has the keyboard when no field of the dialog asks for it, so that no button or number
        // takes the first key pressed.
        .child(
            el().key(format!("{key}/start"))
                .absolute(0.0, 0.0)
                .size(1.0, 1.0)
                .focusable(true)
                .no_focus_ring()
                .autofocus(),
        )
}

/// One of the large dialogs, from its card: centred over the app in a large window, and in a small
/// one a page that fills the room it is given (`app_state/dialog_pages.rs`).
pub fn hosted(s: &AppState, key: &str, scrim: u32, card: El, on_close: impl Fn(&mut AppState) + 'static) -> El {
    if !s.is_wide() {
        return card
            .w_full()
            .h_full()
            .min_h(0.0)
            .max_h(s.viewport[1])
            .radius(0.0)
            .clip_rounded(0.0)
            .border(0.0, Color::TRANSPARENT)
            .shadow(0.0, 0.0, Color::TRANSPARENT);
    }

    el().key(format!("{key}/backdrop"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(scrim))
        .on_press(on_close)
        .child(card)
}

/// What a dialog's card is centred on.
pub trait Centred {
    /// Centres what is in it, as `center` does, between the system's bars: a phone's status bar,
    /// its navigation buttons and a camera in the screen. Its own fill still reaches the edges.
    fn center_in_reach(self, s: &AppState) -> Self;
}

impl Centred for El {
    fn center_in_reach(self, s: &AppState) -> El {
        let [top, right, bottom, left] = s.safe_area.get();
        self.pt(top).pr(right).pb(bottom).pl(left).center()
    }
}

/// Gives a field the keyboard once it is laid out, when `pending_focus_key` names it. For its
/// `on_layout_tx`.
pub fn take_focus(s: &mut AppState, tx: &mut Tx, key: &'static str) {
    if s.pending_focus_key.as_deref() == Some(key) {
        s.pending_focus_key = None;
        tx.focus(key, true);
    } else {
        tx.live_only();
    }
}

/// The close button of a title bar.
pub fn close_button(s: &AppState, theme: &Theme, key: &str, on_close: impl Fn(&mut AppState) + 'static) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(26.0),
        26.0,
        12.0,
        false,
        on_close,
    )
    .label(tr("common.close"))
    .help(tr("common.close"))
}

/// A dialog's title bar: its title at the left, what it has beside it, and the close button at the
/// right.
pub fn title_bar(
    s: &AppState,
    theme: &Theme,
    key: &str,
    title: &str,
    beside: Vec<El>,
    on_close: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(title)
                .font(theme.title_font(14.5))
                .color(theme.modal_text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(beside)
        .child(close_button(s, theme, key, on_close))
}

#[cfg(test)]
mod tests {
    use crate::app_state::AppState;
    use crate::model::{GraphEdge, GraphNode, INPUT_NODE_ID, OUTPUT_NODE_ID, Preset, SignalGraph};
    use crate::ui::shell::view;
    use rune::{Env, Runtime, TouchPhase};

    /// The app on a phone held sideways: a status bar over it, buttons at its right and a camera at
    /// its left.
    fn phone(edit: impl FnOnce(&mut AppState)) -> Runtime<AppState> {
        let mut s = AppState::for_ui_tests();
        s.viewport = [800.0, 360.0];
        edit(&mut s);
        let mut rt = Runtime::new(s, view, (800.0, 360.0), Env::new(true, 1.0));
        rt.set_safe_area([24.0, 48.0, 0.0, 27.0]);
        frames(&mut rt, 20);
        rt
    }

    fn frames(rt: &mut Runtime<AppState>, count: usize) {
        for _ in 0..count {
            rt.frame(1.0 / 60.0);
        }
    }

    /// A preset whose chain is wider than a phone.
    fn long_preset() -> Preset {
        let mut ids = vec![INPUT_NODE_ID.to_string()];
        ids.extend((0..12).map(|i| format!("fx{i}")));
        ids.push(OUTPUT_NODE_ID.to_string());
        Preset {
            id: "long".into(),
            name: "Long".into(),
            description: "Words over the chain. ".repeat(12),
            graph: SignalGraph {
                edges: ids
                    .windows(2)
                    .map(|pair| GraphEdge {
                        from: pair[0].clone(),
                        to: pair[1].clone(),
                        ..Default::default()
                    })
                    .collect(),
                nodes: ids
                    .iter()
                    .map(|id| GraphNode {
                        id: id.clone(),
                        title: id.clone(),
                        enabled: true,
                        ..Default::default()
                    })
                    .collect(),
            },
            ..Default::default()
        }
    }

    fn open_details(s: &mut AppState) {
        s.client.active_preset = Some(long_preset());
        s.open_preset_details("long");
    }

    #[test]
    fn dialogs_stay_between_a_phones_bars() {
        type Open = fn(&mut AppState);
        let dialogs: [(&str, Open); 6] = [
            ("pdet/card", open_details),
            ("geq/card", |s| s.global_eq_open = true),
            ("metro/card", |s| s.metronome_modal_open = true),
            ("midi/card", |s| s.midi_modal_open = true),
            ("riff-cap/card", |s| s.jam_riff_capture_open = true),
            ("theme-flyout/card", |s| s.theme_flyout_open = true),
        ];

        for (key, open) in dialogs {
            let rt = phone(open);
            let card = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
            let [x, y, w, h] = card.unwrap_or_else(|| panic!("{key} is drawn")).rect;
            assert!(x >= 27.0 && x + w <= 752.0, "{key}: {x} + {w}");
            assert!(y >= 24.0 && y + h <= 360.0, "{key}: {y} + {h}");
        }
    }

    #[test]
    fn a_finger_on_the_chain_scrolls_the_details_of_a_preset() {
        let mut rt = phone(open_details);
        let body = "pdet/body";
        let end = rt.scroll_max_f64(body).expect("the details scroll").1;
        let (x, y) = rt.find(body).unwrap();
        let mut time = 1.0;
        let mut on_the_chain = 0;

        // Swipes from the middle, which the chain comes under on the way down.
        for _ in 0..30 {
            let chain = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("pdet/chain-scroll/0"));
            let [_, top, _, height] = chain.expect("the chain is drawn").rect;
            on_the_chain += usize::from((top..top + height).contains(&y));
            rt.touch(1, TouchPhase::Started, x, y, time);

            for step in 1..=10_u8 {
                time += 0.016;
                rt.touch(1, TouchPhase::Moved, x, y - 4.0 * f32::from(step), time);
                rt.frame(1.0 / 60.0);
            }

            rt.touch(1, TouchPhase::Ended, x, y - 40.0, time + 0.2);
            frames(&mut rt, 4);
            time += 1.0;
        }

        assert!(on_the_chain > 0);
        assert!(rt.scroll_offset_f64(body).unwrap().1 > end - 1.0);
    }
}
